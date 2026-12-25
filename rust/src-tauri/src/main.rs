#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Only disable dmabuf on Linux Wayland + legacy NVIDIA driver (< 555, lacking explicit sync).
    // Modern NVIDIA (555+) and Intel/AMD GPUs support full hardware GPU DMABUF compositing!
    #[cfg(target_os = "linux")]
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none()
        && std::env::var_os("WAYLAND_DISPLAY").is_some()
    {
        if let Ok(ver_text) = std::fs::read_to_string("/proc/driver/nvidia/version") {
            let major = ver_text.split_whitespace().find_map(|tok| {
                if !tok.contains('.') {
                    return None;
                }
                if !tok
                    .split('.')
                    .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
                {
                    return None;
                }
                tok.split('.').next()?.parse::<u32>().ok()
            });
            if major.map(|m| m < 555).unwrap_or(false) {
                std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
            }
        }
    }

    aether_client_rs_lib::run();
}
