#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Prevent WebKitGTK blank screen on Linux Wayland + NVIDIA GPUs
    #[cfg(target_os = "linux")]
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none()
        && std::env::var_os("WAYLAND_DISPLAY").is_some()
    {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }

    aether_client_rs_lib::run();
}
