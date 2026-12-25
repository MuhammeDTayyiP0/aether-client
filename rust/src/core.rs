use chrono::Utc;
use rand::Rng;
use sha2::{Digest, Sha256};
use std::collections::VecDeque;
use std::fs;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::task::JoinHandle;
use tokio::time::sleep;

#[cfg(target_os = "linux")]
use crate::links::build_tun_install_script;
use crate::links::{
    build_core_config, build_pkexec_wrapper, build_xray_config, fallback_candidates, is_reality,
    needs_xray, pick_profile, xray_pins, CoreConfigOpts, PKEXEC_AUTH_MARKER,
};
use crate::models::{
    Profile, StatusPayload, TrafficPayload, UplinkProxy, VlistPayload, LOCAL_PORT,
};
use crate::netprobe::{
    probe_exit_ip, probe_network, pull_remote_subscription, resolve_host_ipv4, warm_tls_cache,
};
use crate::store::{data_path, load_store, mask_subscription, save_store, save_store_bg, write_atomic};
use crate::sysproxy::{
    apply_system_proxy_async, clear_system_proxy, clear_system_proxy_async, detect_desktop_env,
    detect_uplink, system_proxy_support_info,
};

#[cfg(target_os = "linux")]
const LINUX_SYSTEM_CORE: &str = "/usr/local/lib/aether/aether-core";
const MAX_LOGS: usize = 200;

pub fn app_version() -> &'static str {
    option_env!("AETHER_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
}

#[derive(Debug, Clone)]
pub enum AppEvent {
    Status(StatusPayload),
    Traffic(TrafficPayload),
    Vlist(VlistPayload),
    VlistError(String),
    ShowWindow,
    DisconnectFromTray,
    QuitApp,
}

pub type EventSink = Arc<dyn Fn(AppEvent) + Send + Sync>;

fn apply_no_window(cmd: &mut Command) -> &mut Command {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd
}

pub struct CoreState {
    pub child: Option<Child>,
    pub child_via_pkexec: bool,
    pub xray_child: Option<Child>,
    pub active_id: Option<String>,
    pub exit_ip: String,
    pub latency_ms: u64,
    pub connected_at: u64,
    pub tun_active: bool,
    pub connect_seq: u64,
    pub traffic_task: Option<JoinHandle<()>>,
    pub logs: VecDeque<String>,
    pub cached_elevated: Option<bool>,
    pub cached_has_pkexec: Option<bool>,
    pub cached_core_ok: Option<bool>,
    pub cached_xray_ok: Option<bool>,
    pub cached_pw_core: Option<Option<PathBuf>>,
    pub sink: Option<EventSink>,
}

impl Default for CoreState {
    fn default() -> Self {
        Self {
            child: None,
            child_via_pkexec: false,
            xray_child: None,
            active_id: None,
            exit_ip: String::new(),
            latency_ms: 0,
            connected_at: 0,
            tun_active: false,
            connect_seq: 0,
            traffic_task: None,
            logs: VecDeque::with_capacity(MAX_LOGS),
            cached_elevated: None,
            cached_has_pkexec: None,
            cached_core_ok: None,
            cached_xray_ok: None,
            cached_pw_core: None,
            sink: None,
        }
    }
}

#[derive(Clone)]
pub struct CoreManager {
    pub inner: Arc<Mutex<CoreState>>,
}

impl CoreManager {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(CoreState::default())),
        }
    }

    pub fn set_sink(&self, sink: EventSink) {
        if let Ok(mut st) = self.inner.lock() {
            st.sink = Some(sink);
        }
    }

    pub fn emit(&self, ev: AppEvent) {
        let sink = self.inner.lock().ok().and_then(|s| s.sink.clone());
        if let Some(f) = sink {
            f(ev);
        }
    }

    pub fn is_running(&self) -> bool {
        self.inner
            .lock()
            .map(|s| s.child.is_some())
            .unwrap_or(false)
    }

    pub fn active_id(&self) -> Option<String> {
        self.inner.lock().ok().and_then(|s| s.active_id.clone())
    }

    pub fn push_log(&self, tag: &str, msg: &str) {
        let cleaned = msg.split_whitespace().collect::<Vec<_>>().join(" ");
        if cleaned.is_empty() {
            return;
        }
        let line = format!("{} [{}] {}", Utc::now().format("%H:%M:%S"), tag, cleaned);
        if let Ok(mut st) = self.inner.lock() {
            st.logs.push_back(line);
            while st.logs.len() > MAX_LOGS {
                st.logs.pop_front();
            }
        }
    }

    pub fn dump_logs(&self) -> String {
        self.inner
            .lock()
            .map(|st| st.logs.iter().cloned().collect::<Vec<_>>().join("\n"))
            .unwrap_or_default()
    }

    pub fn resolve_bin(base: &str) -> PathBuf {
        let name = if cfg!(target_os = "windows") {
            format!("{base}.exe")
        } else {
            base.to_string()
        };
        let os_dir = if cfg!(target_os = "windows") {
            "win"
        } else if cfg!(target_os = "macos") {
            "mac"
        } else {
            "linux"
        };

        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                // Portable / AppImage / NSIS side-by-side layout
                for rel in [
                    dir.join("resources").join("bin").join(os_dir).join(&name),
                    dir.join("resources").join("bin").join(&name),
                    dir.join("..").join("lib").join("aether-rs").join("resources").join("bin").join(os_dir).join(&name),
                    dir.join("..").join("share").join("aether-rs").join("resources").join("bin").join(os_dir).join(&name),
                    dir.join("..").join("resources").join("bin").join(os_dir).join(&name),
                ] {
                    if rel.exists() {
                        return rel;
                    }
                }
            }
        }

        #[cfg(target_os = "linux")]
        {
            let sys = PathBuf::from("/usr/lib/aether-rs/resources/bin/linux").join(&name);
            if sys.exists() {
                return sys;
            }
        }

        let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("resources")
            .join("bin")
            .join(os_dir)
            .join(&name);
        if dev.exists() {
            return dev;
        }
        // Fallback to parent Electron repo resources during local development
        let parent_repo = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("resources")
            .join("bin")
            .join(os_dir)
            .join(&name);
        if parent_repo.exists() {
            return parent_repo;
        }
        dev
    }

    pub fn has_pkexec() -> bool {
        cfg!(target_os = "linux") && which::which("pkexec").is_ok()
    }

    #[cfg(target_os = "linux")]
    fn sha256_file(path: &Path) -> Option<String> {
        let bytes = fs::read(path).ok()?;
        Some(hex::encode(Sha256::digest(&bytes)))
    }

    pub fn find_passwordless_tun_core() -> Option<PathBuf> {
        #[cfg(not(target_os = "linux"))]
        {
            None
        }
        #[cfg(target_os = "linux")]
        {
            let bundled = Self::resolve_bin("aether-core");
            let bundled_hash = Self::sha256_file(&bundled);
            for cand in [PathBuf::from(LINUX_SYSTEM_CORE), bundled] {
                if !cand.exists() {
                    continue;
                }
                if let Some(ref want) = bundled_hash {
                    if Self::sha256_file(&cand).as_deref() != Some(want.as_str()) {
                        continue;
                    }
                }
                if let Ok(out) = Command::new("getcap").arg(&cand).output() {
                    let s = String::from_utf8_lossy(&out.stdout);
                    if s.contains("cap_net_admin") && s.contains("ep") {
                        return Some(cand);
                    }
                }
            }
            None
        }
    }

    pub fn is_elevated() -> bool {
        #[cfg(target_os = "windows")]
        {
            let mut cmd = Command::new("fltmc");
            apply_no_window(&mut cmd);
            return cmd
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
        }
        #[cfg(target_os = "linux")]
        {
            if unsafe { libc::geteuid() } == 0 {
                return true;
            }
            return Self::find_passwordless_tun_core().is_some();
        }
        #[cfg(not(any(target_os = "windows", target_os = "linux")))]
        {
            false
        }
    }

    pub fn invalidate_caps_cache(&self) {
        if let Ok(mut st) = self.inner.lock() {
            st.cached_elevated = None;
            st.cached_pw_core = None;
        }
    }

    pub fn warm_caches(&self) {
        warm_tls_cache();
        let elevated = Self::is_elevated();
        let pkexec = Self::has_pkexec();
        let core_ok = Self::resolve_bin("aether-core").exists();
        let xray_ok = Self::resolve_bin("aether-xray").exists();
        let pw_core = Self::find_passwordless_tun_core();
        if let Ok(mut st) = self.inner.lock() {
            st.cached_elevated = Some(elevated);
            st.cached_has_pkexec = Some(pkexec);
            st.cached_core_ok = Some(core_ok);
            st.cached_xray_ok = Some(xray_ok);
            st.cached_pw_core = Some(pw_core);
        }
        self.emit(AppEvent::Status(self.status_payload(None, None)));
    }

    pub fn status_payload(
        &self,
        last_error: Option<String>,
        connecting_note: Option<String>,
    ) -> StatusPayload {
        let store = load_store();
        let (
            running,
            active_id,
            exit_ip,
            latency_ms,
            connected_at,
            tun_armed,
            c_elev,
            c_pkexec,
            c_core,
            c_xray,
        ) = self
            .inner
            .lock()
            .map(|st| {
                (
                    st.child.is_some(),
                    st.active_id.clone(),
                    st.exit_ip.clone(),
                    st.latency_ms,
                    st.connected_at,
                    st.tun_active,
                    st.cached_elevated,
                    st.cached_has_pkexec,
                    st.cached_core_ok,
                    st.cached_xray_ok,
                )
            })
            .unwrap_or((false, None, String::new(), 0, 0, false, None, None, None, None));

        let elevated = c_elev.unwrap_or_else(Self::is_elevated);
        let has_pkexec = c_pkexec.unwrap_or_else(Self::has_pkexec);
        let core_ok = c_core.unwrap_or_else(|| Self::resolve_bin("aether-core").exists());
        let xray_ok = c_xray.unwrap_or_else(|| Self::resolve_bin("aether-xray").exists());
        if c_elev.is_none() || c_pkexec.is_none() || c_core.is_none() || c_xray.is_none() {
            if let Ok(mut st) = self.inner.lock() {
                st.cached_elevated = Some(elevated);
                st.cached_has_pkexec = Some(has_pkexec);
                st.cached_core_ok = Some(core_ok);
                st.cached_xray_ok = Some(xray_ok);
            }
        }

        StatusPayload {
            running,
            active_id,
            core_ok,
            xray_ok,
            platform: if cfg!(target_os = "windows") {
                "win32".into()
            } else if cfg!(target_os = "macos") {
                "darwin".into()
            } else {
                "linux".into()
            },
            desktop_env: detect_desktop_env(),
            system_proxy: system_proxy_support_info(),
            version: app_version().to_string(),
            exit_ip,
            latency_ms,
            connected_at,
            tun_mode: store.tun_mode,
            tun_armed,
            tun_passwordless: elevated,
            can_install_tun_service: cfg!(target_os = "linux") && !elevated && has_pkexec,
            subscription: store
                .subscription
                .as_ref()
                .map(|s| mask_subscription(&s.url))
                .unwrap_or_default(),
            network: store.network,
            last_error,
            connecting_note,
        }
    }

    pub async fn pull_subscription(&self) -> Result<VlistPayload, String> {
        let st = load_store();
        let sub = st
            .subscription
            .ok_or_else(|| "Abonelik kodu girilmedi".to_string())?;
        let (running, tun_active) = self
            .inner
            .lock()
            .map(|s| (s.child.is_some(), s.tun_active))
            .unwrap_or((false, false));
        let via_local_vpn = running && !tun_active;
        let uplink = if via_local_vpn {
            Some(UplinkProxy {
                server: "127.0.0.1".into(),
                server_port: LOCAL_PORT,
            })
        } else {
            tokio::task::spawn_blocking(detect_uplink)
                .await
                .ok()
                .flatten()
        };
        let (remote, sub_info, net_info) =
            pull_remote_subscription(&sub.url, uplink.as_ref(), via_local_vpn, app_version())
                .await?;

        let mut fresh = load_store();
        let locals: Vec<Profile> = fresh
            .profiles
            .into_iter()
            .filter(|p| p.source == "local")
            .collect();
        let mut merged = remote;
        merged.extend(locals);
        fresh.profiles = merged;
        fresh.remote_at = Some(Utc::now().to_rfc3339());
        fresh.sub_info = sub_info;
        if let Some(n) = net_info {
            fresh.network = Some(n);
        }
        save_store(&fresh)?;
        Ok(VlistPayload {
            profiles: fresh.profiles,
            remote_at: fresh.remote_at,
            network: fresh.network,
            sub_info: fresh.sub_info,
        })
    }

    pub async fn stop_async(&self, emit_status: bool) {
        let (mut child, pkexec, mut xray, task) = {
            let Ok(mut st) = self.inner.lock() else {
                return;
            };
            st.connect_seq += 1;
            st.active_id = None;
            st.exit_ip.clear();
            st.latency_ms = 0;
            st.connected_at = 0;
            st.tun_active = false;
            (
                st.child.take(),
                std::mem::replace(&mut st.child_via_pkexec, false),
                st.xray_child.take(),
                st.traffic_task.take(),
            )
        };
        if let Some(t) = task {
            t.abort();
        }
        if child.is_some() || xray.is_some() {
            let _ = tokio::task::spawn_blocking(move || {
                if let Some(ref mut c) = child {
                    if pkexec {
                        drop(c.stdin.take());
                        std::thread::sleep(Duration::from_millis(180));
                    }
                    let _ = c.kill();
                    let _ = c.wait();
                }
                if let Some(ref mut x) = xray {
                    let _ = x.kill();
                    let _ = x.wait();
                }
            })
            .await;
        }
        clear_system_proxy_async().await;
        if emit_status {
            self.emit(AppEvent::Status(self.status_payload(None, None)));
        }
    }

    pub fn stop_sync(&self) {
        let (mut child, pkexec, mut xray, task) = {
            let Ok(mut st) = self.inner.lock() else {
                return;
            };
            st.connect_seq += 1;
            st.active_id = None;
            st.exit_ip.clear();
            st.latency_ms = 0;
            st.connected_at = 0;
            st.tun_active = false;
            (
                st.child.take(),
                std::mem::replace(&mut st.child_via_pkexec, false),
                st.xray_child.take(),
                st.traffic_task.take(),
            )
        };
        if let Some(t) = task {
            t.abort();
        }
        if let Some(ref mut c) = child {
            if pkexec {
                drop(c.stdin.take());
                std::thread::sleep(Duration::from_millis(220));
            }
            let _ = c.kill();
            let _ = c.wait();
        }
        if let Some(ref mut x) = xray {
            let _ = x.kill();
            let _ = x.wait();
        }
        clear_system_proxy();
    }

    fn alloc_port() -> Option<u16> {
        TcpListener::bind(("127.0.0.1", 0))
            .ok()
            .and_then(|l| l.local_addr().ok())
            .map(|a| a.port())
    }

    fn is_port_free(port: u16) -> bool {
        TcpListener::bind(("127.0.0.1", port)).is_ok()
    }

    fn is_host_ipv6_enabled() -> bool {
        #[cfg(target_os = "linux")]
        {
            for p in [
                "/proc/sys/net/ipv6/conf/all/disable_ipv6",
                "/proc/sys/net/ipv6/conf/default/disable_ipv6",
            ] {
                if let Ok(v) = fs::read_to_string(p) {
                    if v.trim() == "1" {
                        return false;
                    }
                }
            }
        }
        true
    }

    async fn wait_port(port: u16, timeout_ms: u64) -> Result<(), String> {
        let deadline = tokio::time::Instant::now() + Duration::from_millis(timeout_ms);
        while tokio::time::Instant::now() < deadline {
            if TcpStream::connect(("127.0.0.1", port)).await.is_ok() {
                return Ok(());
            }
            sleep(Duration::from_millis(20)).await;
        }
        Err("cekirdek portu acilmadi".into())
    }

    fn spawn_traffic_monitor(
        &self,
        api_port: u16,
        api_secret: String,
        connected_at: u64,
        tun: bool,
    ) {
        let mgr = self.clone();
        let handle = tokio::spawn(async move {
            let mut total_up: u64 = 0;
            let mut total_down: u64 = 0;

            if api_port > 0 {
                if let Ok(mut stream) = TcpStream::connect(("127.0.0.1", api_port)).await {
                    let auth = if api_secret.is_empty() {
                        String::new()
                    } else {
                        format!("Authorization: Bearer {api_secret}\r\n")
                    };
                    let req = format!(
                        "GET /traffic HTTP/1.1\r\nHost: 127.0.0.1:{api_port}\r\n{auth}Connection: keep-alive\r\n\r\n"
                    );
                    if stream.write_all(req.as_bytes()).await.is_ok() {
                        let mut reader = BufReader::new(stream);
                        let mut line = String::new();
                        loop {
                            line.clear();
                            match reader.read_line(&mut line).await {
                                Ok(0) | Err(_) => break,
                                Ok(_) if line == "\r\n" || line == "\n" => break,
                                Ok(_) => {}
                            }
                        }
                        loop {
                            line.clear();
                            match reader.read_line(&mut line).await {
                                Ok(0) | Err(_) => break,
                                Ok(_) => {
                                    let t = line.trim();
                                    if !t.starts_with('{') {
                                        continue;
                                    }
                                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(t) {
                                        let up = v.get("up").and_then(|x| x.as_u64()).unwrap_or(0);
                                        let down =
                                            v.get("down").and_then(|x| x.as_u64()).unwrap_or(0);
                                        total_up += up;
                                        total_down += down;
                                        mgr.emit(AppEvent::Traffic(TrafficPayload {
                                            up_bps: up,
                                            down_bps: down,
                                            total_up,
                                            total_down,
                                            connected_at,
                                        }));
                                    }
                                }
                            }
                        }
                    }
                }
            }

            #[cfg(target_os = "linux")]
            if tun {
                let mut prev_rx: Option<u64> = None;
                let mut prev_tx: Option<u64> = None;
                loop {
                    sleep(Duration::from_secs(1)).await;
                    if !mgr.is_running() {
                        break;
                    }
                    let rx = fs::read_to_string("/sys/class/net/aether-tun/statistics/rx_bytes")
                        .ok()
                        .and_then(|s| s.trim().parse::<u64>().ok());
                    let tx = fs::read_to_string("/sys/class/net/aether-tun/statistics/tx_bytes")
                        .ok()
                        .and_then(|s| s.trim().parse::<u64>().ok());
                    if let (Some(r), Some(t)) = (rx, tx) {
                        if let (Some(pr), Some(pt)) = (prev_rx, prev_tx) {
                            let up = r.saturating_sub(pr);
                            let down = t.saturating_sub(pt);
                            total_up += up;
                            total_down += down;
                            mgr.emit(AppEvent::Traffic(TrafficPayload {
                                up_bps: up,
                                down_bps: down,
                                total_up,
                                total_down,
                                connected_at,
                            }));
                        }
                        prev_rx = Some(r);
                        prev_tx = Some(t);
                    }
                }
            }
            let _ = (mgr, tun);
        });

        if let Ok(mut st) = self.inner.lock() {
            st.traffic_task = Some(handle);
        }
    }

    async fn start_single_profile(
        &self,
        profile: &Profile,
        seq: u64,
        is_tun: bool,
        use_pkexec: bool,
        core_bin: &Path,
        xray_bin: &Path,
        uplink: Option<&UplinkProxy>,
    ) -> Result<StatusPayload, String> {
        let reality = is_reality(&profile.outbound);
        let server = profile
            .outbound
            .get("server")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let port = profile
            .outbound
            .get("server_port")
            .and_then(|v| v.as_u64())
            .unwrap_or(443) as u16;
        let sni = profile
            .outbound
            .pointer("/tls/server_name")
            .and_then(|v| v.as_str())
            .unwrap_or(server);

        let via_xray = needs_xray(&profile.outbound);
        let bypass_target = if is_tun {
            uplink.map(|u| u.server.as_str()).unwrap_or(server)
        } else {
            ""
        };
        let (network, bypass_ips) = tokio::join!(
            async {
                if reality {
                    None
                } else {
                    probe_network(server, sni, port, uplink).await
                }
            },
            async {
                if !bypass_target.is_empty() {
                    resolve_host_ipv4(bypass_target).await
                } else {
                    Vec::new()
                }
            }
        );
        if let Some(ref info) = network {
            let mut st = load_store();
            st.network = Some(info.clone());
            save_store_bg(st);
        }

        if self.current_seq() != seq {
            return Err("iptal edildi".into());
        }

        let insecure = !reality && network.as_ref().map(|n| n.mitm).unwrap_or(false);
        self.push_log(
            "core",
            &format!(
                "baslatiliyor: {} ({}/{}, tun={}, viaXray={})",
                profile.name, profile.meta.proto, profile.meta.net, is_tun, via_xray
            ),
        );

        let mut dial_address = String::new();
        if is_tun
            && uplink.is_none()
            && via_xray
            && !bypass_ips.is_empty()
            && !server.is_empty()
            && server.parse::<std::net::IpAddr>().is_err()
        {
            dial_address = bypass_ips[0].clone();
        }

        let mut xray_port: u16 = 0;
        if via_xray {
            if !xray_bin.exists() {
                return Err(
                    "Bu hat için yerleşik Xray çekirdeği bulunamadı (resources/bin/aether-xray)."
                        .into(),
                );
            }
            xray_port = Self::alloc_port().ok_or("Xray portu ayrilamadi")?;
            let pins = xray_pins(&profile.outbound, network.as_ref());
            let xcfg = build_xray_config(&profile.outbound, &pins, uplink, xray_port, &dial_address);
            let xcfg_path = data_path("xray-active.json");
            write_atomic(
                &xcfg_path,
                &serde_json::to_string_pretty(&xcfg).map_err(|e| e.to_string())?,
            )?;
            let mut xcmd = Command::new(xray_bin);
            apply_no_window(&mut xcmd);
            let xproc = xcmd
                .args(["run", "-c"])
                .arg(&xcfg_path)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| format!("xray baslatilamadi: {e}"))?;
            if let Ok(mut st) = self.inner.lock() {
                st.xray_child = Some(xproc);
            }
            Self::wait_port(xray_port, 6000).await?;
        }

        if !Self::is_port_free(LOCAL_PORT) {
            self.stop_async(false).await;
            return Err(format!(
                "Yerel proxy portu ({LOCAL_PORT}) başka bir uygulama tarafından kullanılıyor."
            ));
        }

        let api_port = Self::alloc_port().unwrap_or(0);
        let api_secret: String = if api_port > 0 {
            let bytes: [u8; 12] = rand::thread_rng().gen();
            hex::encode(bytes)
        } else {
            String::new()
        };

        let xray_proc_name = xray_bin
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let xray_path_str = fs::canonicalize(xray_bin)
            .unwrap_or_else(|_| xray_bin.to_path_buf())
            .to_string_lossy()
            .to_string();

        let cfg = build_core_config(
            &profile.outbound,
            &CoreConfigOpts {
                tun: is_tun,
                insecure,
                uplink,
                local_port: LOCAL_PORT,
                xray_port,
                xray_process: &xray_proc_name,
                xray_path: &xray_path_str,
                ipv6: if is_tun { Self::is_host_ipv6_enabled() } else { true },
                bypass_ips: &bypass_ips,
                api_port,
                api_secret: &api_secret,
            },
        );
        let cfg_path = data_path("active.json");
        write_atomic(
            &cfg_path,
            &serde_json::to_string_pretty(&cfg).map_err(|e| e.to_string())?,
        )?;

        let proc = if is_tun && use_pkexec {
            self.emit(AppEvent::Status(self.status_payload(
                None,
                Some("Yönetici şifresi bekleniyor…".into()),
            )));
            let mut p = Command::new("pkexec")
                .args(["sh", "-c", &build_pkexec_wrapper(), "_"])
                .arg(core_bin)
                .arg(&cfg_path)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|e| format!("pkexec baslatilamadi: {e}"))?;

            let stderr = p.stderr.take().ok_or("pkexec stderr alinamadi")?;
            let auth_ok = tokio::task::spawn_blocking(move || {
                use std::io::BufRead;
                let mut reader = std::io::BufReader::new(stderr);
                let mut line = String::new();
                while let Ok(n) = reader.read_line(&mut line) {
                    if n == 0 {
                        return false;
                    }
                    if line.contains(PKEXEC_AUTH_MARKER) {
                        return true;
                    }
                    line.clear();
                }
                false
            })
            .await
            .unwrap_or(false);

            if !auth_ok {
                let _ = p.kill();
                return Err("Yönetici yetkilendirmesi iptal edildi.".into());
            }
            if let Some(ref mut stdin) = p.stdin {
                use std::io::Write;
                let _ = stdin.write_all(b"START\n");
                let _ = stdin.flush();
            }
            self.emit(AppEvent::Status(self.status_payload(
                None,
                Some("TUN arayüzü başlatılıyor…".into()),
            )));
            p
        } else {
            if is_tun {
                self.emit(AppEvent::Status(self.status_payload(
                    None,
                    Some("TUN arayüzü başlatılıyor…".into()),
                )));
            }
            let mut ccmd = Command::new(core_bin);
            apply_no_window(&mut ccmd);
            ccmd.args(["run", "-c"])
                .arg(&cfg_path)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| format!("cekirdek baslatilamadi: {e}"))?
        };

        if let Ok(mut st) = self.inner.lock() {
            st.child = Some(proc);
            st.child_via_pkexec = is_tun && use_pkexec;
            st.active_id = Some(profile.id.clone());
            st.tun_active = is_tun;
        }

        Self::wait_port(LOCAL_PORT, 9000).await?;

        let mut exit_res = Err("tunel zaman asimi".to_string());
        for i in 0..4 {
            if self.current_seq() != seq {
                self.stop_async(false).await;
                return Err("iptal edildi".into());
            }
            match probe_exit_ip(true).await {
                Ok(r) => {
                    exit_res = Ok(r);
                    break;
                }
                Err(e) => exit_res = Err(e),
            }
            sleep(Duration::from_millis(300 + i * 220)).await;
        }
        let mut final_res = exit_res?;

        if is_tun {
            let mut direct_ok = None;
            for i in 0..3 {
                if self.current_seq() != seq {
                    self.stop_async(false).await;
                    return Err("iptal edildi".into());
                }
                if let Ok(r) = probe_exit_ip(false).await {
                    direct_ok = Some(r);
                    break;
                }
                sleep(Duration::from_millis(400 + i * 300)).await;
            }
            if let Some(d) = direct_ok {
                final_res = d;
            } else {
                self.stop_async(false).await;
                return Err("TUN arayüzünden internet trafiği geçmedi.".into());
            }
            clear_system_proxy_async().await;
        } else {
            apply_system_proxy_async().await;
        }

        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        if let Ok(mut st) = self.inner.lock() {
            st.exit_ip = final_res.0;
            st.latency_ms = final_res.1;
            st.connected_at = now_ms;
            st.active_id = Some(profile.id.clone());
        }
        self.spawn_traffic_monitor(api_port, api_secret, now_ms, is_tun);
        let payload = self.status_payload(None, Some(String::new()));
        self.emit(AppEvent::Status(payload.clone()));
        Ok(payload)
    }

    fn current_seq(&self) -> u64 {
        self.inner.lock().map(|s| s.connect_seq).unwrap_or(0)
    }

    pub async fn start_core(&self, id: &str, transport: &str) -> Result<StatusPayload, String> {
        self.stop_async(false).await;
        let seq = {
            let mut st = self.inner.lock().map_err(|_| "lock")?;
            st.connect_seq += 1;
            st.connect_seq
        };

        let store = load_store();
        let bundled_core = Self::resolve_bin("aether-core");
        let xray_bin = Self::resolve_bin("aether-xray");
        if !bundled_core.exists() {
            return Err("Çekirdek bulunamadı — GitHub Release paketini kullanın.".into());
        }

        let is_tun = store.tun_mode;
        #[allow(unused_mut)]
        let mut use_pkexec = false;
        #[allow(unused_mut)]
        let mut core_bin = bundled_core.clone();

        if is_tun {
            let (c_elev, c_pw, c_pk) = self
                .inner
                .lock()
                .map(|s| (s.cached_elevated, s.cached_pw_core.clone(), s.cached_has_pkexec))
                .unwrap_or((None, None, None));
            #[cfg(target_os = "windows")]
            {
                let _ = (c_pw, c_pk);
                let elev = c_elev.unwrap_or_else(Self::is_elevated);
                if !elev {
                    return Err("NEED_ADMIN:TUN modu yönetici yetkisi ister.".into());
                }
            }
            #[cfg(target_os = "linux")]
            {
                let _ = c_elev;
                let pw = c_pw.unwrap_or_else(Self::find_passwordless_tun_core);
                let pk = c_pk.unwrap_or_else(Self::has_pkexec);
                if let Some(p) = pw {
                    core_bin = p;
                } else if pk {
                    use_pkexec = true;
                } else {
                    return Err(
                        "NEED_ADMIN:TUN modu yönetici yetkisi ister (pkexec bulunamadı).".into(),
                    );
                }
            }
        }

        let uplink = tokio::task::spawn_blocking(detect_uplink)
            .await
            .ok()
            .flatten();
        let known_mitm = store.network.as_ref().map(|n| n.mitm).unwrap_or(false);
        let candidates: Vec<Profile> = if transport.is_empty() || transport == "auto" {
            let list = fallback_candidates(&store, id, known_mitm);
            if list.is_empty() {
                return Err("Düğüm yok".into());
            }
            list.into_iter().take(3).collect()
        } else {
            vec![pick_profile(&store, id, transport, known_mitm)?.clone()]
        };

        let mut last_err = "Bağlantı kurulamadı".to_string();
        for (idx, cand) in candidates.iter().enumerate() {
            if self.current_seq() != seq {
                return Err("iptal edildi".into());
            }
            if idx > 0 {
                self.emit(AppEvent::Status(self.status_payload(
                    None,
                    Some(format!("Yedek hat deneniyor: {}", cand.name)),
                )));
            }
            match self
                .start_single_profile(
                    cand,
                    seq,
                    is_tun,
                    use_pkexec,
                    &core_bin,
                    &xray_bin,
                    uplink.as_ref(),
                )
                .await
            {
                Ok(p) => return Ok(p),
                Err(e) => {
                    self.stop_async(false).await;
                    if e.contains("iptal edildi") || e.contains("yetkilendirmesi") {
                        return Err(e);
                    }
                    last_err = e;
                }
            }
        }
        Err(last_err)
    }

    pub fn install_linux_passwordless_tun() -> Result<bool, String> {
        #[cfg(not(target_os = "linux"))]
        {
            Err("Yalnızca Linux için desteklenir.".into())
        }
        #[cfg(target_os = "linux")]
        {
            if !Self::has_pkexec() {
                return Err("pkexec bulunamadı.".into());
            }
            let bin = Self::resolve_bin("aether-core");
            if !bin.exists() {
                return Err("Çekirdek bulunamadı.".into());
            }
            let script = build_tun_install_script(LINUX_SYSTEM_CORE);
            let out = Command::new("pkexec")
                .args(["sh", "-c", &script, "_"])
                .arg(&bin)
                .output()
                .map_err(|e| e.to_string())?;
            if !out.status.success() {
                let err = String::from_utf8_lossy(&out.stderr);
                if out.status.code() == Some(41) || err.contains("SETCAP_MISSING") {
                    return Err("Sistemde 'setcap' (libcap) aracı bulunamadı.".into());
                }
                return Err("Yönetici yetkilendirmesi tamamlanamadı.".into());
            }
            Ok(Self::is_elevated())
        }
    }

    pub fn relaunch_admin(&self) -> bool {
        #[cfg(target_os = "windows")]
        {
            let Ok(exe) = std::env::current_exe() else {
                return false;
            };
            self.stop_sync();
            let cmd = format!(
                "Start-Process -FilePath '{}' -Verb RunAs",
                exe.to_string_lossy().replace('\'', "''")
            );
            let mut ps = Command::new("powershell");
            apply_no_window(&mut ps);
            if ps
                .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &cmd])
                .spawn()
                .is_ok()
            {
                std::process::exit(0);
            }
            false
        }
        #[cfg(not(target_os = "windows"))]
        {
            false
        }
    }
}
