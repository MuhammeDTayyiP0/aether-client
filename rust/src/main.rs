#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod core;
mod drawer_panels;
mod i18n;
mod links;
mod models;
mod netprobe;
mod qr;
mod shader;
mod spring;
mod store;
mod style;
mod scenes;
mod tide;
mod sysproxy;
mod tray;
mod ui;
mod updater;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::store::{data_dir, data_path};
use crate::tray::ICON_128_PNG;
use crate::ui::AetherApp;

static SHUTDOWN_REQUESTED: AtomicBool = AtomicBool::new(false);
static ACTIVE_EGUI_CTX: OnceLock<Mutex<Option<egui::Context>>> = OnceLock::new();
static PENDING_DEEP_LINKS: OnceLock<Mutex<Vec<String>>> = OnceLock::new();

fn find_deep_link_arg() -> Option<String> {
    std::env::args()
        .skip(1)
        .find(|a| a.len() >= 9 && a[..9].eq_ignore_ascii_case("aether://"))
}

fn push_pending_deep_link(link: String) {
    let trimmed = link.trim();
    if trimmed.is_empty() {
        return;
    }
    let lock = PENDING_DEEP_LINKS.get_or_init(|| Mutex::new(Vec::new()));
    if let Ok(mut q) = lock.lock() {
        q.push(trimmed.to_string());
    }
    if let Some(ctx_lock) = ACTIVE_EGUI_CTX.get() {
        if let Ok(g) = ctx_lock.lock() {
            if let Some(ctx) = g.as_ref() {
                ctx.request_repaint();
            }
        }
    }
}

pub fn take_pending_deep_links() -> Vec<String> {
    let Some(lock) = PENDING_DEEP_LINKS.get() else {
        return Vec::new();
    };
    lock.lock()
        .map(|mut q| std::mem::take(&mut *q))
        .unwrap_or_default()
}

pub fn is_shutdown_requested() -> bool {
    SHUTDOWN_REQUESTED.load(Ordering::Relaxed)
}

pub fn register_egui_ctx(ctx: egui::Context) {
    let lock = ACTIVE_EGUI_CTX.get_or_init(|| Mutex::new(None));
    if let Ok(mut g) = lock.lock() {
        *g = Some(ctx);
    }
}

#[cfg(unix)]
fn focus_registered_window() {
    if let Some(lock) = ACTIVE_EGUI_CTX.get() {
        if let Ok(g) = lock.lock() {
            if let Some(ctx) = g.as_ref() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                ctx.request_repaint();
            }
        }
    }
}

#[cfg(unix)]
extern "C" fn handle_unix_signal(_sig: libc::c_int) {
    SHUTDOWN_REQUESTED.store(true, Ordering::Relaxed);
}

#[cfg(unix)]
fn install_signal_handlers() {
    unsafe {
        libc::signal(libc::SIGTERM, handle_unix_signal as *const () as libc::sighandler_t);
        libc::signal(libc::SIGINT, handle_unix_signal as *const () as libc::sighandler_t);
        libc::signal(libc::SIGHUP, handle_unix_signal as *const () as libc::sighandler_t);
    }
    // Wake the egui event loop even if the window is hidden to tray or minimized,
    // and fall back to clearing system proxy directly if the GUI doesn't exit promptly.
    let _ = std::thread::Builder::new()
        .name("aether-sigwatch".into())
        .spawn(|| {
            while !SHUTDOWN_REQUESTED.load(Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_millis(120));
            }
            if let Some(lock) = ACTIVE_EGUI_CTX.get() {
                if let Ok(g) = lock.lock() {
                    if let Some(ctx) = g.as_ref() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        ctx.request_repaint();
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(1500));
            crate::sysproxy::clear_system_proxy();
            std::process::exit(0);
        });
}

#[cfg(not(unix))]
fn install_signal_handlers() {}

fn install_panic_cleanup_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        // Runs before abort even with panic = "abort": never leave system proxy stuck!
        crate::sysproxy::clear_system_proxy();
        prev(info);
    }));
}

struct SingleInstanceGuard {
    #[cfg(unix)]
    sock_path: std::path::PathBuf,
    #[cfg(target_os = "windows")]
    mutex_handle: isize,
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        #[cfg(unix)]
        {
            let _ = std::fs::remove_file(&self.sock_path);
        }
        #[cfg(target_os = "windows")]
        {
            if self.mutex_handle != 0 {
                extern "system" {
                    fn CloseHandle(h: isize) -> i32;
                }
                unsafe {
                    let _ = CloseHandle(self.mutex_handle);
                }
            }
        }
    }
}

#[cfg(unix)]
fn acquire_single_instance() -> Option<SingleInstanceGuard> {
    use std::io::{Read, Write};
    use std::os::unix::net::{UnixListener, UnixStream};

    let _ = std::fs::create_dir_all(data_dir());
    let sock_path = data_path("aether.sock");
    let update_restart = std::env::args().any(|a| a == "--update-restart");
    let deep_link = find_deep_link_arg();

    if update_restart {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(6);
        while std::time::Instant::now() < deadline {
            if UnixStream::connect(&sock_path).is_err() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(120));
        }
    }

    if let Ok(mut stream) = UnixStream::connect(&sock_path) {
        if let Some(ref link) = deep_link {
            let clean = link.replace(['\r', '\n'], "");
            let _ = stream.write_all(format!("IMPORT {clean}\n").as_bytes());
        } else {
            let _ = stream.write_all(b"SHOW\n");
        }
        let _ = stream.flush();
        return None;
    }

    let _ = std::fs::remove_file(&sock_path);
    let listener = match UnixListener::bind(&sock_path) {
        Ok(l) => l,
        Err(_) => {
            // Do not block startup if filesystem doesn't support unix sockets
            return Some(SingleInstanceGuard { sock_path });
        }
    };

    let _ = std::thread::Builder::new()
        .name("aether-ipc".into())
        .spawn(move || {
            for mut conn in listener.incoming().flatten() {
                let _ = conn.set_read_timeout(Some(std::time::Duration::from_millis(500)));
                let mut buf = [0u8; 2048];
                if let Ok(n) = conn.read(&mut buf) {
                    if n > 0 {
                        let msg = String::from_utf8_lossy(&buf[..n]);
                        for line in msg.lines() {
                            if let Some(arg) = line.trim().strip_prefix("IMPORT ") {
                                push_pending_deep_link(arg.trim().to_string());
                            }
                        }
                    }
                }
                drop(conn);
                focus_registered_window();
            }
        });

    Some(SingleInstanceGuard { sock_path })
}

#[cfg(target_os = "windows")]
fn acquire_single_instance() -> Option<SingleInstanceGuard> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(attrs: *const std::ffi::c_void, initial_owner: i32, name: *const u16) -> isize;
        fn GetLastError() -> u32;
    }
    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(class_name: *const u16, window_name: *const u16) -> isize;
        fn ShowWindow(hwnd: isize, cmd_show: i32) -> i32;
        fn SetForegroundWindow(hwnd: isize) -> i32;
    }

    let name: Vec<u16> = OsStr::new("Local\\AetherVpnClientRsSingleInstance")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    const ERROR_ALREADY_EXISTS: u32 = 183;
    if handle != 0 && unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        let title: Vec<u16> = OsStr::new("Aether")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
            if hwnd != 0 {
                const SW_RESTORE: i32 = 9;
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = SetForegroundWindow(hwnd);
            }
        }
        return None;
    }
    Some(SingleInstanceGuard {
        mutex_handle: handle,
    })
}

#[cfg(not(any(unix, target_os = "windows")))]
fn acquire_single_instance() -> Option<SingleInstanceGuard> {
    Some(SingleInstanceGuard {})
}

fn load_window_icon() -> Option<egui::IconData> {
    let img = image::load_from_memory(ICON_128_PNG).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn build_options(multisampling: u16) -> eframe::NativeOptions {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Aether")
        .with_app_id("Aether")
        .with_inner_size([880.0, 620.0])
        .with_min_inner_size([740.0, 540.0])
        .with_resizable(true);

    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    eframe::NativeOptions {
        viewport,
        hardware_acceleration: eframe::HardwareAcceleration::Preferred,
        vsync: true,
        multisampling,
        ..Default::default()
    }
}

fn main() -> eframe::Result {
    let Some(_instance_guard) = acquire_single_instance() else {
        return Ok(());
    };
    if let Some(link) = find_deep_link_arg() {
        push_pending_deep_link(link);
    }
    install_panic_cleanup_hook();
    install_signal_handlers();

    let first = eframe::run_native(
        "Aether",
        build_options(4),
        Box::new(|cc| Ok(Box::new(AetherApp::try_new(cc)?))),
    );
    match first {
        Ok(()) => Ok(()),
        Err(first_err) => {
            // Fallback to multisampling=0 for older Intel/VM/RDP OpenGL drivers
            let second = eframe::run_native(
                "Aether",
                build_options(0),
                Box::new(|cc| Ok(Box::new(AetherApp::try_new(cc)?))),
            );
            if let Err(ref second_err) = second {
                let msg = format!(
                    "Aether startup failed.\nAttempt 1 (MSAA 4): {first_err}\nAttempt 2 (MSAA 0): {second_err}\n"
                );
                let _ = crate::store::write_atomic(&data_path("startup-error.log"), &msg);
            }
            second
        }
    }
}
