use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use crate::models::{BrowserLaunchResult, SystemProxyInfo, UplinkProxy, LOCAL_PORT};
use crate::store::{data_path, effective_local_port, write_atomic};

static DESKTOP_ENV_CACHE: OnceLock<String> = OnceLock::new();
#[cfg(target_os = "linux")]
static LINUX_PROXY_TOOLS: OnceLock<(bool, bool, bool, bool, bool, bool, bool)> = OnceLock::new();

#[cfg(target_os = "linux")]
fn linux_proxy_tools() -> (bool, bool, bool, bool, bool, bool, bool) {
    *LINUX_PROXY_TOOLS.get_or_init(|| {
        (
            which::which("gsettings").is_ok(),
            which::which("kwriteconfig6").is_ok(),
            which::which("kwriteconfig5").is_ok(),
            which::which("kreadconfig6").is_ok(),
            which::which("kreadconfig5").is_ok(),
            which::which("dbus-send").is_ok(),
            which::which("systemctl").is_ok(),
        )
    })
}

#[cfg(target_os = "linux")]
const SYSTEMD_PROXY_KEYS: &[&str] = &[
    "http_proxy",
    "https_proxy",
    "all_proxy",
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "ALL_PROXY",
];

#[cfg(target_os = "linux")]
const SYSTEMD_NO_PROXY_KEYS: &[&str] = &["no_proxy", "NO_PROXY"];

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[cfg(target_os = "windows")]
const WIN_PROXY_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings";

#[cfg(target_os = "windows")]
const WIN_RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

#[cfg(target_os = "windows")]
const WIN_PROXY_OVERRIDE: &str = "localhost;127.*;10.*;172.16.*;172.17.*;172.18.*;172.19.*;172.20.*;172.21.*;172.22.*;172.23.*;172.24.*;172.25.*;172.26.*;172.27.*;172.28.*;172.29.*;172.30.*;172.31.*;192.168.*;<local>";

#[cfg(target_os = "windows")]
#[link(name = "wininet")]
extern "system" {
    fn InternetSetOptionW(
        h_internet: *mut std::ffi::c_void,
        dw_option: u32,
        lp_buffer: *mut std::ffi::c_void,
        dw_buffer_length: u32,
    ) -> i32;
}

#[cfg(target_os = "windows")]
fn notify_wininet_proxy_changed() {
    const INTERNET_OPTION_REFRESH: u32 = 37;
    const INTERNET_OPTION_SETTINGS_CHANGED: u32 = 39;
    unsafe {
        let _ = InternetSetOptionW(
            std::ptr::null_mut(),
            INTERNET_OPTION_SETTINGS_CHANGED,
            std::ptr::null_mut(),
            0,
        );
        let _ = InternetSetOptionW(
            std::ptr::null_mut(),
            INTERNET_OPTION_REFRESH,
            std::ptr::null_mut(),
            0,
        );
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct GnomeProxySnap {
    mode: String,
    http_host: String,
    http_port: String,
    https_host: String,
    https_port: String,
    #[serde(default)]
    socks_host: String,
    #[serde(default)]
    socks_port: String,
    ignore_hosts: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct KdeProxySnap {
    proxy_type: String,
    http_proxy: String,
    https_proxy: String,
    #[serde(default)]
    socks_proxy: String,
    #[serde(default)]
    no_proxy_for: String,
    #[serde(default)]
    reversed_exception: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct WinProxySnap {
    enable: u32,
    server: String,
    override_list: String,
    #[serde(default)]
    auto_detect: Option<u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct ProxySnapshot {
    armed: bool,
    #[serde(default)]
    armed_port: u16,
    #[serde(default)]
    gnome: Option<GnomeProxySnap>,
    #[serde(default)]
    kde6: Option<KdeProxySnap>,
    #[serde(default)]
    kde5: Option<KdeProxySnap>,
    #[serde(default)]
    win: Option<WinProxySnap>,
}

fn is_our_proxy_str_with_port(raw: &str, extra_port: u16) -> bool {
    let s = raw.trim();
    if s.is_empty() {
        return false;
    }
    let eff = effective_local_port();
    for port in [LOCAL_PORT, eff, extra_port] {
        if port == 0 {
            continue;
        }
        let colon = format!("127.0.0.1:{port}");
        let space = format!("127.0.0.1 {port}");
        if s.contains(&colon) || s.contains(&space) {
            return true;
        }
    }
    false
}

fn is_our_proxy_str(raw: &str) -> bool {
    is_our_proxy_str_with_port(raw, 0)
}

#[cfg(target_os = "linux")]
fn is_our_gnome_host_port_with_port(host: &str, port: &str, extra_port: u16) -> bool {
    let eff = effective_local_port().to_string();
    let p = port.trim();
    strip_gsettings_quotes(host) == "127.0.0.1"
        && (p == LOCAL_PORT.to_string()
            || p == eff
            || (extra_port > 0 && p == extra_port.to_string()))
}

#[cfg(target_os = "linux")]
fn is_our_gnome_host_port(host: &str, port: &str) -> bool {
    is_our_gnome_host_port_with_port(host, port, 0)
}

fn try_cmd(bin: &str, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new(bin);
    cmd.args(args).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = cmd.spawn().ok()?;
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    return None;
                }
                let mut buf = Vec::new();
                if let Some(mut out) = child.stdout.take() {
                    let _ = std::io::Read::read_to_end(&mut out, &mut buf);
                }
                return Some(String::from_utf8_lossy(&buf).trim().to_string());
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

async fn try_cmd_async<const N: usize>(bin: &str, args: [&str; N]) -> Option<String> {
    try_cmd_slice_async(bin, &args).await
}

async fn try_cmd_slice_async(bin: &str, args: &[&str]) -> Option<String> {
    let mut cmd = tokio::process::Command::new(bin);
    cmd.args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = tokio::time::timeout(Duration::from_secs(4), cmd.output())
        .await
        .ok()?
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

#[cfg(target_os = "linux")]
fn strip_gsettings_quotes(s: &str) -> String {
    s.trim().trim_matches('\'').trim_matches('"').to_string()
}

#[cfg(target_os = "linux")]
async fn notify_kde_proxy_changed_async(has_dbus: bool) {
    if !has_dbus {
        return;
    }
    let _ = try_cmd_async(
        "dbus-send",
        [
            "--type=signal",
            "/KIO/Scheduler",
            "org.kde.KIO.Scheduler.reparseSlaveConfiguration",
            "string:",
        ],
    )
    .await;
}

#[cfg(target_os = "linux")]
fn notify_kde_proxy_changed_sync(has_dbus: bool) {
    if !has_dbus {
        return;
    }
    let _ = try_cmd(
        "dbus-send",
        &[
            "--type=signal",
            "/KIO/Scheduler",
            "org.kde.KIO.Scheduler.reparseSlaveConfiguration",
            "string:",
        ],
    );
}

#[cfg(target_os = "windows")]
fn parse_reg_query_value(output: &str, name: &str) -> Option<String> {
    for line in output.lines() {
        let trimmed = line.trim();
        if !trimmed.to_ascii_lowercase().starts_with(&name.to_ascii_lowercase()) {
            continue;
        }
        let mut parts = trimmed.splitn(3, |c: char| c.is_whitespace());
        let _key = parts.next()?;
        let rest = parts.next()?;
        let rem = parts.next().unwrap_or("");
        // Format: <Name>    REG_SZ    <Value>
        let combined = format!("{rest} {rem}");
        if let Some((_, val)) = combined.trim().split_once(char::is_whitespace) {
            return Some(val.trim().to_string());
        }
    }
    None
}

#[cfg(target_os = "windows")]
fn parse_reg_dword(output: &str, name: &str) -> Option<u32> {
    let raw = parse_reg_query_value(output, name)?;
    let s = raw.trim();
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u32::from_str_radix(hex, 16).ok()
    } else {
        s.parse::<u32>().ok()
    }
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
    // Handle Windows per-protocol string like "http=10.0.0.1:8080;https=10.0.0.1:8443"
    if s.contains('=') {
        let mut chosen = None;
        for part in s.split(';') {
            if let Some((proto, addr)) = part.split_once('=') {
                let pl = proto.trim().to_ascii_lowercase();
                if pl == "https" {
                    chosen = Some(addr.trim().to_string());
                    break;
                } else if pl == "http" && chosen.is_none() {
                    chosen = Some(addr.trim().to_string());
                }
            }
        }
        if let Some(c) = chosen {
            s = c;
        }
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
    let (host, port_str) = s.rsplit_once(':').or_else(|| s.rsplit_once(' '))?;
    let host = host.trim().trim_matches(|c| c == '[' || c == ']');
    let port: u16 = port_str.trim().parse().ok()?;
    if port == 0 || host.is_empty() || host == "127.0.0.1" || host == "localhost" || host == "::1" {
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
        let (has_gs, _, _, has_kr6, has_kr5, _, _) = linux_proxy_tools();
        if has_gs {
            if let Some(mode) = try_cmd("gsettings", &["get", "org.gnome.system.proxy", "mode"]) {
                if mode.contains("manual") {
                    for schema in ["org.gnome.system.proxy.https", "org.gnome.system.proxy.http"] {
                        let host = try_cmd("gsettings", &["get", schema, "host"])
                            .unwrap_or_default()
                            .replace(['\'', '"', ' '], "");
                        let port = try_cmd("gsettings", &["get", schema, "port"])
                            .unwrap_or_else(|| "8080".into());
                        if let Some(p) = parse_proxy_host_port(&format!("{host}:{port}")) {
                            return Some(p);
                        }
                    }
                }
            }
        }
        let kread = if has_kr6 {
            Some("kreadconfig6")
        } else if has_kr5 {
            Some("kreadconfig5")
        } else {
            None
        };
        if let Some(bin) = kread {
            if try_cmd(
                bin,
                &["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ProxyType"],
            )
            .as_deref()
                == Some("1")
            {
                for key in ["httpsProxy", "httpProxy"] {
                    if let Some(val) = try_cmd(
                        bin,
                        &["--file", "kioslaverc", "--group", "Proxy Settings", "--key", key],
                    ) {
                        if let Some(p) = parse_proxy_host_port(&val) {
                            return Some(p);
                        }
                    }
                }
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(out) = try_cmd("reg", &["query", WIN_PROXY_KEY, "/v", "ProxyEnable"]) {
            if parse_reg_dword(&out, "ProxyEnable") == Some(1) {
                if let Some(srv_out) =
                    try_cmd("reg", &["query", WIN_PROXY_KEY, "/v", "ProxyServer"])
                {
                    if let Some(val) = parse_reg_query_value(&srv_out, "ProxyServer") {
                        if let Some(p) = parse_proxy_host_port(&val) {
                            return Some(p);
                        }
                    }
                }
            }
        }
    }
    None
}

async fn capture_proxy_snapshot_async() -> ProxySnapshot {
    let mut snap = ProxySnapshot {
        armed: true,
        ..Default::default()
    };
    #[cfg(target_os = "linux")]
    {
        let (has_gs, has_k6, has_k5, has_kr6, has_kr5, _, _) = linux_proxy_tools();
        if has_gs {
            let (mode, hh, hp, sh, sp, skh, skp, ign) = tokio::join!(
                try_cmd_async("gsettings", ["get", "org.gnome.system.proxy", "mode"]),
                try_cmd_async("gsettings", ["get", "org.gnome.system.proxy.http", "host"]),
                try_cmd_async("gsettings", ["get", "org.gnome.system.proxy.http", "port"]),
                try_cmd_async("gsettings", ["get", "org.gnome.system.proxy.https", "host"]),
                try_cmd_async("gsettings", ["get", "org.gnome.system.proxy.https", "port"]),
                try_cmd_async("gsettings", ["get", "org.gnome.system.proxy.socks", "host"]),
                try_cmd_async("gsettings", ["get", "org.gnome.system.proxy.socks", "port"]),
                try_cmd_async("gsettings", ["get", "org.gnome.system.proxy", "ignore-hosts"]),
            );
            if let Some(m) = mode {
                snap.gnome = Some(GnomeProxySnap {
                    mode: strip_gsettings_quotes(&m),
                    http_host: strip_gsettings_quotes(&hh.unwrap_or_default()),
                    http_port: hp.unwrap_or_else(|| "0".into()),
                    https_host: strip_gsettings_quotes(&sh.unwrap_or_default()),
                    https_port: sp.unwrap_or_else(|| "0".into()),
                    socks_host: strip_gsettings_quotes(&skh.unwrap_or_default()),
                    socks_port: skp.unwrap_or_else(|| "0".into()),
                    ignore_hosts: ign.unwrap_or_default(),
                });
            }
        }
        if has_k6 && has_kr6 {
            let (pt, hp, sp, sk, np, rev) = tokio::join!(
                try_cmd_async("kreadconfig6", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ProxyType"]),
                try_cmd_async("kreadconfig6", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "httpProxy"]),
                try_cmd_async("kreadconfig6", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "httpsProxy"]),
                try_cmd_async("kreadconfig6", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "socksProxy"]),
                try_cmd_async("kreadconfig6", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "NoProxyFor"]),
                try_cmd_async("kreadconfig6", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ReversedException"]),
            );
            snap.kde6 = Some(KdeProxySnap {
                proxy_type: pt.unwrap_or_else(|| "0".into()),
                http_proxy: hp.unwrap_or_default(),
                https_proxy: sp.unwrap_or_default(),
                socks_proxy: sk.unwrap_or_default(),
                no_proxy_for: np.unwrap_or_default(),
                reversed_exception: rev.unwrap_or_default(),
            });
        }
        if has_k5 && has_kr5 {
            let (pt, hp, sp, sk, np, rev) = tokio::join!(
                try_cmd_async("kreadconfig5", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ProxyType"]),
                try_cmd_async("kreadconfig5", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "httpProxy"]),
                try_cmd_async("kreadconfig5", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "httpsProxy"]),
                try_cmd_async("kreadconfig5", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "socksProxy"]),
                try_cmd_async("kreadconfig5", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "NoProxyFor"]),
                try_cmd_async("kreadconfig5", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ReversedException"]),
            );
            snap.kde5 = Some(KdeProxySnap {
                proxy_type: pt.unwrap_or_else(|| "0".into()),
                http_proxy: hp.unwrap_or_default(),
                https_proxy: sp.unwrap_or_default(),
                socks_proxy: sk.unwrap_or_default(),
                no_proxy_for: np.unwrap_or_default(),
                reversed_exception: rev.unwrap_or_default(),
            });
        }
    }
    #[cfg(target_os = "windows")]
    {
        let (en_out, srv_out, ov_out, ad_out) = tokio::join!(
            try_cmd_async("reg", ["query", WIN_PROXY_KEY, "/v", "ProxyEnable"]),
            try_cmd_async("reg", ["query", WIN_PROXY_KEY, "/v", "ProxyServer"]),
            try_cmd_async("reg", ["query", WIN_PROXY_KEY, "/v", "ProxyOverride"]),
            try_cmd_async("reg", ["query", WIN_PROXY_KEY, "/v", "AutoDetect"]),
        );
        let enable = en_out
            .as_deref()
            .and_then(|o| parse_reg_dword(o, "ProxyEnable"))
            .unwrap_or(0);
        let server = srv_out
            .as_deref()
            .and_then(|o| parse_reg_query_value(o, "ProxyServer"))
            .unwrap_or_default();
        let override_list = ov_out
            .as_deref()
            .and_then(|o| parse_reg_query_value(o, "ProxyOverride"))
            .unwrap_or_default();
        let auto_detect = ad_out
            .as_deref()
            .and_then(|o| parse_reg_dword(o, "AutoDetect"));
        snap.win = Some(WinProxySnap {
            enable,
            server,
            override_list,
            auto_detect,
        });
    }
    snap
}

fn load_proxy_snapshot(marker: &std::path::Path) -> Option<ProxySnapshot> {
    let raw = fs::read_to_string(marker).ok()?;
    serde_json::from_str::<ProxySnapshot>(&raw).ok()
}

#[cfg(target_os = "linux")]
fn find_poisoned_systemd_env_keys(env_output: &str) -> Vec<&'static str> {
    let mut matched = Vec::new();
    let mut any_proxy_matched = false;
    let mut no_proxy_candidates = Vec::new();

    for line in env_output.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        if let Some(&key) = SYSTEMD_PROXY_KEYS.iter().find(|&&pk| pk == k) {
            if is_our_proxy_str(v) {
                matched.push(key);
                any_proxy_matched = true;
            }
        } else if let Some(&nkey) = SYSTEMD_NO_PROXY_KEYS.iter().find(|&&nk| nk == k) {
            if is_our_proxy_str(v) {
                matched.push(nkey);
            } else {
                no_proxy_candidates.push(nkey);
            }
        }
    }
    if any_proxy_matched {
        for nkey in no_proxy_candidates {
            if !matched.contains(&nkey) {
                matched.push(nkey);
            }
        }
    }
    matched
}

#[cfg(target_os = "linux")]
fn clean_systemd_user_proxy_sync(has_systemctl: bool) -> bool {
    if !has_systemctl {
        return false;
    }
    let Some(out) = try_cmd("systemctl", &["--user", "show-environment"]) else {
        return false;
    };
    let keys = find_poisoned_systemd_env_keys(&out);
    if keys.is_empty() {
        return false;
    }
    let mut args = vec!["--user", "unset-environment"];
    args.extend(keys);
    let _ = try_cmd("systemctl", &args);
    true
}

#[cfg(target_os = "linux")]
async fn clean_systemd_user_proxy_async(has_systemctl: bool) -> bool {
    if !has_systemctl {
        return false;
    }
    let Some(out) = try_cmd_async("systemctl", ["--user", "show-environment"]).await else {
        return false;
    };
    let keys = find_poisoned_systemd_env_keys(&out);
    if keys.is_empty() {
        return false;
    }
    let mut args = vec!["--user", "unset-environment"];
    args.extend(keys);
    let _ = try_cmd_slice_async("systemctl", &args).await;
    true
}

#[cfg(target_os = "linux")]
fn clean_self_gnome_sync(force_mode_none: bool) -> bool {
    let mut cleaned = false;
    for schema in [
        "org.gnome.system.proxy.http",
        "org.gnome.system.proxy.https",
        "org.gnome.system.proxy.socks",
    ] {
        let host = try_cmd("gsettings", &["get", schema, "host"]).unwrap_or_default();
        let port = try_cmd("gsettings", &["get", schema, "port"]).unwrap_or_default();
        if is_our_gnome_host_port(&host, &port) {
            let _ = try_cmd("gsettings", &["set", schema, "host", ""]);
            let _ = try_cmd("gsettings", &["set", schema, "port", "0"]);
            cleaned = true;
        }
    }
    if cleaned || force_mode_none {
        let _ = try_cmd("gsettings", &["set", "org.gnome.system.proxy", "mode", "none"]);
        cleaned = true;
    }
    cleaned
}

#[cfg(target_os = "linux")]
async fn clean_self_gnome_async(force_mode_none: bool) -> bool {
    let (hh, hp, sh, sp, skh, skp) = tokio::join!(
        try_cmd_async("gsettings", ["get", "org.gnome.system.proxy.http", "host"]),
        try_cmd_async("gsettings", ["get", "org.gnome.system.proxy.http", "port"]),
        try_cmd_async("gsettings", ["get", "org.gnome.system.proxy.https", "host"]),
        try_cmd_async("gsettings", ["get", "org.gnome.system.proxy.https", "port"]),
        try_cmd_async("gsettings", ["get", "org.gnome.system.proxy.socks", "host"]),
        try_cmd_async("gsettings", ["get", "org.gnome.system.proxy.socks", "port"]),
    );
    let mut cleaned = false;
    for (schema, host, port) in [
        ("org.gnome.system.proxy.http", hh.unwrap_or_default(), hp.unwrap_or_default()),
        ("org.gnome.system.proxy.https", sh.unwrap_or_default(), sp.unwrap_or_default()),
        ("org.gnome.system.proxy.socks", skh.unwrap_or_default(), skp.unwrap_or_default()),
    ] {
        if is_our_gnome_host_port(&host, &port) {
            let _ = tokio::join!(
                try_cmd_async("gsettings", ["set", schema, "host", ""]),
                try_cmd_async("gsettings", ["set", schema, "port", "0"]),
            );
            cleaned = true;
        }
    }
    if cleaned || force_mode_none {
        let _ = try_cmd_async("gsettings", ["set", "org.gnome.system.proxy", "mode", "none"]).await;
        cleaned = true;
    }
    cleaned
}

#[cfg(target_os = "linux")]
fn clean_self_kde_sync(kwrite: &str, kread: Option<&str>, force_disable: bool) -> bool {
    let mut cleaned = false;
    let keys = ["httpProxy", "httpsProxy", "socksProxy", "ftpProxy"];
    if let Some(kr) = kread {
        for key in keys {
            if let Some(val) = try_cmd(
                kr,
                &["--file", "kioslaverc", "--group", "Proxy Settings", "--key", key],
            ) {
                if is_our_proxy_str(&val) {
                    let _ = try_cmd(
                        kwrite,
                        &["--file", "kioslaverc", "--group", "Proxy Settings", "--key", key, ""],
                    );
                    cleaned = true;
                }
            }
        }
    } else if force_disable {
        for key in ["httpProxy", "httpsProxy", "socksProxy"] {
            let _ = try_cmd(
                kwrite,
                &["--file", "kioslaverc", "--group", "Proxy Settings", "--key", key, ""],
            );
        }
        cleaned = true;
    }
    if cleaned || force_disable {
        let _ = try_cmd(
            kwrite,
            &["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ProxyType", "0"],
        );
        cleaned = true;
    }
    cleaned
}

#[cfg(target_os = "linux")]
async fn clean_self_kde_async(kwrite: &str, kread: Option<&str>, force_disable: bool) -> bool {
    let mut cleaned = false;
    if let Some(kr) = kread {
        let (hp, sp, sk, fp) = tokio::join!(
            try_cmd_async(kr, ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "httpProxy"]),
            try_cmd_async(kr, ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "httpsProxy"]),
            try_cmd_async(kr, ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "socksProxy"]),
            try_cmd_async(kr, ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ftpProxy"]),
        );
        for (key, val) in [
            ("httpProxy", hp.unwrap_or_default()),
            ("httpsProxy", sp.unwrap_or_default()),
            ("socksProxy", sk.unwrap_or_default()),
            ("ftpProxy", fp.unwrap_or_default()),
        ] {
            if is_our_proxy_str(&val) {
                let _ = try_cmd_async(
                    kwrite,
                    ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", key, ""],
                )
                .await;
                cleaned = true;
            }
        }
    } else if force_disable {
        let _ = tokio::join!(
            try_cmd_async(kwrite, ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "httpProxy", ""]),
            try_cmd_async(kwrite, ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "httpsProxy", ""]),
            try_cmd_async(kwrite, ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "socksProxy", ""]),
        );
        cleaned = true;
    }
    if cleaned || force_disable {
        let _ = try_cmd_async(
            kwrite,
            ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ProxyType", "0"],
        )
        .await;
        cleaned = true;
    }
    cleaned
}

pub fn clear_system_proxy() {
    let marker = data_path("proxy-prev.json");
    let has_marker = marker.exists();
    let snap = if has_marker {
        load_proxy_snapshot(&marker)
    } else {
        None
    };

    #[cfg(target_os = "linux")]
    {
        let (has_gs, has_k6, has_k5, has_kr6, has_kr5, has_dbus, has_systemctl) = linux_proxy_tools();
        if has_gs {
            let extra_port = snap.as_ref().map(|s| s.armed_port).unwrap_or(0);
            if let Some(g) = snap.as_ref().and_then(|s| s.gnome.as_ref()) {
                let is_self = is_our_gnome_host_port_with_port(&g.http_host, &g.http_port, extra_port)
                    || is_our_gnome_host_port_with_port(&g.https_host, &g.https_port, extra_port)
                    || is_our_gnome_host_port_with_port(&g.socks_host, &g.socks_port, extra_port);
                if !is_self && !g.mode.is_empty() {
                    // Always restore hosts (including empty string "") so 127.0.0.1 is never left behind
                    let _ = try_cmd("gsettings", &["set", "org.gnome.system.proxy.http", "host", &g.http_host]);
                    if !g.http_port.is_empty() {
                        let _ = try_cmd("gsettings", &["set", "org.gnome.system.proxy.http", "port", &g.http_port]);
                    }
                    let _ = try_cmd("gsettings", &["set", "org.gnome.system.proxy.https", "host", &g.https_host]);
                    if !g.https_port.is_empty() {
                        let _ = try_cmd("gsettings", &["set", "org.gnome.system.proxy.https", "port", &g.https_port]);
                    }
                    let _ = try_cmd("gsettings", &["set", "org.gnome.system.proxy.socks", "host", &g.socks_host]);
                    if !g.socks_port.is_empty() {
                        let _ = try_cmd("gsettings", &["set", "org.gnome.system.proxy.socks", "port", &g.socks_port]);
                    }
                    if !g.ignore_hosts.is_empty() {
                        let _ = try_cmd("gsettings", &["set", "org.gnome.system.proxy", "ignore-hosts", &g.ignore_hosts]);
                    }
                    let _ = try_cmd("gsettings", &["set", "org.gnome.system.proxy", "mode", &g.mode]);
                } else {
                    let _ = clean_self_gnome_sync(true);
                }
            } else {
                let _ = clean_self_gnome_sync(has_marker);
            }
        }
        let mut kde_touched = false;
        if has_k6 {
            if let Some(k) = snap.as_ref().and_then(|s| s.kde6.as_ref()) {
                let is_self = is_our_proxy_str(&k.http_proxy)
                    || is_our_proxy_str(&k.https_proxy)
                    || is_our_proxy_str(&k.socks_proxy);
                if !is_self && !k.proxy_type.is_empty() {
                    let _ = try_cmd("kwriteconfig6", &["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "httpProxy", &k.http_proxy]);
                    let _ = try_cmd("kwriteconfig6", &["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "httpsProxy", &k.https_proxy]);
                    let _ = try_cmd("kwriteconfig6", &["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "socksProxy", &k.socks_proxy]);
                    let _ = try_cmd("kwriteconfig6", &["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "NoProxyFor", &k.no_proxy_for]);
                    let _ = try_cmd("kwriteconfig6", &["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ReversedException", &k.reversed_exception]);
                    let _ = try_cmd("kwriteconfig6", &["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ProxyType", &k.proxy_type]);
                    kde_touched = true;
                } else if clean_self_kde_sync("kwriteconfig6", has_kr6.then_some("kreadconfig6"), true) {
                    kde_touched = true;
                }
            } else if clean_self_kde_sync("kwriteconfig6", has_kr6.then_some("kreadconfig6"), has_marker) {
                kde_touched = true;
            }
        }
        if has_k5 {
            if let Some(k) = snap.as_ref().and_then(|s| s.kde5.as_ref()) {
                let is_self = is_our_proxy_str(&k.http_proxy)
                    || is_our_proxy_str(&k.https_proxy)
                    || is_our_proxy_str(&k.socks_proxy);
                if !is_self && !k.proxy_type.is_empty() {
                    let _ = try_cmd("kwriteconfig5", &["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "httpProxy", &k.http_proxy]);
                    let _ = try_cmd("kwriteconfig5", &["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "httpsProxy", &k.https_proxy]);
                    let _ = try_cmd("kwriteconfig5", &["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "socksProxy", &k.socks_proxy]);
                    let _ = try_cmd("kwriteconfig5", &["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "NoProxyFor", &k.no_proxy_for]);
                    let _ = try_cmd("kwriteconfig5", &["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ReversedException", &k.reversed_exception]);
                    let _ = try_cmd("kwriteconfig5", &["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ProxyType", &k.proxy_type]);
                    kde_touched = true;
                } else if clean_self_kde_sync("kwriteconfig5", has_kr5.then_some("kreadconfig5"), true) {
                    kde_touched = true;
                }
            } else if clean_self_kde_sync("kwriteconfig5", has_kr5.then_some("kreadconfig5"), has_marker) {
                kde_touched = true;
            }
        }
        if kde_touched {
            notify_kde_proxy_changed_sync(has_dbus);
        }
        let _ = clean_systemd_user_proxy_sync(has_systemctl);
    }
    #[cfg(target_os = "windows")]
    {
        let mut win_touched = false;
        if let Some(w) = snap.as_ref().and_then(|s| s.win.as_ref()) {
            let is_self = is_our_proxy_str(&w.server);
            if !is_self {
                let _ = try_cmd("reg", &["add", WIN_PROXY_KEY, "/v", "ProxyServer", "/t", "REG_SZ", "/d", &w.server, "/f"]);
                let _ = try_cmd("reg", &["add", WIN_PROXY_KEY, "/v", "ProxyOverride", "/t", "REG_SZ", "/d", &w.override_list, "/f"]);
                let ad = w.auto_detect.unwrap_or(1).to_string();
                let _ = try_cmd("reg", &["add", WIN_PROXY_KEY, "/v", "AutoDetect", "/t", "REG_DWORD", "/d", &ad, "/f"]);
                let en = w.enable.to_string();
                let _ = try_cmd("reg", &["add", WIN_PROXY_KEY, "/v", "ProxyEnable", "/t", "REG_DWORD", "/d", &en, "/f"]);
            } else {
                let _ = try_cmd("reg", &["delete", WIN_PROXY_KEY, "/v", "ProxyServer", "/f"]);
                let _ = try_cmd("reg", &["add", WIN_PROXY_KEY, "/v", "AutoDetect", "/t", "REG_DWORD", "/d", "1", "/f"]);
                let _ = try_cmd("reg", &["add", WIN_PROXY_KEY, "/v", "ProxyEnable", "/t", "REG_DWORD", "/d", "0", "/f"]);
            }
            win_touched = true;
        } else {
            let cur_srv = try_cmd("reg", &["query", WIN_PROXY_KEY, "/v", "ProxyServer"])
                .as_deref()
                .and_then(|o| parse_reg_query_value(o, "ProxyServer"))
                .unwrap_or_default();
            if is_our_proxy_str(&cur_srv) || has_marker {
                if is_our_proxy_str(&cur_srv) {
                    let _ = try_cmd("reg", &["delete", WIN_PROXY_KEY, "/v", "ProxyServer", "/f"]);
                }
                let _ = try_cmd("reg", &["add", WIN_PROXY_KEY, "/v", "AutoDetect", "/t", "REG_DWORD", "/d", "1", "/f"]);
                let _ = try_cmd("reg", &["add", WIN_PROXY_KEY, "/v", "ProxyEnable", "/t", "REG_DWORD", "/d", "0", "/f"]);
                win_touched = true;
            }
        }
        if win_touched {
            notify_wininet_proxy_changed();
        }
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = (snap, has_marker);
    }
    if has_marker {
        let _ = fs::remove_file(&marker);
    }
}

pub async fn apply_system_proxy_async() {
    let marker = data_path("proxy-prev.json");
    let port = effective_local_port();
    // Only capture snapshot if we haven't already armed proxy (preserve original corporate/MEB proxy!)
    if !marker.exists() {
        let mut snap = capture_proxy_snapshot_async().await;
        snap.armed_port = port;
        if let Ok(json) = serde_json::to_string(&snap) {
            let _ = write_atomic(&marker, &json);
        } else {
            let _ = write_atomic(&marker, &format!("{{\"armed\":true,\"armed_port\":{port}}}"));
        }
    }
    #[cfg_attr(target_os = "linux", allow(unused_variables))]
    let addr = format!("127.0.0.1:{port}");
    let port_s = port.to_string();
    // KDE Plasma 5/6 writes "scheme://host port" (space-separated) into kioslaverc; Chromium parses this natively.
    let http_kde = format!("http://127.0.0.1 {port}");
    let socks_kde = format!("socks://127.0.0.1 {port}");
    const KDE_NO_PROXY: &str = "localhost,127.0.0.1,10.0.0.0/8,172.16.0.0/12,192.168.0.0/16";
    #[cfg(target_os = "linux")]
    {
        let (has_gs, has_k6, has_k5, _, _, has_dbus, _) = linux_proxy_tools();
        let gs_task = async {
            if has_gs {
                let _ = tokio::join!(
                    try_cmd_async("gsettings", ["set", "org.gnome.system.proxy.http", "host", "127.0.0.1"]),
                    try_cmd_async("gsettings", ["set", "org.gnome.system.proxy.http", "port", &port_s]),
                    try_cmd_async("gsettings", ["set", "org.gnome.system.proxy.https", "host", "127.0.0.1"]),
                    try_cmd_async("gsettings", ["set", "org.gnome.system.proxy.https", "port", &port_s]),
                    try_cmd_async("gsettings", ["set", "org.gnome.system.proxy.socks", "host", "127.0.0.1"]),
                    try_cmd_async("gsettings", ["set", "org.gnome.system.proxy.socks", "port", &port_s]),
                    try_cmd_async(
                        "gsettings",
                        [
                            "set",
                            "org.gnome.system.proxy",
                            "ignore-hosts",
                            "['localhost', '127.0.0.0/8', '::1', '10.0.0.0/8', '172.16.0.0/12', '192.168.0.0/16']",
                        ],
                    ),
                );
                let _ = try_cmd_async("gsettings", ["set", "org.gnome.system.proxy", "mode", "manual"]).await;
            }
        };
        let k6_task = async {
            if has_k6 {
                let _ = tokio::join!(
                    try_cmd_async("kwriteconfig6", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "httpProxy", &http_kde]),
                    try_cmd_async("kwriteconfig6", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "httpsProxy", &http_kde]),
                    try_cmd_async("kwriteconfig6", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "socksProxy", &socks_kde]),
                    try_cmd_async("kwriteconfig6", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "NoProxyFor", KDE_NO_PROXY]),
                    try_cmd_async("kwriteconfig6", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ReversedException", "false"]),
                );
                let _ = try_cmd_async("kwriteconfig6", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ProxyType", "1"]).await;
            }
        };
        let k5_task = async {
            if has_k5 {
                let _ = tokio::join!(
                    try_cmd_async("kwriteconfig5", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "httpProxy", &http_kde]),
                    try_cmd_async("kwriteconfig5", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "httpsProxy", &http_kde]),
                    try_cmd_async("kwriteconfig5", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "socksProxy", &socks_kde]),
                    try_cmd_async("kwriteconfig5", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "NoProxyFor", KDE_NO_PROXY]),
                    try_cmd_async("kwriteconfig5", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ReversedException", "false"]),
                );
                let _ = try_cmd_async("kwriteconfig5", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ProxyType", "1"]).await;
            }
        };
        tokio::join!(gs_task, k6_task, k5_task);
        if has_k6 || has_k5 {
            notify_kde_proxy_changed_async(has_dbus).await;
        }
    }
    #[cfg(target_os = "windows")]
    {
        // Write ProxyServer, ProxyOverride, and disable WPAD AutoDetect FIRST, then enable ProxyEnable, then notify WinINet.
        let _ = tokio::join!(
            try_cmd_async("reg", ["add", WIN_PROXY_KEY, "/v", "ProxyServer", "/t", "REG_SZ", "/d", &addr, "/f"]),
            try_cmd_async("reg", ["add", WIN_PROXY_KEY, "/v", "ProxyOverride", "/t", "REG_SZ", "/d", WIN_PROXY_OVERRIDE, "/f"]),
            try_cmd_async("reg", ["add", WIN_PROXY_KEY, "/v", "AutoDetect", "/t", "REG_DWORD", "/d", "0", "/f"]),
        );
        let _ = try_cmd_async("reg", ["add", WIN_PROXY_KEY, "/v", "ProxyEnable", "/t", "REG_DWORD", "/d", "1", "/f"]).await;
        notify_wininet_proxy_changed();
        let _ = (port_s, http_kde, socks_kde, KDE_NO_PROXY);
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = (addr, port_s, http_kde, socks_kde, KDE_NO_PROXY);
    }
}

async fn clear_system_proxy_report_async() -> Vec<String> {
    let mut cleaned = Vec::new();
    let marker = data_path("proxy-prev.json");
    let has_marker = marker.exists();
    let snap = if has_marker {
        load_proxy_snapshot(&marker)
    } else {
        None
    };

    #[cfg(target_os = "linux")]
    {
        let (has_gs, has_k6, has_k5, has_kr6, has_kr5, has_dbus, has_systemctl) = linux_proxy_tools();
        let extra_port = snap.as_ref().map(|s| s.armed_port).unwrap_or(0);
        let gs_fut = async {
            if !has_gs {
                return false;
            }
            if let Some(g) = snap.as_ref().and_then(|s| s.gnome.as_ref()) {
                let is_self = is_our_gnome_host_port_with_port(&g.http_host, &g.http_port, extra_port)
                    || is_our_gnome_host_port_with_port(&g.https_host, &g.https_port, extra_port)
                    || is_our_gnome_host_port_with_port(&g.socks_host, &g.socks_port, extra_port);
                if !is_self && !g.mode.is_empty() {
                    let _ = tokio::join!(
                        try_cmd_async("gsettings", ["set", "org.gnome.system.proxy.http", "host", &g.http_host]),
                        try_cmd_async("gsettings", ["set", "org.gnome.system.proxy.https", "host", &g.https_host]),
                        try_cmd_async("gsettings", ["set", "org.gnome.system.proxy.socks", "host", &g.socks_host]),
                        async {
                            if !g.http_port.is_empty() {
                                let _ = try_cmd_async("gsettings", ["set", "org.gnome.system.proxy.http", "port", &g.http_port]).await;
                            }
                        },
                        async {
                            if !g.https_port.is_empty() {
                                let _ = try_cmd_async("gsettings", ["set", "org.gnome.system.proxy.https", "port", &g.https_port]).await;
                            }
                        },
                        async {
                            if !g.socks_port.is_empty() {
                                let _ = try_cmd_async("gsettings", ["set", "org.gnome.system.proxy.socks", "port", &g.socks_port]).await;
                            }
                        },
                        async {
                            if !g.ignore_hosts.is_empty() {
                                let _ = try_cmd_async("gsettings", ["set", "org.gnome.system.proxy", "ignore-hosts", &g.ignore_hosts]).await;
                            }
                        },
                    );
                    let _ = try_cmd_async("gsettings", ["set", "org.gnome.system.proxy", "mode", &g.mode]).await;
                    return true;
                }
                return clean_self_gnome_async(true).await;
            }
            clean_self_gnome_async(has_marker).await
        };
        let k6_fut = async {
            if !has_k6 {
                return false;
            }
            if let Some(k) = snap.as_ref().and_then(|s| s.kde6.as_ref()) {
                let is_self = is_our_proxy_str(&k.http_proxy)
                    || is_our_proxy_str(&k.https_proxy)
                    || is_our_proxy_str(&k.socks_proxy);
                if !is_self && !k.proxy_type.is_empty() {
                    let _ = tokio::join!(
                        try_cmd_async("kwriteconfig6", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "httpProxy", &k.http_proxy]),
                        try_cmd_async("kwriteconfig6", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "httpsProxy", &k.https_proxy]),
                        try_cmd_async("kwriteconfig6", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "socksProxy", &k.socks_proxy]),
                        try_cmd_async("kwriteconfig6", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "NoProxyFor", &k.no_proxy_for]),
                        try_cmd_async("kwriteconfig6", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ReversedException", &k.reversed_exception]),
                    );
                    let _ = try_cmd_async("kwriteconfig6", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ProxyType", &k.proxy_type]).await;
                    return true;
                }
                return clean_self_kde_async("kwriteconfig6", has_kr6.then_some("kreadconfig6"), true).await;
            }
            clean_self_kde_async("kwriteconfig6", has_kr6.then_some("kreadconfig6"), has_marker).await
        };
        let k5_fut = async {
            if !has_k5 {
                return false;
            }
            if let Some(k) = snap.as_ref().and_then(|s| s.kde5.as_ref()) {
                let is_self = is_our_proxy_str(&k.http_proxy)
                    || is_our_proxy_str(&k.https_proxy)
                    || is_our_proxy_str(&k.socks_proxy);
                if !is_self && !k.proxy_type.is_empty() {
                    let _ = tokio::join!(
                        try_cmd_async("kwriteconfig5", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "httpProxy", &k.http_proxy]),
                        try_cmd_async("kwriteconfig5", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "httpsProxy", &k.https_proxy]),
                        try_cmd_async("kwriteconfig5", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "socksProxy", &k.socks_proxy]),
                        try_cmd_async("kwriteconfig5", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "NoProxyFor", &k.no_proxy_for]),
                        try_cmd_async("kwriteconfig5", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ReversedException", &k.reversed_exception]),
                    );
                    let _ = try_cmd_async("kwriteconfig5", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ProxyType", &k.proxy_type]).await;
                    return true;
                }
                return clean_self_kde_async("kwriteconfig5", has_kr5.then_some("kreadconfig5"), true).await;
            }
            clean_self_kde_async("kwriteconfig5", has_kr5.then_some("kreadconfig5"), has_marker).await
        };
        let sd_fut = clean_systemd_user_proxy_async(has_systemctl);

        let (gs_done, k6_done, k5_done, sd_done) = tokio::join!(gs_fut, k6_fut, k5_fut, sd_fut);
        if gs_done {
            cleaned.push("GNOME".into());
        }
        if k6_done || k5_done {
            notify_kde_proxy_changed_async(has_dbus).await;
            cleaned.push("KDE".into());
        }
        if sd_done {
            cleaned.push("systemd-user".into());
        }
    }
    #[cfg(target_os = "windows")]
    {
        let mut win_touched = false;
        if let Some(w) = snap.as_ref().and_then(|s| s.win.as_ref()) {
            let is_self = is_our_proxy_str(&w.server);
            if !is_self {
                let ad = w.auto_detect.unwrap_or(1).to_string();
                let _ = tokio::join!(
                    try_cmd_async("reg", ["add", WIN_PROXY_KEY, "/v", "ProxyServer", "/t", "REG_SZ", "/d", &w.server, "/f"]),
                    try_cmd_async("reg", ["add", WIN_PROXY_KEY, "/v", "ProxyOverride", "/t", "REG_SZ", "/d", &w.override_list, "/f"]),
                    try_cmd_async("reg", ["add", WIN_PROXY_KEY, "/v", "AutoDetect", "/t", "REG_DWORD", "/d", &ad, "/f"]),
                );
                let en = w.enable.to_string();
                let _ = try_cmd_async("reg", ["add", WIN_PROXY_KEY, "/v", "ProxyEnable", "/t", "REG_DWORD", "/d", &en, "/f"]).await;
            } else {
                let _ = tokio::join!(
                    try_cmd_async("reg", ["delete", WIN_PROXY_KEY, "/v", "ProxyServer", "/f"]),
                    try_cmd_async("reg", ["add", WIN_PROXY_KEY, "/v", "AutoDetect", "/t", "REG_DWORD", "/d", "1", "/f"]),
                );
                let _ = try_cmd_async("reg", ["add", WIN_PROXY_KEY, "/v", "ProxyEnable", "/t", "REG_DWORD", "/d", "0", "/f"]).await;
            }
            win_touched = true;
        } else {
            let cur_srv = try_cmd_async("reg", ["query", WIN_PROXY_KEY, "/v", "ProxyServer"])
                .await
                .as_deref()
                .and_then(|o| parse_reg_query_value(o, "ProxyServer"))
                .unwrap_or_default();
            if is_our_proxy_str(&cur_srv) || has_marker {
                if is_our_proxy_str(&cur_srv) {
                    let _ = try_cmd_async("reg", ["delete", WIN_PROXY_KEY, "/v", "ProxyServer", "/f"]).await;
                }
                let _ = try_cmd_async("reg", ["add", WIN_PROXY_KEY, "/v", "AutoDetect", "/t", "REG_DWORD", "/d", "1", "/f"]).await;
                let _ = try_cmd_async("reg", ["add", WIN_PROXY_KEY, "/v", "ProxyEnable", "/t", "REG_DWORD", "/d", "0", "/f"]).await;
                win_touched = true;
            }
        }
        if win_touched {
            notify_wininet_proxy_changed();
            cleaned.push("Windows Proxy".into());
        }
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = (snap, has_marker);
    }
    if has_marker {
        let _ = fs::remove_file(&marker);
        cleaned.push("proxy-prev.json".into());
    }
    cleaned
}

pub async fn clear_system_proxy_async() {
    let _ = clear_system_proxy_report_async().await;
}

/// Emergency network hygiene repair: unconditionally removes any stale Aether proxy settings
/// across KDE/GNOME/Windows/systemd-user, removes `proxy-prev.json`, and checks DNS/internet reachability.
pub async fn repair_network_state() -> String {
    let cleaned = clear_system_proxy_report_async().await;
    let dns_ok = tokio::time::timeout(
        Duration::from_secs(3),
        tokio::net::lookup_host(("cloudflare.com", 443)),
    )
    .await
    .map(|r| r.is_ok())
    .unwrap_or(false);

    let net_ok = if dns_ok {
        true
    } else {
        tokio::time::timeout(
            Duration::from_secs(3),
            tokio::net::TcpStream::connect(("1.1.1.1", 443)),
        )
        .await
        .map(|r| r.is_ok())
        .unwrap_or(false)
    };

    let clean_part = if cleaned.is_empty() {
        "Artık proxy bulunamadı / No stale proxy".to_string()
    } else {
        format!("Temizlendi / Cleaned: {}", cleaned.join(", "))
    };
    let net_part = if dns_ok {
        "DNS & İnternet: OK"
    } else if net_ok {
        "İnternet: OK (DNS yavaş/engelli)"
    } else {
        "İnternet: Erişilemiyor / Offline"
    };
    format!("{clean_part} · {net_part}")
}

#[cfg(target_os = "linux")]
fn autostart_desktop_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("autostart")
        .join("aether-vpn.desktop")
}

#[allow(dead_code)]
pub fn is_autostart_enabled() -> bool {
    #[cfg(target_os = "linux")]
    {
        autostart_desktop_path().exists()
    }
    #[cfg(target_os = "windows")]
    {
        try_cmd("reg", &["query", WIN_RUN_KEY, "/v", "AetherVPN"]).is_some()
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        false
    }
}

#[allow(dead_code)]
pub fn set_autostart(enabled: bool) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        let path = autostart_desktop_path();
        if !enabled {
            if path.exists() {
                fs::remove_file(&path).map_err(|e| format!("autostart silinemedi: {e}"))?;
            }
            return Ok(());
        }
        let exe_str = std::env::var("APPIMAGE")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| {
                std::env::current_exe()
                    .ok()
                    .map(|p| p.to_string_lossy().to_string())
            })
            .ok_or_else(|| "Uygulama yolu bulunamadı".to_string())?;
        let exec_line = if exe_str.contains(' ') || exe_str.contains('"') {
            format!("\"{}\"", exe_str.replace('\\', "\\\\").replace('"', "\\\""))
        } else {
            exe_str
        };
        let desktop_entry = format!(
            "[Desktop Entry]\nType=Application\nName=Aether VPN\nComment=Aether VPN Client\nExec={exec_line}\nIcon=aether-vpn\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
        );
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("autostart dizini oluşturulamadı: {e}"))?;
        }
        fs::write(&path, desktop_entry).map_err(|e| format!("autostart yazılamadı: {e}"))?;
        Ok(())
    }
    #[cfg(target_os = "windows")]
    {
        if !enabled {
            let _ = try_cmd("reg", &["delete", WIN_RUN_KEY, "/v", "AetherVPN", "/f"]);
            return Ok(());
        }
        let exe = std::env::current_exe().map_err(|e| format!("Uygulama yolu bulunamadı: {e}"))?;
        let quoted = format!("\"{}\"", exe.display());
        try_cmd(
            "reg",
            &[
                "add",
                WIN_RUN_KEY,
                "/v",
                "AetherVPN",
                "/t",
                "REG_SZ",
                "/d",
                &quoted,
                "/f",
            ],
        )
        .ok_or_else(|| "Windows otomatik başlatma kaydı yazılamadı".to_string())?;
        Ok(())
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = enabled;
        Err("Bu platformda otomatik başlatma desteklenmiyor".into())
    }
}

fn prepare_gecko_profile(dir_name: &str) -> Result<PathBuf, String> {
    let port = effective_local_port();
    let profile_dir = data_path(dir_name);
    fs::create_dir_all(&profile_dir).map_err(|e| format!("tarayıcı profili oluşturulamadı: {e}"))?;
    let user_js = format!(
        r#"// Managed by Aether VPN (isolated browser profile)
user_pref("network.proxy.type", 1);
user_pref("network.proxy.http", "127.0.0.1");
user_pref("network.proxy.http_port", {port});
user_pref("network.proxy.ssl", "127.0.0.1");
user_pref("network.proxy.ssl_port", {port});
user_pref("network.proxy.socks", "127.0.0.1");
user_pref("network.proxy.socks_port", {port});
user_pref("network.proxy.socks_version", 5);
user_pref("network.proxy.socks_remote_dns", true);
user_pref("network.proxy.share_proxy_settings", false);
user_pref("network.proxy.no_proxies_on", "localhost, 127.0.0.1");
"#
    );
    write_atomic(&profile_dir.join("user.js"), &user_js)?;
    Ok(profile_dir)
}

fn spawn_browser_detached(mut cmd: Command, name: String) -> BrowserLaunchResult {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    match cmd.spawn() {
        Ok(mut child) => {
            // Reap child in background so Linux does not accumulate zombie processes.
            let _ = std::thread::Builder::new()
                .name("aether-browser-reap".into())
                .spawn(move || {
                    let _ = child.wait();
                });
            BrowserLaunchResult {
                ok: true,
                browser: Some(name),
                error: None,
            }
        }
        Err(e) => BrowserLaunchResult {
            ok: false,
            browser: None,
            error: Some(format!("Tarayıcı başlatılamadı: {e}")),
        },
    }
}

pub fn launch_isolated_browser() -> BrowserLaunchResult {
    let port = effective_local_port();
    let profile_dir = data_path("browser-profile");
    let proxy_arg = format!("--proxy-server=http://127.0.0.1:{port}");
    let resolver_arg = "--host-resolver-rules=MAP * ~NOTFOUND , EXCLUDE 127.0.0.1".to_string();
    let profile_arg = format!("--user-data-dir={}", profile_dir.display());
    let common_args = [
        proxy_arg,
        resolver_arg,
        profile_arg,
        "--no-first-run".into(),
        "--no-default-browser-check".into(),
        "https://www.google.com".into(),
    ];

    let candidates: Vec<String> = {
        #[cfg(target_os = "windows")]
        {
            let pf = std::env::var("PROGRAMFILES").unwrap_or_else(|_| r"C:\Program Files".into());
            let pf86 =
                std::env::var("PROGRAMFILES(X86)").unwrap_or_else(|_| r"C:\Program Files (x86)".into());
            let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
            vec![
                format!(r"{pf}\Google\Chrome\Application\chrome.exe"),
                format!(r"{pf86}\Google\Chrome\Application\chrome.exe"),
                format!(r"{local}\Google\Chrome\Application\chrome.exe"),
                format!(r"{pf}\BraveSoftware\Brave-Browser\Application\brave.exe"),
                format!(r"{local}\BraveSoftware\Brave-Browser\Application\brave.exe"),
                format!(r"{local}\Vivaldi\Application\vivaldi.exe"),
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

    if let Some(exe) = candidates
        .into_iter()
        .find(|p| std::path::Path::new(p).exists())
    {
        let mut cmd = Command::new(&exe);
        cmd.args(&common_args);
        let name = std::path::Path::new(&exe)
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or(exe);
        return spawn_browser_detached(cmd, name);
    }

    #[cfg(target_os = "linux")]
    let has_flatpak = which::which("flatpak").is_ok();

    #[cfg(target_os = "linux")]
    if has_flatpak {
        for app_id in [
            "com.google.Chrome",
            "com.brave.Browser",
            "org.chromium.Chromium",
            "com.microsoft.Edge",
        ] {
            if try_cmd("flatpak", &["info", app_id]).is_some() {
                let mut cmd = Command::new("flatpak");
                cmd.arg("run")
                    .arg(format!("--filesystem={}", profile_dir.display()))
                    .arg(app_id)
                    .args(&common_args);
                let res = spawn_browser_detached(cmd, app_id.to_string());
                if res.ok {
                    return res;
                }
            }
        }
    }

    // Fallback: Firefox / Zen Browser with isolated Gecko user.js profile
    let gecko_candidates: Vec<String> = {
        #[cfg(target_os = "windows")]
        {
            let pf = std::env::var("PROGRAMFILES").unwrap_or_else(|_| r"C:\Program Files".into());
            let pf86 =
                std::env::var("PROGRAMFILES(X86)").unwrap_or_else(|_| r"C:\Program Files (x86)".into());
            vec![
                format!(r"{pf}\Mozilla Firefox\firefox.exe"),
                format!(r"{pf86}\Mozilla Firefox\firefox.exe"),
                format!(r"{pf}\Zen Browser\zen.exe"),
            ]
        }
        #[cfg(not(target_os = "windows"))]
        {
            ["firefox", "firefox-esr", "zen-browser", "zen"]
                .iter()
                .filter_map(|b| which::which(b).ok())
                .map(|p| p.to_string_lossy().to_string())
                .collect()
        }
    };

    if let Some(exe) = gecko_candidates
        .into_iter()
        .find(|p| std::path::Path::new(p).exists())
    {
        if let Ok(gecko_dir) = prepare_gecko_profile("gecko-profile") {
            let mut cmd = Command::new(&exe);
            cmd.arg("-no-remote")
                .arg("-profile")
                .arg(&gecko_dir)
                .arg("https://www.google.com");
            let name = std::path::Path::new(&exe)
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or(exe);
            return spawn_browser_detached(cmd, name);
        }
    }

    #[cfg(target_os = "linux")]
    if has_flatpak {
        for app_id in ["org.mozilla.firefox", "app.zen_browser.zen"] {
            if try_cmd("flatpak", &["info", app_id]).is_some() {
                if let Ok(gecko_dir) = prepare_gecko_profile("gecko-profile") {
                    let mut cmd = Command::new("flatpak");
                    cmd.arg("run")
                        .arg(format!("--filesystem={}", gecko_dir.display()))
                        .arg(app_id)
                        .arg("-no-remote")
                        .arg("-profile")
                        .arg(&gecko_dir)
                        .arg("https://www.google.com");
                    let res = spawn_browser_detached(cmd, app_id.to_string());
                    if res.ok {
                        return res;
                    }
                }
            }
        }
    }

    BrowserLaunchResult {
        ok: false,
        browser: None,
        error: Some("Chrome/Brave/Edge/Firefox/Zen bulunamadı".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_self_proxy_strings_and_systemd_env() {
        assert!(is_our_proxy_str(&format!("http://127.0.0.1:{LOCAL_PORT}")));
        assert!(is_our_proxy_str(&format!("http://127.0.0.1 {LOCAL_PORT}")));
        assert!(is_our_proxy_str(&format!("socks5://127.0.0.1:{LOCAL_PORT}")));
        assert!(!is_our_proxy_str("http://10.0.0.1:8080"));
        assert!(!is_our_proxy_str(""));

        #[cfg(target_os = "linux")]
        {
            let env = format!(
                "HOME=/home/user\nhttp_proxy=http://127.0.0.1:{LOCAL_PORT}\nHTTPS_PROXY=http://127.0.0.1:{LOCAL_PORT}\nno_proxy=localhost,127.0.0.1\nOTHER=1\n"
            );
            let keys = find_poisoned_systemd_env_keys(&env);
            assert!(keys.contains(&"http_proxy"));
            assert!(keys.contains(&"HTTPS_PROXY"));
            assert!(keys.contains(&"no_proxy"));
            assert!(!keys.contains(&"ALL_PROXY"));

            let clean_env = "HOME=/home/user\nhttp_proxy=http://10.0.0.1:8080\nno_proxy=localhost\n";
            assert!(find_poisoned_systemd_env_keys(clean_env).is_empty());
        }
    }
}
