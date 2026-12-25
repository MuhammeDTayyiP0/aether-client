use std::fs;
use std::process::Command;
use std::sync::OnceLock;

use crate::models::{BrowserLaunchResult, SystemProxyInfo, UplinkProxy, LOCAL_PORT};
use crate::store::{data_path, write_atomic};

static DESKTOP_ENV_CACHE: OnceLock<String> = OnceLock::new();
#[cfg(target_os = "linux")]
static LINUX_PROXY_TOOLS: OnceLock<(bool, bool, bool)> = OnceLock::new();

#[cfg(target_os = "linux")]
fn linux_proxy_tools() -> (bool, bool, bool) {
    *LINUX_PROXY_TOOLS.get_or_init(|| {
        (
            which::which("gsettings").is_ok(),
            which::which("kwriteconfig6").is_ok(),
            which::which("kwriteconfig5").is_ok(),
        )
    })
}

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

fn try_cmd(bin: &str, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new(bin);
    cmd.args(args);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

async fn try_cmd_async<const N: usize>(bin: &str, args: [&str; N]) -> Option<String> {
    let mut cmd = tokio::process::Command::new(bin);
    cmd.args(args);
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd.output().await.ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub fn detect_desktop_env() -> String {
    DESKTOP_ENV_CACHE
        .get_or_init(|| {
            #[cfg(target_os = "windows")]
            {
                return "win32".into();
            }
            #[cfg(target_os = "macos")]
            {
                return "darwin".into();
            }
            #[cfg(target_os = "linux")]
            {
                let raw = format!(
                    "{} {}",
                    std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default(),
                    std::env::var("DESKTOP_SESSION").unwrap_or_default()
                )
                .to_ascii_lowercase();
                if raw.contains("gnome")
                    || raw.contains("cinnamon")
                    || raw.contains("budgie")
                    || raw.contains("pantheon")
                    || raw.contains("unity")
                {
                    return "gnome".into();
                }
                if raw.contains("kde") || raw.contains("plasma") {
                    return "kde".into();
                }
                if raw.contains("xfce") {
                    return "xfce".into();
                }
                if raw.contains("mate") {
                    return "mate".into();
                }
                if raw.contains("lxqt") || raw.contains("lxde") {
                    return "lxqt".into();
                }
                if raw.trim().is_empty() {
                    "linux".into()
                } else {
                    raw.trim().into()
                }
            }
        })
        .clone()
}

pub fn system_proxy_support_info() -> SystemProxyInfo {
    let desktop = detect_desktop_env();
    #[cfg(target_os = "windows")]
    {
        return SystemProxyInfo {
            supported: true,
            reason: String::new(),
            desktop,
        };
    }
    #[cfg(target_os = "macos")]
    {
        return SystemProxyInfo {
            supported: false,
            reason: "macOS sistem proxy desteği sınırlı; TUN modu önerilir.".into(),
            desktop,
        };
    }
    #[cfg(target_os = "linux")]
    {
        if desktop == "gnome" || desktop == "kde" {
            SystemProxyInfo {
                supported: true,
                reason: "Linux'ta Proxy modu açık Firefox veya Flatpak uygulamalarını yönlendirmeyebilir. Tüm sistem için TUN önerilir.".into(),
                desktop,
            }
        } else {
            SystemProxyInfo {
                supported: false,
                reason: format!(
                    "Bu masaüstünde ({}) tarayıcılar sistem proxy ayarını otomatik okumaz. Tüm sistem için TUN kullanın veya İzole Tarayıcıyı açın.",
                    desktop.to_uppercase()
                ),
                desktop,
            }
        }
    }
}

fn parse_proxy_host_port(raw: &str) -> Option<UplinkProxy> {
    let mut s = raw.trim().trim_matches('\'').trim_matches('"').to_string();
    if s.is_empty() {
        return None;
    }
    if let Some(pos) = s.find("://") {
        s = s[pos + 3..].to_string();
    }
    if let Some(pos) = s.find('/') {
        s.truncate(pos);
    }
    if let Some(pos) = s.rfind('@') {
        s = s[pos + 1..].to_string();
    }
    let (host, port_str) = s.rsplit_once(':')?;
    let host = host.trim_matches(|c| c == '[' || c == ']');
    let port: u16 = port_str.parse().ok()?;
    if host.is_empty() || host == "127.0.0.1" || host == "localhost" {
        return None;
    }
    Some(UplinkProxy {
        server: host.to_string(),
        server_port: port,
    })
}

pub fn detect_uplink() -> Option<UplinkProxy> {
    for key in ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy"] {
        if let Ok(val) = std::env::var(key) {
            if let Some(p) = parse_proxy_host_port(&val) {
                return Some(p);
            }
        }
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(mode) = try_cmd("gsettings", &["get", "org.gnome.system.proxy", "mode"]) {
            if mode.contains("manual") {
                let host = try_cmd("gsettings", &["get", "org.gnome.system.proxy.https", "host"])
                    .unwrap_or_default()
                    .replace(['\'', '"', ' '], "");
                let port = try_cmd("gsettings", &["get", "org.gnome.system.proxy.https", "port"])
                    .unwrap_or_else(|| "8080".into());
                if let Some(p) = parse_proxy_host_port(&format!("{host}:{port}")) {
                    return Some(p);
                }
            }
        }
    }
    None
}

pub fn clear_system_proxy() {
    let marker = data_path("proxy-prev.json");
    if !marker.exists() {
        return;
    }
    #[cfg(target_os = "linux")]
    {
        let (has_gs, has_k6, has_k5) = linux_proxy_tools();
        if has_gs {
            let _ = try_cmd("gsettings", &["set", "org.gnome.system.proxy", "mode", "none"]);
        }
        if has_k6 {
            let _ = try_cmd("kwriteconfig6", &["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ProxyType", "0"]);
        }
        if has_k5 {
            let _ = try_cmd("kwriteconfig5", &["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ProxyType", "0"]);
        }
    }
    #[cfg(target_os = "windows")]
    {
        const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings";
        let _ = try_cmd("reg", &["add", KEY, "/v", "ProxyEnable", "/t", "REG_DWORD", "/d", "0", "/f"]);
    }
    let _ = fs::remove_file(&marker);
}

pub async fn apply_system_proxy_async() {
    let marker = data_path("proxy-prev.json");
    let _ = write_atomic(&marker, "{\"armed\":true}");
    let addr = format!("127.0.0.1:{LOCAL_PORT}");
    let port_s = LOCAL_PORT.to_string();
    let http_url = format!("http://{addr}");
    #[cfg(target_os = "linux")]
    {
        let (has_gs, has_k6, has_k5) = linux_proxy_tools();
        let gs_task = async {
            if has_gs {
                let _ = tokio::join!(
                    try_cmd_async("gsettings", ["set", "org.gnome.system.proxy.http", "host", "127.0.0.1"]),
                    try_cmd_async("gsettings", ["set", "org.gnome.system.proxy.http", "port", &port_s]),
                    try_cmd_async("gsettings", ["set", "org.gnome.system.proxy.https", "host", "127.0.0.1"]),
                    try_cmd_async("gsettings", ["set", "org.gnome.system.proxy.https", "port", &port_s]),
                );
                let _ = try_cmd_async("gsettings", ["set", "org.gnome.system.proxy", "mode", "manual"]).await;
            }
        };
        let k6_task = async {
            if has_k6 {
                let _ = tokio::join!(
                    try_cmd_async("kwriteconfig6", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "httpProxy", &http_url]),
                    try_cmd_async("kwriteconfig6", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "httpsProxy", &http_url]),
                );
                let _ = try_cmd_async("kwriteconfig6", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ProxyType", "1"]).await;
            }
        };
        let k5_task = async {
            if has_k5 {
                let _ = tokio::join!(
                    try_cmd_async("kwriteconfig5", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "httpProxy", &http_url]),
                    try_cmd_async("kwriteconfig5", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "httpsProxy", &http_url]),
                );
                let _ = try_cmd_async("kwriteconfig5", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ProxyType", "1"]).await;
            }
        };
        tokio::join!(gs_task, k6_task, k5_task);
    }
    #[cfg(target_os = "windows")]
    {
        const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings";
        let _ = tokio::join!(
            try_cmd_async("reg", ["add", KEY, "/v", "ProxyEnable", "/t", "REG_DWORD", "/d", "1", "/f"]),
            try_cmd_async("reg", ["add", KEY, "/v", "ProxyServer", "/t", "REG_SZ", "/d", &addr, "/f"]),
            try_cmd_async("reg", ["add", KEY, "/v", "ProxyOverride", "/t", "REG_SZ", "/d", "localhost;127.*;10.*;172.16.*;192.168.*;<local>", "/f"]),
        );
        let _ = (port_s, http_url);
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = (addr, port_s, http_url);
    }
}

pub async fn clear_system_proxy_async() {
    let marker = data_path("proxy-prev.json");
    if !marker.exists() {
        return;
    }
    #[cfg(target_os = "linux")]
    {
        let (has_gs, has_k6, has_k5) = linux_proxy_tools();
        let _ = tokio::join!(
            async {
                if has_gs {
                    let _ = try_cmd_async("gsettings", ["set", "org.gnome.system.proxy", "mode", "none"]).await;
                }
            },
            async {
                if has_k6 {
                    let _ = try_cmd_async("kwriteconfig6", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ProxyType", "0"]).await;
                }
            },
            async {
                if has_k5 {
                    let _ = try_cmd_async("kwriteconfig5", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ProxyType", "0"]).await;
                }
            },
        );
    }
    #[cfg(target_os = "windows")]
    {
        const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings";
        let _ = try_cmd_async("reg", ["add", KEY, "/v", "ProxyEnable", "/t", "REG_DWORD", "/d", "0", "/f"]).await;
    }
    let _ = fs::remove_file(&marker);
}

pub fn launch_isolated_browser() -> BrowserLaunchResult {
    let candidates: Vec<String> = {
        #[cfg(target_os = "windows")]
        {
            let pf = std::env::var("PROGRAMFILES").unwrap_or_else(|_| r"C:\Program Files".into());
            let pf86 = std::env::var("PROGRAMFILES(X86)").unwrap_or_else(|_| r"C:\Program Files (x86)".into());
            let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
            vec![
                format!(r"{pf}\Google\Chrome\Application\chrome.exe"),
                format!(r"{pf86}\Google\Chrome\Application\chrome.exe"),
                format!(r"{local}\Google\Chrome\Application\chrome.exe"),
                format!(r"{pf86}\Microsoft\Edge\Application\msedge.exe"),
                format!(r"{pf}\Microsoft\Edge\Application\msedge.exe"),
            ]
        }
        #[cfg(not(target_os = "windows"))]
        {
            [
                "google-chrome-stable",
                "google-chrome",
                "brave",
                "brave-browser",
                "chromium-browser",
                "chromium",
                "vivaldi-stable",
                "microsoft-edge",
            ]
            .iter()
            .filter_map(|b| which::which(b).ok())
            .map(|p| p.to_string_lossy().to_string())
            .collect()
        }
    };

    let exe = candidates
        .into_iter()
        .find(|p| std::path::Path::new(p).exists());
    let Some(exe) = exe else {
        return BrowserLaunchResult {
            ok: false,
            browser: None,
            error: Some("Chrome/Edge bulunamadı".into()),
        };
    };

    let profile_dir = data_path("browser-profile");
    let _ = Command::new(&exe)
        .args([
            format!("--proxy-server=http://127.0.0.1:{LOCAL_PORT}"),
            format!("--user-data-dir={}", profile_dir.display()),
            "--no-first-run".into(),
            "--no-default-browser-check".into(),
            "https://www.google.com".into(),
        ])
        .spawn();

    let name = std::path::Path::new(&exe)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or(exe);
    BrowserLaunchResult {
        ok: true,
        browser: Some(name),
        error: None,
    }
}
