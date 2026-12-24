#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Only disable dmabuf on Linux Wayland + NVIDIA proprietary driver where WebKitGTK blanks;
    // keep full hardware GPU compositing enabled on Intel/AMD/other GPUs for 60fps canvas!
    #[cfg(target_os = "linux")]
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none()
        && std::env::var_os("WAYLAND_DISPLAY").is_some()
        && std::path::Path::new("/proc/driver/nvidia/version").exists()
    {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }

    aether_client_rs_lib::run();
}
