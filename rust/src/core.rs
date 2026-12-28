use chrono::Utc;
use rand::Rng;
use sha2::{Digest, Sha256};
use std::collections::{HashSet, VecDeque};
use std::fs;
#[cfg(target_os = "linux")]
use std::io::Read;
use std::net::{IpAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::task::JoinHandle;
use tokio::time::sleep;

#[cfg(target_os = "linux")]
use crate::links::build_tun_install_script;
use crate::links::{
    build_core_config, build_pkexec_wrapper, build_xray_config, is_coupon_code, is_reality,
    migrate_subscription_url, needs_xray, normalize_subscription, pick_profile,
    smart_auto_candidates, xray_pins, CoreConfigOpts, PKEXEC_AUTH_MARKER,
};
use crate::models::{
    AccountMePayload, AuthConfig, DiagnosticReport, ExitGeoInfo, NodePingResult, Profile,
    SessionItem, StatusPayload, Store, Subscription, TrafficPayload, UplinkProxy, VlistPayload,
    VpnSettings, DEFAULT_SERVER, LEGACY_SERVERS,
};
use crate::netprobe::{
    account_api_request, fetch_auth_config, head_account_meta, head_subscription_meta,
    normalize_server_host, parse_account_me_payload, parse_sessions_json,
    ping_all_profiles as probe_ping_all, ping_profile as probe_ping_single, post_auth_endpoint,
    post_redeem_coupon, probe_exit_geo, probe_exit_ip, probe_network, pull_account_nodes,
    pull_remote_subscription, resolve_host_ipv4, run_diagnostics_probe, warm_tls_cache,
    DeviceHeaders,
};
use crate::store::{
    data_path, device_display_name, effective_local_port, load_store, mask_subscription,
    update_store, update_store_bg, write_atomic,
};
use crate::sysproxy::{
    apply_system_proxy_async, clear_system_proxy, clear_system_proxy_async, detect_desktop_env,
    detect_uplink, repair_network_state, system_proxy_support_info,
};

#[cfg(target_os = "linux")]
const LINUX_SYSTEM_CORE: &str = "/usr/local/lib/aether/aether-core";
#[cfg(target_os = "linux")]
const LINUX_RESOLVED_POLKIT_MARKER: &str = "/usr/local/lib/aether/resolved-polkit.ok";
const MAX_LOGS: usize = 250;

pub fn app_version() -> &'static str {
    option_env!("AETHER_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
}

#[derive(Debug, Clone)]
pub enum AppEvent {
    Status(StatusPayload),
    Traffic(TrafficPayload),
    Vlist(VlistPayload),
    VlistError(String),
    AccountExpired,
    ShowWindow,
    ConnectFromTray,
    DisconnectFromTray,
    ToggleTunFromTray,
    SelectNodeFromTray(String),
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

#[cfg(target_os = "linux")]
fn apply_pdeathsig(cmd: &mut Command) {
    use std::os::unix::process::CommandExt;
    unsafe {
        cmd.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
            Ok(())
        });
    }
}

#[cfg(not(target_os = "linux"))]
fn apply_pdeathsig(_cmd: &mut Command) {}

#[cfg(target_os = "windows")]
mod win_job {
    use std::os::windows::io::AsRawHandle;
    use std::process::Child;
    use std::sync::OnceLock;

    #[repr(C)]
    #[derive(Default)]
    struct JobObjectBasicLimitInformation {
        per_process_user_time_limit: i64,
        per_job_user_time_limit: i64,
        limit_flags: u32,
        minimum_working_set_size: usize,
        maximum_working_set_size: usize,
        active_process_limit: u32,
        affinity: usize,
        priority_class: u32,
        scheduling_class: u32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct IoCounters {
        read_operation_count: u64,
        write_operation_count: u64,
        other_operation_count: u64,
        read_transfer_count: u64,
        write_transfer_count: u64,
        other_transfer_count: u64,
    }

    #[repr(C)]
    #[derive(Default)]
    struct JobObjectExtendedLimitInformation {
        basic_limit_information: JobObjectBasicLimitInformation,
        io_info: IoCounters,
        process_memory_limit: usize,
        job_memory_limit: usize,
        peak_process_memory_used: usize,
        peak_job_memory_used: usize,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateJobObjectW(attrs: *const std::ffi::c_void, name: *const u16) -> isize;
        fn SetInformationJobObject(
            job: isize,
            info_class: u32,
            info: *const std::ffi::c_void,
            info_len: u32,
        ) -> i32;
        fn AssignProcessToJobObject(job: isize, process: isize) -> i32;
    }

    static JOB_HANDLE: OnceLock<isize> = OnceLock::new();

    fn get_job() -> isize {
        *JOB_HANDLE.get_or_init(|| unsafe {
            let h = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if h == 0 {
                return 0;
            }
            const JOB_OBJECT_EXTENDED_LIMIT_INFORMATION_CLASS: u32 = 9;
            const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x2000;
            let mut info = JobObjectExtendedLimitInformation::default();
            info.basic_limit_information.limit_flags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let _ = SetInformationJobObject(
                h,
                JOB_OBJECT_EXTENDED_LIMIT_INFORMATION_CLASS,
                (&info as *const JobObjectExtendedLimitInformation).cast(),
                std::mem::size_of::<JobObjectExtendedLimitInformation>() as u32,
            );
            h
        })
    }

    pub fn attach(child: &Child) {
        let job = get_job();
        if job != 0 {
            let proc_handle = child.as_raw_handle() as isize;
            unsafe {
                let _ = AssignProcessToJobObject(job, proc_handle);
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod win_job {
    use std::process::Child;
    pub fn attach(_child: &Child) {}
}

fn graceful_stop_child(child: &mut Child, via_pkexec: bool) {
    if let Ok(Some(_)) = child.try_wait() {
        return;
    }

    if via_pkexec {
        // Closing stdin signals the root wrapper to send SIGTERM -> wait 2s -> SIGKILL -> restore rp_filter.
        drop(child.stdin.take());
        let deadline = Instant::now() + Duration::from_millis(2600);
        while Instant::now() < deadline {
            if let Ok(Some(_)) = child.try_wait() {
                return;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        // Best-effort reap if still alive (avoid blocking UI forever on setuid child).
        let _ = child.kill();
        if let Ok(None) = child.try_wait() {
            // Reap asynchronously if setuid pkexec still finishing
            let _ = child.try_wait();
        }
        return;
    }

    #[cfg(unix)]
    {
        let pid = child.id() as libc::pid_t;
        if pid > 0 {
            unsafe {
                libc::kill(pid, libc::SIGTERM);
            }
        }
        let deadline = Instant::now() + Duration::from_millis(1800);
        while Instant::now() < deadline {
            if let Ok(Some(_)) = child.try_wait() {
                return;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        let _ = child.kill();
        let _ = child.wait();
    }

    #[cfg(target_os = "windows")]
    {
        let pid_str = child.id().to_string();
        let mut soft = Command::new("taskkill");
        apply_no_window(&mut soft);
        let _ = soft
            .args(["/pid", &pid_str, "/t"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let deadline = Instant::now() + Duration::from_millis(1500);
        while Instant::now() < deadline {
            if let Ok(Some(_)) = child.try_wait() {
                return;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        let mut hard = Command::new("taskkill");
        apply_no_window(&mut hard);
        let _ = hard
            .args(["/f", "/t", "/pid", &pid_str])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let _ = child.kill();
        let _ = child.wait();
    }

    #[cfg(not(any(unix, target_os = "windows")))]
    {
        let _ = child.kill();
        let _ = child.wait();
    }
}

fn write_pid_file(name: &str, pid: u32) {
    let _ = write_atomic(&data_path(name), &pid.to_string());
}

fn clear_pid_file(name: &str) {
    let _ = fs::remove_file(data_path(name));
}

fn cleanup_stale_pid(pid_file: &str, expected_substr: &str) {
    let path = data_path(pid_file);
    let Ok(raw) = fs::read_to_string(&path) else {
        return;
    };
    let _ = fs::remove_file(&path);
    let Ok(pid) = raw.trim().parse::<u32>() else {
        return;
    };
    if pid <= 1 {
        return;
    }

    #[cfg(target_os = "linux")]
    {
        let cmdline = fs::read(format!("/proc/{pid}/cmdline"))
            .map(|b| String::from_utf8_lossy(&b).to_string())
            .unwrap_or_default();
        if cmdline.contains(expected_substr) {
            unsafe {
                libc::kill(pid as libc::pid_t, libc::SIGTERM);
            }
            let deadline = Instant::now() + Duration::from_millis(800);
            while Instant::now() < deadline {
                if !Path::new(&format!("/proc/{pid}")).exists() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(30));
            }
            unsafe {
                libc::kill(pid as libc::pid_t, libc::SIGKILL);
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        let mut check = Command::new("tasklist");
        apply_no_window(&mut check);
        if let Ok(out) = check
            .args(["/FI", &format!("PID eq {pid}"), "/NH"])
            .output()
        {
            let text = String::from_utf8_lossy(&out.stdout).to_ascii_lowercase();
            if text.contains(&expected_substr.to_ascii_lowercase()) {
                let mut kill_cmd = Command::new("taskkill");
                apply_no_window(&mut kill_cmd);
                let _ = kill_cmd
                    .args(["/f", "/t", "/pid", &pid.to_string()])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
        }
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = (pid, expected_substr);
    }
}

fn ips_match_for_tun(proxy_ip: &str, direct_ip: &str) -> bool {
    if proxy_ip == direct_ip {
        return true;
    }
    // Allow same /24 subnet (some multi-homed VPN/CDN exits rotate within the same /24)
    match (proxy_ip.parse::<IpAddr>(), direct_ip.parse::<IpAddr>()) {
        (Ok(IpAddr::V4(a)), Ok(IpAddr::V4(b))) => a.octets()[..3] == b.octets()[..3],
        _ => false,
    }
}

pub struct CoreState {
    pub child: Option<Child>,
    pub child_via_pkexec: bool,
    pub xray_child: Option<Child>,
    pub active_id: Option<String>,
    pub exit_ip: String,
    pub exit_geo: Option<ExitGeoInfo>,
    pub latency_ms: u64,
    pub connected_at: u64,
    pub tun_active: bool,
    pub kill_switch_active: bool,
    pub connect_seq: u64,
    pub last_profile_id: Option<String>,
    pub last_proto: String,
    pub reconnect_attempts: u8,
    pub traffic_task: Option<JoinHandle<()>>,
    pub watchdog_task: Option<JoinHandle<()>>,
    pub reconnect_task: Option<JoinHandle<()>>,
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
            exit_geo: None,
            latency_ms: 0,
            connected_at: 0,
            tun_active: false,
            kill_switch_active: false,
            connect_seq: 0,
            last_profile_id: None,
            last_proto: "auto".into(),
            reconnect_attempts: 0,
            traffic_task: None,
            watchdog_task: None,
            reconnect_task: None,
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
    op_lock: Arc<tokio::sync::Mutex<()>>,
}

impl CoreManager {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(CoreState::default())),
            op_lock: Arc::new(tokio::sync::Mutex::new(())),
        }
    }

    pub fn cleanup_stale_orphans(&self) {
        cleanup_stale_pid("core.pid", "aether-core");
        cleanup_stale_pid("xray.pid", "aether-xray");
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

    pub fn current_seq(&self) -> u64 {
        self.inner.lock().map(|s| s.connect_seq).unwrap_or(0)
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

    fn last_tag_log(&self, tag: &str) -> Option<String> {
        let needle = format!("[{tag}] ");
        self.inner.lock().ok().and_then(|st| {
            st.logs
                .iter()
                .rev()
                .find_map(|line| {
                    let pos = line.find(&needle)?;
                    let msg = line[pos + needle.len()..].trim();
                    if msg.is_empty() || msg.starts_with("baslatiliyor:") {
                        None
                    } else {
                        Some(msg.chars().take(160).collect())
                    }
                })
        })
    }

    pub fn dump_logs(&self) -> String {
        self.inner
            .lock()
            .map(|st| st.logs.iter().cloned().collect::<Vec<_>>().join("\n"))
            .unwrap_or_default()
    }

    #[allow(dead_code)]
    pub fn logs_snapshot(&self) -> Vec<String> {
        self.inner
            .lock()
            .map(|st| st.logs.iter().cloned().collect())
            .unwrap_or_default()
    }

    #[allow(dead_code)]
    pub fn clear_logs(&self) {
        if let Ok(mut st) = self.inner.lock() {
            st.logs.clear();
        }
    }

    #[allow(dead_code)]
    pub async fn ping_all_profiles(&self, profiles: &[Profile]) -> Vec<NodePingResult> {
        let uplink = tokio::task::spawn_blocking(detect_uplink)
            .await
            .ok()
            .flatten();
        probe_ping_all(profiles, uplink).await
    }

    #[allow(dead_code)]
    pub async fn ping_single_profile(&self, profile: &Profile) -> NodePingResult {
        let uplink = tokio::task::spawn_blocking(detect_uplink)
            .await
            .ok()
            .flatten();
        probe_ping_single(profile, uplink.as_ref()).await
    }

    #[allow(dead_code)]
    pub async fn run_diagnostics(&self) -> DiagnosticReport {
        let (running, tun_active, exit_ip) = self
            .inner
            .lock()
            .map(|st| (st.child.is_some(), st.tun_active, st.exit_ip.clone()))
            .unwrap_or((false, false, String::new()));
        let st_settings = load_store().settings;
        run_diagnostics_probe(
            running,
            tun_active,
            &st_settings.dns_preset,
            effective_local_port(),
            &exit_ip,
            st_settings.ipv6_enabled,
        )
        .await
    }

    #[allow(dead_code)]
    pub async fn repair_network(&self) -> String {
        if self.is_running() {
            self.stop_async(true).await;
        }
        self.cleanup_stale_orphans();
        let report = repair_network_state().await;
        self.push_log("repair", &report);
        self.emit(AppEvent::Status(self.status_payload(None, None)));
        report
    }

    fn spawn_stderr_drain(&self, tag: &'static str, stderr: std::process::ChildStderr) {
        let mgr = self.clone();
        let _ = std::thread::Builder::new()
            .name(format!("aether-log-{tag}"))
            .spawn(move || {
                use std::io::BufRead;
                let mut reader = std::io::BufReader::new(stderr);
                let mut line = String::new();
                while let Ok(n) = reader.read_line(&mut line) {
                    if n == 0 {
                        break;
                    }
                    mgr.push_log(tag, &line);
                    line.clear();
                }
            });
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
                for rel in [
                    dir.join("resources").join("bin").join(os_dir).join(&name),
                    dir.join("resources").join("bin").join(&name),
                    dir.join("..")
                        .join("lib")
                        .join("aether-rs")
                        .join("resources")
                        .join("bin")
                        .join(os_dir)
                        .join(&name),
                    dir.join("..")
                        .join("share")
                        .join("aether-rs")
                        .join("resources")
                        .join("bin")
                        .join(os_dir)
                        .join(&name),
                    dir.join("..")
                        .join("resources")
                        .join("bin")
                        .join(os_dir)
                        .join(&name),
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
    fn find_getcap_bin() -> Option<PathBuf> {
        if let Ok(p) = which::which("getcap") {
            return Some(p);
        }
        for cand in ["/usr/sbin/getcap", "/sbin/getcap", "/usr/bin/getcap"] {
            let p = PathBuf::from(cand);
            if p.exists() {
                return Some(p);
            }
        }
        None
    }

    #[cfg(target_os = "linux")]
    fn sha256_file(path: &Path) -> Option<String> {
        let f = fs::File::open(path).ok()?;
        let mut reader = std::io::BufReader::new(f);
        let mut hasher = Sha256::new();
        let mut buf = [0u8; 65536];
        loop {
            let n = reader.read(&mut buf).ok()?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        Some(hex::encode(hasher.finalize()))
    }

    /// On Linux AppImage (FUSE mount under `/tmp/.mount_...`), root (UID 0) cannot read
    /// user-owned FUSE files due to kernel FUSE security rules (`EACCES`). Stage the binary
    /// into a normal filesystem path under our data dir before handing it to `pkexec`.
    #[cfg(target_os = "linux")]
    fn stage_for_pkexec(bin: &Path) -> Result<PathBuf, String> {
        let s = bin.to_string_lossy();
        let needs_stage = s.starts_with("/tmp/.mount_") || std::env::var_os("APPIMAGE").is_some();
        if !needs_stage {
            return Ok(bin.to_path_buf());
        }
        let staged = data_path("bin/aether-core");
        let need_copy = if staged.exists() {
            Self::sha256_file(&staged) != Self::sha256_file(bin)
        } else {
            true
        };
        if need_copy {
            if let Some(parent) = staged.parent() {
                fs::create_dir_all(parent).map_err(|e| format!("bin dizini olusturulamadi: {e}"))?;
            }
            let tmp = staged.with_extension("tmp");
            fs::copy(bin, &tmp).map_err(|e| format!("aether-core kopyalanamadi: {e}"))?;
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755))
                    .map_err(|e| format!("izin ayarlanamadi: {e}"))?;
            }
            fs::rename(&tmp, &staged).map_err(|e| format!("aether-core tasinamadi: {e}"))?;
        }
        Ok(staged)
    }

    #[cfg(target_os = "linux")]
    fn singbox_major_minor(path: &Path) -> Option<String> {
        let out = Command::new(path).arg("version").output().ok()?;
        if !out.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&out.stdout);
        let first = text.lines().next()?.trim();
        let ver = first.strip_prefix("sing-box version ")?.trim();
        let mut parts = ver.split('.');
        let major = parts.next()?;
        let minor = parts.next()?;
        Some(format!("{major}.{minor}"))
    }

    #[cfg(target_os = "linux")]
    fn is_safe_system_core(path: &Path) -> bool {
        use std::os::unix::fs::MetadataExt;
        let Ok(meta) = fs::metadata(path) else {
            return false;
        };
        // Must be a regular file owned by root and not writable by group/others.
        meta.is_file() && meta.uid() == 0 && (meta.mode() & 0o022) == 0
    }

    #[cfg(target_os = "linux")]
    fn needs_resolved_polkit_rule() -> bool {
        let resolved_active = Path::new("/run/systemd/resolve/io.systemd.Resolve").exists()
            || Path::new("/run/systemd/resolve/stub-resolv.conf").exists();
        if !resolved_active || !Path::new("/etc/polkit-1/rules.d").exists() {
            return false;
        }
        !Path::new(LINUX_RESOLVED_POLKIT_MARKER).exists()
    }

    pub fn find_passwordless_tun_core() -> Option<PathBuf> {
        #[cfg(not(target_os = "linux"))]
        {
            None
        }
        #[cfg(target_os = "linux")]
        {
            // If systemd-resolved is active on this system, ensure our one-time polkit rule
            // for per-link DNS is installed — otherwise sing-box triggers 3+1 polkit password
            // prompts every time TUN connects and disconnects!
            if Self::needs_resolved_polkit_rule() {
                return None;
            }
            let getcap = Self::find_getcap_bin()?;
            let bundled = Self::resolve_bin("aether-core");
            let bundled_hash = Self::sha256_file(&bundled);
            let bundled_mm = Self::singbox_major_minor(&bundled);
            let sys_path = PathBuf::from(LINUX_SYSTEM_CORE);
            for cand in [sys_path.clone(), bundled] {
                if !cand.exists() {
                    continue;
                }
                let hash_ok = bundled_hash
                    .as_deref()
                    .map(|want| Self::sha256_file(&cand).as_deref() == Some(want))
                    .unwrap_or(false);
                // If an existing root-owned `/usr/local/lib/aether/aether-core` already has the
                // same sing-box major.minor series (e.g. 1.14.x), keep using it passwordlessly
                // instead of nagging the user for a password on every AppImage rebuild/patch!
                let compatible_sys = !hash_ok
                    && cand == sys_path
                    && Self::is_safe_system_core(&cand)
                    && bundled_mm.is_some()
                    && Self::singbox_major_minor(&cand) == bundled_mm;
                if !hash_ok && !compatible_sys {
                    continue;
                }
                if let Ok(out) = Command::new(&getcap).arg(&cand).output() {
                    let s = String::from_utf8_lossy(&out.stdout);
                    if s.contains("cap_net_admin") && (s.contains("=ep") || s.contains("+ep")) {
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

    /// Non-blocking snapshot for the very first UI frame before `warm_caches` finishes.
    pub fn status_payload_fast(
        &self,
        last_error: Option<String>,
        connecting_note: Option<String>,
    ) -> StatusPayload {
        self.build_status_payload(last_error, connecting_note, false)
    }

    pub fn status_payload(
        &self,
        last_error: Option<String>,
        connecting_note: Option<String>,
    ) -> StatusPayload {
        self.build_status_payload(last_error, connecting_note, true)
    }

    fn build_status_payload(
        &self,
        last_error: Option<String>,
        connecting_note: Option<String>,
        probe_if_missing: bool,
    ) -> StatusPayload {
        let store = load_store();
        let (
            running,
            active_id,
            exit_ip,
            exit_geo,
            latency_ms,
            connected_at,
            tun_armed,
            kill_switch_active,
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
                    st.exit_geo.clone(),
                    st.latency_ms,
                    st.connected_at,
                    st.tun_active,
                    st.kill_switch_active,
                    st.cached_elevated,
                    st.cached_has_pkexec,
                    st.cached_core_ok,
                    st.cached_xray_ok,
                )
            })
            .unwrap_or((
                false,
                None,
                String::new(),
                None,
                0,
                0,
                false,
                false,
                None,
                None,
                None,
                None,
            ));

        let (elevated, has_pkexec, core_ok, xray_ok) = if probe_if_missing {
            let elev = c_elev.unwrap_or_else(Self::is_elevated);
            let pk = c_pkexec.unwrap_or_else(Self::has_pkexec);
            let core = c_core.unwrap_or_else(|| Self::resolve_bin("aether-core").exists());
            let xray = c_xray.unwrap_or_else(|| Self::resolve_bin("aether-xray").exists());
            if c_elev.is_none() || c_pkexec.is_none() || c_core.is_none() || c_xray.is_none() {
                if let Ok(mut st) = self.inner.lock() {
                    st.cached_elevated = Some(elev);
                    st.cached_has_pkexec = Some(pk);
                    st.cached_core_ok = Some(core);
                    st.cached_xray_ok = Some(xray);
                }
            }
            (elev, pk, core, xray)
        } else {
            (
                c_elev.unwrap_or(false),
                c_pkexec.unwrap_or(false),
                c_core.unwrap_or(true),
                c_xray.unwrap_or(true),
            )
        };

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
            exit_geo,
            latency_ms,
            connected_at,
            tun_mode: store.tun_mode,
            tun_armed,
            tun_passwordless: elevated,
            can_install_tun_service: cfg!(target_os = "linux") && !elevated && has_pkexec,
            kill_switch_active,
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

    fn build_device_headers(store: &Store) -> DeviceHeaders {
        DeviceHeaders {
            device_id: store.device_id.clone(),
            device_name: device_display_name(),
            client: format!("AetherClient/{}", app_version()),
        }
    }

    async fn resolve_net_context(&self) -> (Option<UplinkProxy>, bool) {
        let (running, tun_active) = self
            .inner
            .lock()
            .map(|s| (s.child.is_some(), s.tun_active))
            .unwrap_or((false, false));
        let via_local_proxy = running && !tun_active;
        let uplink = if via_local_proxy {
            Some(UplinkProxy {
                server: "127.0.0.1".into(),
                server_port: effective_local_port(),
            })
        } else {
            tokio::task::spawn_blocking(detect_uplink)
                .await
                .ok()
                .flatten()
        };
        (uplink, running)
    }

    pub async fn fetch_auth_config(&self, server: &str) -> Result<AuthConfig, String> {
        let st = load_store();
        let (uplink, running) = self.resolve_net_context().await;
        fetch_auth_config(server, &st.mirrors, uplink.as_ref(), running, app_version()).await
    }

    async fn complete_auth_response(
        &self,
        server: &str,
        resp: serde_json::Value,
    ) -> Result<(AccountMePayload, VlistPayload), String> {
        let payload = parse_account_me_payload(server, "", &resp);
        if payload.session.access_token.is_empty() {
            return Err("Sunucudan geçerli oturum jetonu alınamadı.".into());
        }
        let session_clone = payload.session.clone();
        let sub_info_clone = payload.sub_info.clone();
        update_store(|fresh| {
            fresh.auth = Some(session_clone);
            if !sub_info_clone.mirrors.is_empty() {
                fresh.mirrors = sub_info_clone.mirrors.clone();
            }
            fresh.sub_info = Some(sub_info_clone);
        })?;
        let vlist = match self.pull_subscription().await {
            Ok(v) => v,
            Err(_) => {
                let cur = load_store();
                VlistPayload {
                    profiles: cur.profiles,
                    remote_at: cur.remote_at,
                    network: cur.network,
                    sub_info: cur.sub_info,
                }
            }
        };
        Ok((payload, vlist))
    }

    pub async fn account_login(
        &self,
        server: &str,
        username: &str,
        password: &str,
    ) -> Result<(AccountMePayload, VlistPayload), String> {
        let st = load_store();
        let dev = Self::build_device_headers(&st);
        let (uplink, running) = self.resolve_net_context().await;
        let body = serde_json::json!({
            "username": username.trim(),
            "password": password,
            "deviceId": dev.device_id,
            "deviceName": dev.device_name,
            "client": dev.client,
        })
        .to_string();
        let resp = post_auth_endpoint(
            server,
            "/api/auth/login",
            &body,
            &st.mirrors,
            &dev,
            uplink.as_ref(),
            running,
            app_version(),
        )
        .await?;
        self.complete_auth_response(server, resp).await
    }

    pub async fn account_register(
        &self,
        server: &str,
        username: &str,
        password: &str,
        email: &str,
        coupon_code: &str,
    ) -> Result<(AccountMePayload, VlistPayload), String> {
        let st = load_store();
        let dev = Self::build_device_headers(&st);
        let (uplink, running) = self.resolve_net_context().await;
        let body = serde_json::json!({
            "username": username.trim(),
            "password": password,
            "email": email.trim(),
            "couponCode": coupon_code.trim(),
            "deviceId": dev.device_id,
            "deviceName": dev.device_name,
            "client": dev.client,
        })
        .to_string();
        let resp = post_auth_endpoint(
            server,
            "/api/auth/register",
            &body,
            &st.mirrors,
            &dev,
            uplink.as_ref(),
            running,
            app_version(),
        )
        .await?;
        self.complete_auth_response(server, resp).await
    }

    pub async fn account_recover(
        &self,
        server: &str,
        username: &str,
        recovery_code: &str,
        new_password: &str,
    ) -> Result<(AccountMePayload, VlistPayload), String> {
        let st = load_store();
        let dev = Self::build_device_headers(&st);
        let (uplink, running) = self.resolve_net_context().await;
        let body = serde_json::json!({
            "username": username.trim(),
            "recoveryCode": recovery_code.trim(),
            "newPassword": new_password,
            "deviceId": dev.device_id,
            "deviceName": dev.device_name,
            "client": dev.client,
        })
        .to_string();
        let resp = post_auth_endpoint(
            server,
            "/api/auth/recover",
            &body,
            &st.mirrors,
            &dev,
            uplink.as_ref(),
            running,
            app_version(),
        )
        .await?;
        self.complete_auth_response(server, resp).await
    }

    pub async fn account_refresh_me(&self) -> Result<AccountMePayload, String> {
        let st = load_store();
        let auth = st
            .auth
            .clone()
            .ok_or_else(|| "Aktif hesap oturumu yok.".to_string())?;
        let dev = Self::build_device_headers(&st);
        let (uplink, running) = self.resolve_net_context().await;
        match account_api_request(
            "GET",
            &auth.server,
            "/api/account/me",
            &auth.access_token,
            None,
            &st.mirrors,
            &dev,
            uplink.as_ref(),
            running,
            app_version(),
        )
        .await
        {
            Ok(resp) => {
                let payload = parse_account_me_payload(&auth.server, &auth.access_token, &resp);
                let sess_clone = payload.session.clone();
                let info_clone = payload.sub_info.clone();
                let _ = update_store(|fresh| {
                    if fresh.auth.is_some() {
                        fresh.auth = Some(sess_clone);
                    }
                    if !info_clone.mirrors.is_empty() {
                        fresh.mirrors = info_clone.mirrors.clone();
                    }
                    fresh.sub_info = Some(info_clone);
                });
                Ok(payload)
            }
            Err((401, msg)) => {
                let _ = update_store(|fresh| {
                    fresh.auth = None;
                });
                self.emit(AppEvent::AccountExpired);
                Err(msg)
            }
            Err((_, msg)) => Err(msg),
        }
    }

    pub async fn account_set_warp(&self, enabled: bool) -> Result<AccountMePayload, String> {
        let st = load_store();
        let auth = st
            .auth
            .clone()
            .ok_or_else(|| "Aktif hesap oturumu yok.".to_string())?;
        let dev = Self::build_device_headers(&st);
        let (uplink, running) = self.resolve_net_context().await;
        let body = serde_json::json!({ "enabled": enabled }).to_string();
        match account_api_request(
            "POST",
            &auth.server,
            "/api/account/warp",
            &auth.access_token,
            Some(&body),
            &st.mirrors,
            &dev,
            uplink.as_ref(),
            running,
            app_version(),
        )
        .await
        {
            Ok(resp) => {
                let payload = parse_account_me_payload(&auth.server, &auth.access_token, &resp);
                let sess_clone = payload.session.clone();
                let info_clone = payload.sub_info.clone();
                let _ = update_store(|fresh| {
                    if fresh.auth.is_some() {
                        fresh.auth = Some(sess_clone);
                    }
                    if !info_clone.mirrors.is_empty() {
                        fresh.mirrors = info_clone.mirrors.clone();
                    }
                    fresh.sub_info = Some(info_clone);
                });
                Ok(payload)
            }
            Err((401, msg)) => {
                let _ = update_store(|fresh| {
                    fresh.auth = None;
                });
                self.emit(AppEvent::AccountExpired);
                Err(msg)
            }
            Err((_, msg)) => Err(msg),
        }
    }

    pub async fn account_logout(&self) -> Result<Vec<Profile>, String> {
        let st = load_store();
        if let Some(auth) = st.auth.clone() {
            let dev = Self::build_device_headers(&st);
            let (uplink, running) = self.resolve_net_context().await;
            let _ = account_api_request(
                "POST",
                &auth.server,
                "/api/account/logout",
                &auth.access_token,
                Some("{}"),
                &st.mirrors,
                &dev,
                uplink.as_ref(),
                running,
                app_version(),
            )
            .await;
        }
        if let Some(aid) = self.active_id() {
            if st
                .profiles
                .iter()
                .any(|p| p.id == aid && p.source == "remote")
            {
                self.stop_async(true).await;
            }
        }
        let saved = update_store(|fresh| {
            fresh.auth = None;
            if fresh.subscription.is_none() {
                fresh.sub_info = None;
                fresh.remote_at = None;
                fresh
                    .profiles
                    .retain(|p| p.source == "local" || !p.sub_name.is_empty());
            }
        })?;
        Ok(saved.profiles)
    }

    pub async fn account_logout_others(&self) -> Result<Vec<SessionItem>, String> {
        let st = load_store();
        let auth = st
            .auth
            .clone()
            .ok_or_else(|| "Aktif hesap oturumu yok.".to_string())?;
        let dev = Self::build_device_headers(&st);
        let (uplink, running) = self.resolve_net_context().await;
        let body = serde_json::json!({ "keepCurrent": true }).to_string();
        match account_api_request(
            "POST",
            &auth.server,
            "/api/account/logout-all",
            &auth.access_token,
            Some(&body),
            &st.mirrors,
            &dev,
            uplink.as_ref(),
            running,
            app_version(),
        )
        .await
        {
            Ok(resp) => Ok(parse_sessions_json(&resp)),
            Err((401, msg)) => {
                let _ = update_store(|fresh| fresh.auth = None);
                self.emit(AppEvent::AccountExpired);
                Err(msg)
            }
            Err((_, msg)) => Err(msg),
        }
    }

    pub async fn account_revoke_session(&self, session_id: &str) -> Result<Vec<SessionItem>, String> {
        let st = load_store();
        let auth = st
            .auth
            .clone()
            .ok_or_else(|| "Aktif hesap oturumu yok.".to_string())?;
        let dev = Self::build_device_headers(&st);
        let (uplink, running) = self.resolve_net_context().await;
        let clean_id: String = session_id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        if clean_id.is_empty() {
            return Err("Geçersiz oturum kimliği.".into());
        }
        let path = format!("/api/account/sessions/{clean_id}");
        match account_api_request(
            "DELETE",
            &auth.server,
            &path,
            &auth.access_token,
            None,
            &st.mirrors,
            &dev,
            uplink.as_ref(),
            running,
            app_version(),
        )
        .await
        {
            Ok(resp) => Ok(parse_sessions_json(&resp)),
            Err((401, msg)) => {
                let _ = update_store(|fresh| fresh.auth = None);
                self.emit(AppEvent::AccountExpired);
                Err(msg)
            }
            Err((_, msg)) => Err(msg),
        }
    }

    pub async fn account_change_password(
        &self,
        current_password: &str,
        new_password: &str,
        revoke_others: bool,
    ) -> Result<Vec<SessionItem>, String> {
        let st = load_store();
        let auth = st
            .auth
            .clone()
            .ok_or_else(|| "Aktif hesap oturumu yok.".to_string())?;
        let dev = Self::build_device_headers(&st);
        let (uplink, running) = self.resolve_net_context().await;
        let body = serde_json::json!({
            "currentPassword": current_password,
            "newPassword": new_password,
            "revokeOthers": revoke_others,
        })
        .to_string();
        match account_api_request(
            "POST",
            &auth.server,
            "/api/account/password",
            &auth.access_token,
            Some(&body),
            &st.mirrors,
            &dev,
            uplink.as_ref(),
            running,
            app_version(),
        )
        .await
        {
            Ok(resp) => Ok(parse_sessions_json(&resp)),
            Err((401, msg)) => {
                if msg.contains("Mevcut şifreniz") {
                    Err(msg)
                } else {
                    let _ = update_store(|fresh| fresh.auth = None);
                    self.emit(AppEvent::AccountExpired);
                    Err(msg)
                }
            }
            Err((_, msg)) => Err(msg),
        }
    }

    pub async fn account_rotate_mobile_token(&self) -> Result<String, String> {
        let st = load_store();
        let auth = st
            .auth
            .clone()
            .ok_or_else(|| "Aktif hesap oturumu yok.".to_string())?;
        let dev = Self::build_device_headers(&st);
        let (uplink, running) = self.resolve_net_context().await;
        match account_api_request(
            "POST",
            &auth.server,
            "/api/account/rotate-mobile-token",
            &auth.access_token,
            Some("{}"),
            &st.mirrors,
            &dev,
            uplink.as_ref(),
            running,
            app_version(),
        )
        .await
        {
            Ok(resp) => {
                let next_url = resp
                    .get("subUrl")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if !next_url.is_empty() {
                    let u_clone = next_url.clone();
                    let _ = update_store(|fresh| {
                        if let Some(ref mut a) = fresh.auth {
                            a.mobile_sub_url = u_clone;
                        }
                    });
                }
                Ok(next_url)
            }
            Err((401, msg)) => {
                let _ = update_store(|fresh| fresh.auth = None);
                self.emit(AppEvent::AccountExpired);
                Err(msg)
            }
            Err((_, msg)) => Err(msg),
        }
    }

    pub async fn pull_subscription(&self) -> Result<VlistPayload, String> {
        let st = load_store();
        let dev_headers = Self::build_device_headers(&st);
        let extra_mirrors = st.mirrors.clone();
        let account_auth = st.auth.clone();
        let primary_sub = st.subscription.filter(|s| !s.url.trim().is_empty());
        let extra_subs: Vec<_> = st
            .extra_subscriptions
            .into_iter()
            .filter(|s| !s.url.trim().is_empty())
            .collect();
        if account_auth.is_none() && primary_sub.is_none() && extra_subs.is_empty() {
            return Err("Hesap girişi veya abonelik kodu gerekli".to_string());
        }
        let (uplink, running) = self.resolve_net_context().await;
        // Skip overwriting local network MITM state whenever ANY VPN mode (Proxy OR TUN) is active!
        let skip_network_record = running;

        let mut merged_remote: Vec<Profile> = Vec::new();
        let mut seen_ids: HashSet<String> = HashSet::new();
        let mut primary_url_seen: Option<String> = None;
        let mut sub_info = None;
        let mut net_info = None;
        let mut succeeded_any = false;
        let mut last_extra_err: Option<String> = None;

        if let Some(auth) = account_auth {
            let acct_label = normalize_server_host(&auth.server);
            match pull_account_nodes(
                &auth,
                &extra_mirrors,
                &dev_headers,
                uplink.as_ref(),
                running,
                skip_network_record,
                app_version(),
            )
            .await
            {
                Ok((remote, p_info, p_net)) => {
                    for mut p in remote {
                        p.sub_name = acct_label.clone();
                        if seen_ids.insert(p.id.clone()) {
                            merged_remote.push(p);
                        }
                    }
                    sub_info = p_info;
                    net_info = p_net;
                    succeeded_any = true;
                }
                Err(err) => {
                    if err.unauthorized {
                        let _ = update_store(|fresh| {
                            fresh.auth = None;
                        });
                        self.emit(AppEvent::AccountExpired);
                        return Err(err.message);
                    }
                    if err.sub_info.is_some() || err.network.is_some() {
                        if let Ok(saved) = update_store(|fresh| {
                            if let Some(ref info) = err.sub_info {
                                if !info.mirrors.is_empty() {
                                    fresh.mirrors = info.mirrors.clone();
                                }
                                fresh.sub_info = Some(info.clone());
                            }
                            if let Some(ref net) = err.network {
                                fresh.network = Some(net.clone());
                            }
                        }) {
                            self.emit(AppEvent::Vlist(VlistPayload {
                                profiles: saved.profiles,
                                remote_at: saved.remote_at,
                                network: saved.network,
                                sub_info: saved.sub_info,
                            }));
                        }
                    }
                    return Err(err.message);
                }
            }
        } else if let Some(sub) = primary_sub {
            primary_url_seen = Some(sub.url.clone());
            let sub_label = if !sub.name.trim().is_empty() {
                sub.name.trim().to_string()
            } else {
                url::Url::parse(&sub.url)
                    .ok()
                    .and_then(|u| u.host_str().map(|h| h.to_string()))
                    .unwrap_or_else(|| mask_subscription(&sub.url))
            };
            match pull_remote_subscription(
                &sub.url,
                &extra_mirrors,
                &dev_headers,
                uplink.as_ref(),
                running,
                skip_network_record,
                app_version(),
            )
            .await
            {
                Ok((remote, p_info, p_net)) => {
                    for mut p in remote {
                        p.sub_name = sub_label.clone();
                        if seen_ids.insert(p.id.clone()) {
                            merged_remote.push(p);
                        }
                    }
                    sub_info = p_info;
                    net_info = p_net;
                    succeeded_any = true;
                }
                Err(err) => {
                    // Even on HTTP 403 (quota / expired / suspended / device_limit), persist SubInfo
                    // so the UI renders the exact status and alert banner rather than a generic error.
                    if err.sub_info.is_some() || err.network.is_some() {
                        if let Ok(saved) = update_store(|fresh| {
                            if let Some(ref info) = err.sub_info {
                                if !info.mirrors.is_empty() {
                                    fresh.mirrors = info.mirrors.clone();
                                }
                                fresh.sub_info = Some(info.clone());
                            }
                            if let Some(ref net) = err.network {
                                fresh.network = Some(net.clone());
                            }
                        }) {
                            self.emit(AppEvent::Vlist(VlistPayload {
                                profiles: saved.profiles,
                                remote_at: saved.remote_at,
                                network: saved.network,
                                sub_info: saved.sub_info,
                            }));
                        }
                    }
                    return Err(err.message);
                }
            }
        }

        for extra in extra_subs {
            if primary_url_seen.as_deref() == Some(extra.url.as_str()) {
                continue;
            }
            let extra_label = if !extra.name.trim().is_empty() {
                extra.name.trim().to_string()
            } else {
                url::Url::parse(&extra.url)
                    .ok()
                    .and_then(|u| u.host_str().map(|h| h.to_string()))
                    .unwrap_or_else(|| mask_subscription(&extra.url))
            };
            match pull_remote_subscription(
                &extra.url,
                &[],
                &dev_headers,
                uplink.as_ref(),
                running,
                skip_network_record,
                app_version(),
            )
            .await
            {
                Ok((extra_profiles, e_info, e_net)) => {
                    succeeded_any = true;
                    for mut p in extra_profiles {
                        p.sub_name = extra_label.clone();
                        if seen_ids.insert(p.id.clone()) {
                            merged_remote.push(p);
                        }
                    }
                    if sub_info.is_none() {
                        sub_info = e_info;
                    }
                    if net_info.is_none() {
                        net_info = e_net;
                    }
                }
                Err(e) => {
                    let label = if extra.name.trim().is_empty() {
                        mask_subscription(&extra.url)
                    } else {
                        extra.name.clone()
                    };
                    self.push_log("sub", &format!("ek abonelik alinamadi ({label}): {}", e.message));
                    last_extra_err = Some(e.message);
                }
            }
        }

        if !succeeded_any {
            return Err(last_extra_err.unwrap_or_else(|| "Abonelik alinamadi".to_string()));
        }

        // Atomic read-modify-write so concurrent theme/proto/TUN edits are never clobbered.
        let fresh = update_store(|fresh| {
            let has_any_sub = fresh.auth.is_some()
                || fresh.subscription.is_some()
                || !fresh.extra_subscriptions.is_empty();
            let locals: Vec<Profile> = fresh
                .profiles
                .drain(..)
                .filter(|p| p.source == "local")
                .collect();
            let mut merged = Vec::new();
            let mut merged_ids: HashSet<String> = HashSet::new();
            if has_any_sub {
                for p in merged_remote {
                    if merged_ids.insert(p.id.clone()) {
                        merged.push(p);
                    }
                }
            }
            for p in locals {
                if merged_ids.insert(p.id.clone()) {
                    merged.push(p);
                }
            }
            fresh.profiles = merged;
            fresh.remote_at = Some(Utc::now().to_rfc3339());
            if let Some(ref info) = sub_info {
                if !info.mirrors.is_empty() {
                    fresh.mirrors = info.mirrors.clone();
                }
            }
            fresh.sub_info = sub_info;
            if let Some(n) = net_info {
                fresh.network = Some(n);
            }
        })?;
        Ok(VlistPayload {
            profiles: fresh.profiles,
            remote_at: fresh.remote_at,
            network: fresh.network,
            sub_info: fresh.sub_info,
        })
    }

    pub async fn refresh_sub_metadata(&self) -> Option<VlistPayload> {
        let st = load_store();
        let dev_headers = Self::build_device_headers(&st);
        let (uplink, running) = self.resolve_net_context().await;
        let info = if let Some(ref auth) = st.auth {
            match head_account_meta(
                auth,
                &st.mirrors,
                &dev_headers,
                uplink.as_ref(),
                running,
                app_version(),
            )
            .await
            {
                Ok(opt) => opt?,
                Err(401) => {
                    let _ = update_store(|fresh| {
                        fresh.auth = None;
                    });
                    self.emit(AppEvent::AccountExpired);
                    return None;
                }
                Err(_) => return None,
            }
        } else {
            let sub = st.subscription.as_ref().filter(|s| !s.url.trim().is_empty())?;
            head_subscription_meta(
                &sub.url,
                &st.mirrors,
                &dev_headers,
                uplink.as_ref(),
                running,
                app_version(),
            )
            .await?
        };
        let fresh = update_store(|fresh| {
            if !info.mirrors.is_empty() {
                fresh.mirrors = info.mirrors.clone();
            }
            fresh.sub_info = Some(info);
        })
        .ok()?;
        Some(VlistPayload {
            profiles: fresh.profiles,
            remote_at: fresh.remote_at,
            network: fresh.network,
            sub_info: fresh.sub_info,
        })
    }

    pub async fn redeem_coupon(&self, raw_code: &str) -> Result<(String, VlistPayload), String> {
        let code = raw_code.trim().to_ascii_uppercase();
        if !is_coupon_code(&code) {
            return Err("Geçersiz kupon kodu biçimi (AETH-XXXX-XXXX).".into());
        }
        let st = load_store();
        let dev_headers = Self::build_device_headers(&st);
        let (uplink, running) = self.resolve_net_context().await;

        if let Some(auth) = st.auth.clone() {
            let body = serde_json::json!({ "code": code }).to_string();
            let resp = match account_api_request(
                "POST",
                &auth.server,
                "/api/account/redeem",
                &auth.access_token,
                Some(&body),
                &st.mirrors,
                &dev_headers,
                uplink.as_ref(),
                running,
                app_version(),
            )
            .await
            {
                Ok(v) => v,
                Err((401, msg)) => {
                    let _ = update_store(|fresh| fresh.auth = None);
                    self.emit(AppEvent::AccountExpired);
                    return Err(msg);
                }
                Err((_, msg)) => return Err(msg),
            };
            let vlist = match self.pull_subscription().await {
                Ok(v) => v,
                Err(_) => {
                    let cur = load_store();
                    VlistPayload {
                        profiles: cur.profiles,
                        remote_at: cur.remote_at,
                        network: cur.network,
                        sub_info: cur.sub_info,
                    }
                }
            };
            let msg = resp
                .get("message")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.trim().to_string())
                .unwrap_or_else(|| "Kupon başarıyla uygulandı.".to_string());
            return Ok((msg, vlist));
        }

        if let Some(sub) = st.subscription.as_ref().filter(|s| !s.url.trim().is_empty()) {
            let mut u = url::Url::parse(&sub.url).map_err(|_| "Geçersiz abonelik adresi".to_string())?;
            u.set_query(None);
            u.set_fragment(None);
            let clean_path = u.path().trim_end_matches('/').to_string();
            u.set_path(&format!("{clean_path}/redeem"));
            let body = serde_json::json!({ "code": code }).to_string();
            let resp = post_redeem_coupon(
                u.as_str(),
                &st.mirrors,
                &body,
                &dev_headers,
                uplink.as_ref(),
                running,
                app_version(),
            )
            .await?;
            let vlist = match self.pull_subscription().await {
                Ok(v) => v,
                Err(_) => {
                    let cur = load_store();
                    VlistPayload {
                        profiles: cur.profiles,
                        remote_at: cur.remote_at,
                        network: cur.network,
                        sub_info: cur.sub_info,
                    }
                }
            };
            let msg = resp
                .get("message")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.trim().to_string())
                .unwrap_or_else(|| "Kupon başarıyla uygulandı.".to_string());
            Ok((msg, vlist))
        } else {
            let redeem_url = format!("https://{DEFAULT_SERVER}/redeem");
            let body = serde_json::json!({
                "code": code,
                "name": device_display_name()
            })
            .to_string();
            let resp = post_redeem_coupon(
                &redeem_url,
                &st.mirrors,
                &body,
                &dev_headers,
                uplink.as_ref(),
                running,
                app_version(),
            )
            .await?;
            let raw_sub = resp
                .get("subUrl")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .or_else(|| {
                    resp.get("token")
                        .and_then(|v| v.as_str())
                        .map(|t| format!("https://{DEFAULT_SERVER}/sub/{t}"))
                })
                .ok_or_else(|| "Sunucudan abonelik bilgisi alınamadı.".to_string())?;
            let norm = normalize_subscription(&raw_sub, DEFAULT_SERVER)?;
            let url = migrate_subscription_url(&norm, DEFAULT_SERVER, LEGACY_SERVERS);
            update_store(|fresh| {
                fresh.subscription = Some(Subscription {
                    url,
                    name: String::new(),
                });
            })?;
            let vlist = self.pull_subscription().await?;
            Ok(("Kupon aktive edildi ve abonelik bağlandı.".into(), vlist))
        }
    }

    async fn stop_children_unlocked(
        &self,
        bump_seq: bool,
        emit_status: bool,
        error_msg: Option<String>,
        preserve_kill_switch: bool,
    ) {
        let (mut child, pkexec, mut xray, traffic_task, watchdog_task) = {
            let Ok(mut st) = self.inner.lock() else {
                return;
            };
            if bump_seq {
                st.connect_seq += 1;
            }
            st.active_id = None;
            st.exit_ip.clear();
            st.exit_geo = None;
            st.latency_ms = 0;
            st.connected_at = 0;
            st.tun_active = false;
            st.kill_switch_active = preserve_kill_switch;
            (
                st.child.take(),
                std::mem::replace(&mut st.child_via_pkexec, false),
                st.xray_child.take(),
                st.traffic_task.take(),
                st.watchdog_task.take(),
            )
        };
        if let Some(t) = traffic_task {
            t.abort();
        }
        if let Some(w) = watchdog_task {
            w.abort();
        }
        if child.is_some() || xray.is_some() {
            let _ = tokio::task::spawn_blocking(move || {
                if let Some(ref mut c) = child {
                    graceful_stop_child(c, pkexec);
                }
                if let Some(ref mut x) = xray {
                    graceful_stop_child(x, false);
                }
            })
            .await;
        }
        clear_pid_file("core.pid");
        clear_pid_file("xray.pid");
        if !preserve_kill_switch {
            clear_system_proxy_async().await;
        } else {
            // Even if previous mode was TUN (where system proxy was cleared), arm dead local proxy
            // while Kill Switch is active so browsers/proxy-aware apps cannot leak during reconnect.
            apply_system_proxy_async().await;
        }
        if emit_status {
            self.emit(AppEvent::Status(self.status_payload(error_msg, Some(String::new()))));
        }
    }

    pub async fn stop_async(&self, emit_status: bool) {
        // Bump sequence immediately and cancel any pending auto-reconnect.
        let reconnect_task = if let Ok(mut st) = self.inner.lock() {
            st.connect_seq += 1;
            st.reconnect_attempts = 0;
            st.kill_switch_active = false;
            st.reconnect_task.take()
        } else {
            None
        };
        if let Some(r) = reconnect_task {
            r.abort();
        }
        let _op = self.op_lock.lock().await;
        self.stop_children_unlocked(false, emit_status, None, false).await;
    }

    pub fn stop_sync(&self) {
        let (mut child, pkexec, mut xray, traffic_task, watchdog_task, reconnect_task) = {
            let Ok(mut st) = self.inner.lock() else {
                return;
            };
            st.connect_seq += 1;
            st.active_id = None;
            st.exit_ip.clear();
            st.exit_geo = None;
            st.latency_ms = 0;
            st.connected_at = 0;
            st.tun_active = false;
            st.kill_switch_active = false;
            st.reconnect_attempts = 0;
            (
                st.child.take(),
                std::mem::replace(&mut st.child_via_pkexec, false),
                st.xray_child.take(),
                st.traffic_task.take(),
                st.watchdog_task.take(),
                st.reconnect_task.take(),
            )
        };
        if let Some(r) = reconnect_task {
            r.abort();
        }
        if let Some(t) = traffic_task {
            t.abort();
        }
        if let Some(w) = watchdog_task {
            w.abort();
        }
        if let Some(ref mut c) = child {
            graceful_stop_child(c, pkexec);
        }
        if let Some(ref mut x) = xray {
            graceful_stop_child(x, false);
        }
        clear_pid_file("core.pid");
        clear_pid_file("xray.pid");
        clear_system_proxy();
    }

    fn alloc_port_excluding(exclude: u16) -> Option<u16> {
        let local_port = effective_local_port();
        for _ in 0..8 {
            let p = TcpListener::bind(("127.0.0.1", 0))
                .ok()
                .and_then(|l| l.local_addr().ok())
                .map(|a| a.port())?;
            if p != exclude && p != local_port {
                return Some(p);
            }
        }
        None
    }

    fn is_port_free(port: u16, allow_lan: bool) -> bool {
        let addr = if allow_lan { "0.0.0.0" } else { "127.0.0.1" };
        TcpListener::bind((addr, port)).is_ok()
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

    fn check_child_exited(&self, check_xray: bool) -> Option<String> {
        let mut st = self.inner.lock().ok()?;
        if check_xray {
            if let Some(ref mut x) = st.xray_child {
                if let Ok(Some(code)) = x.try_wait() {
                    return Some(format!("Xray erken sonlandı ({code})"));
                }
            }
        } else if let Some(ref mut c) = st.child {
            if let Ok(Some(code)) = c.try_wait() {
                return Some(format!("Çekirdek erken sonlandı ({code})"));
            }
        }
        None
    }

    async fn wait_port_or_exit(
        &self,
        port: u16,
        timeout_ms: u64,
        seq: u64,
        check_xray: bool,
    ) -> Result<(), String> {
        let deadline = tokio::time::Instant::now() + Duration::from_millis(timeout_ms);
        while tokio::time::Instant::now() < deadline {
            if self.current_seq() != seq {
                return Err("iptal edildi".into());
            }
            if TcpStream::connect(("127.0.0.1", port)).await.is_ok() {
                return Ok(());
            }
            if let Some(dead) = self.check_child_exited(check_xray) {
                let tag = if check_xray { "xray" } else { "core" };
                if let Some(detail) = self.last_tag_log(tag) {
                    return Err(format!("{dead}: {detail}"));
                }
                return Err(dead);
            }
            sleep(Duration::from_millis(25)).await;
        }
        Err("Çekirdek portu açılmadı".into())
    }

    fn spawn_watchdog(&self, seq: u64) {
        let mgr = self.clone();
        let handle = tokio::spawn(async move {
            loop {
                sleep(Duration::from_secs(1)).await;
                if mgr.current_seq() != seq {
                    break;
                }
                let crashed_tag: Option<(&'static str, String)> = {
                    let Ok(mut st) = mgr.inner.lock() else {
                        break;
                    };
                    if st.connect_seq != seq || st.child.is_none() {
                        break;
                    }
                    let mut dead = None;
                    if let Some(ref mut c) = st.child {
                        if let Ok(Some(status)) = c.try_wait() {
                            dead = Some(("core", format!("VPN çekirdeği beklenmedik şekilde kapandı ({status})")));
                        }
                    }
                    if dead.is_none() {
                        if let Some(ref mut x) = st.xray_child {
                            if let Ok(Some(status)) = x.try_wait() {
                                dead = Some(("xray", format!("Xray çekirdeği beklenmedik şekilde kapandı ({status})")));
                            }
                        }
                    }
                    dead
                };

                if let Some((tag, base_msg)) = crashed_tag {
                    let detail = mgr.last_tag_log(tag);
                    let full_msg = match detail {
                        Some(d) => format!("{base_msg}: {d}"),
                        None => base_msg,
                    };
                    mgr.push_log("watchdog", &full_msg);
                    let st_settings = load_store().settings;
                    let auto_reconnect = st_settings.auto_reconnect || st_settings.kill_switch;
                    let ks = st_settings.kill_switch;
                    let target = mgr
                        .inner
                        .lock()
                        .ok()
                        .and_then(|st| st.last_profile_id.clone().map(|id| (id, st.last_proto.clone())));

                    let should_reconnect = {
                        let _op = mgr.op_lock.lock().await;
                        if mgr.current_seq() != seq {
                            false
                        } else if auto_reconnect && target.is_some() {
                            mgr.stop_children_unlocked(true, false, None, ks).await;
                            true
                        } else {
                            mgr.stop_children_unlocked(true, true, Some(full_msg.clone()), ks).await;
                            false
                        }
                    };

                    if should_reconnect {
                        if let Some((pid, proto)) = target {
                            let r_mgr = mgr.clone();
                            let initial_err = full_msg;
                            let max_tries: u8 = if ks { 5 } else { 3 };
                            let r_handle = tokio::spawn(async move {
                                let mut last_err = initial_err;
                                for attempt in 1..=max_tries {
                                    if let Ok(mut st) = r_mgr.inner.lock() {
                                        st.reconnect_attempts = attempt;
                                    }
                                    r_mgr.push_log(
                                        "watchdog",
                                        &format!("otomatik yeniden baglanti denemesi {attempt}/{max_tries}"),
                                    );
                                    r_mgr.emit(AppEvent::Status(r_mgr.status_payload(
                                        Some(last_err.clone()),
                                        Some(format!("Yeniden bağlanıyor… ({attempt}/{max_tries})")),
                                    )));
                                    let backoff = if ks { 1500 } else { 2500 };
                                    sleep(Duration::from_millis(backoff * u64::from(attempt))).await;
                                    match r_mgr.start_core_inner(&pid, &proto, true).await {
                                        Ok(_) => {
                                            if let Ok(mut st) = r_mgr.inner.lock() {
                                                st.reconnect_attempts = 0;
                                                st.kill_switch_active = false;
                                            }
                                            return;
                                        }
                                        Err(e) => {
                                            if e.contains("iptal edildi")
                                                || e.contains("yetkilendirmesi")
                                            {
                                                return;
                                            }
                                            last_err = e;
                                        }
                                    }
                                }
                                if let Ok(mut st) = r_mgr.inner.lock() {
                                    st.reconnect_attempts = 0;
                                }
                                r_mgr.emit(AppEvent::Status(r_mgr.status_payload(
                                    Some(last_err),
                                    Some(String::new()),
                                )));
                            });
                            if let Ok(mut st) = mgr.inner.lock() {
                                if let Some(old) = st.reconnect_task.replace(r_handle) {
                                    old.abort();
                                }
                            }
                        }
                    }
                    break;
                }
            }
        });

        if let Ok(mut st) = self.inner.lock() {
            if let Some(old) = st.watchdog_task.replace(handle) {
                old.abort();
            }
        }
    }

    fn spawn_traffic_monitor(
        &self,
        api_port: u16,
        api_secret: String,
        connected_at: u64,
        tun: bool,
        seq: u64,
    ) {
        let mgr = self.clone();
        let handle = tokio::spawn(async move {
            let mut total_up: u64 = 0;
            let mut total_down: u64 = 0;

            if api_port > 0 {
                let mut attempts = 0u8;
                while mgr.current_seq() == seq && mgr.is_running() && attempts < 6 {
                    match TcpStream::connect(("127.0.0.1", api_port)).await {
                        Ok(mut stream) => {
                            attempts = 0;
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
                                    if mgr.current_seq() != seq {
                                        return;
                                    }
                                    line.clear();
                                    match reader.read_line(&mut line).await {
                                        Ok(0) | Err(_) => break,
                                        Ok(_) => {
                                            let t = line.trim();
                                            if !t.starts_with('{') {
                                                continue;
                                            }
                                            if let Ok(v) = serde_json::from_str::<serde_json::Value>(t) {
                                                let up =
                                                    v.get("up").and_then(|x| x.as_u64()).unwrap_or(0);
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
                            attempts += 1;
                            sleep(Duration::from_millis(400)).await;
                        }
                        Err(_) => {
                            attempts += 1;
                            sleep(Duration::from_millis(250 * u64::from(attempts))).await;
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
                    if mgr.current_seq() != seq || !mgr.is_running() {
                        break;
                    }
                    // On Linux TUN devices: rx_bytes = packets received by OS from tunnel (download),
                    // tx_bytes = packets transmitted by OS into tunnel (upload).
                    let rx = fs::read_to_string("/sys/class/net/aether-tun/statistics/rx_bytes")
                        .ok()
                        .and_then(|s| s.trim().parse::<u64>().ok());
                    let tx = fs::read_to_string("/sys/class/net/aether-tun/statistics/tx_bytes")
                        .ok()
                        .and_then(|s| s.trim().parse::<u64>().ok());
                    if let (Some(r), Some(t)) = (rx, tx) {
                        if let (Some(pr), Some(pt)) = (prev_rx, prev_tx) {
                            let down = r.saturating_sub(pr);
                            let up = t.saturating_sub(pt);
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
            if let Some(old) = st.traffic_task.replace(handle) {
                old.abort();
            }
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
        settings: &VpnSettings,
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
            .and_then(|p| u16::try_from(p).ok())
            .filter(|&p| p > 0)
            .unwrap_or(443);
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
            let cloned = info.clone();
            let _ = update_store_bg(|st| {
                st.network = Some(cloned);
            });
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
            && server.parse::<IpAddr>().is_err()
        {
            if let Some(v4) = bypass_ips
                .iter()
                .find(|ip| ip.parse::<std::net::Ipv4Addr>().is_ok())
            {
                dial_address = v4.clone();
            } else {
                dial_address = bypass_ips[0].clone();
            }
        }

        let mut xray_port: u16 = 0;
        if via_xray {
            if !xray_bin.exists() {
                return Err(
                    "Bu hat için yerleşik Xray çekirdeği bulunamadı (resources/bin/aether-xray)."
                        .into(),
                );
            }
            xray_port = Self::alloc_port_excluding(0).ok_or("Xray portu ayrilamadi")?;
            let pins = xray_pins(&profile.outbound, network.as_ref());
            let xcfg = build_xray_config(&profile.outbound, &pins, uplink, xray_port, &dial_address);
            let xcfg_path = data_path("xray-active.json");
            write_atomic(
                &xcfg_path,
                &serde_json::to_string_pretty(&xcfg).map_err(|e| e.to_string())?,
            )?;
            let mut xcmd = Command::new(xray_bin);
            apply_no_window(&mut xcmd);
            apply_pdeathsig(&mut xcmd);
            let mut xproc = xcmd
                .args(["run", "-c"])
                .arg(&xcfg_path)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|e| format!("xray baslatilamadi: {e}"))?;
            win_job::attach(&xproc);
            if let Some(xerr) = xproc.stderr.take() {
                self.spawn_stderr_drain("xray", xerr);
            }
            if self.current_seq() != seq {
                graceful_stop_child(&mut xproc, false);
                return Err("iptal edildi".into());
            }
            write_pid_file("xray.pid", xproc.id());
            let old_xray = self
                .inner
                .lock()
                .ok()
                .and_then(|mut st| st.xray_child.replace(xproc));
            if let Some(mut old) = old_xray {
                let _ = tokio::task::spawn_blocking(move || graceful_stop_child(&mut old, false)).await;
            }
            self.wait_port_or_exit(xray_port, 6000, seq, true).await?;
        }

        let local_port = if settings.local_port < 1024 {
            crate::models::LOCAL_PORT
        } else {
            settings.local_port
        };
        if !Self::is_port_free(local_port, settings.allow_lan) {
            return Err(format!(
                "Yerel proxy portu ({local_port}) başka bir uygulama tarafından kullanılıyor."
            ));
        }

        let api_port = Self::alloc_port_excluding(xray_port).unwrap_or(0);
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
                local_port,
                xray_port,
                xray_process: &xray_proc_name,
                xray_path: &xray_path_str,
                ipv6: if is_tun { Self::is_host_ipv6_enabled() } else { true },
                bypass_ips: &bypass_ips,
                api_port,
                api_secret: &api_secret,
                settings: settings.clone(),
            },
        );
        let cfg_path = data_path("active.json");
        write_atomic(
            &cfg_path,
            &serde_json::to_string_pretty(&cfg).map_err(|e| e.to_string())?,
        )?;

        let mut proc = if is_tun && use_pkexec {
            #[cfg(target_os = "linux")]
            let effective_core = Self::stage_for_pkexec(core_bin)?;
            #[cfg(not(target_os = "linux"))]
            let effective_core = core_bin.to_path_buf();

            self.emit(AppEvent::Status(self.status_payload(
                None,
                Some("Yönetici şifresi bekleniyor…".into()),
            )));
            let mut p = Command::new("pkexec")
                .args(["sh", "-c", &build_pkexec_wrapper(), "_"])
                .arg(&effective_core)
                .arg(&cfg_path)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|e| format!("pkexec baslatilamadi: {e}"))?;

            let stderr = p.stderr.take().ok_or("pkexec stderr alinamadi")?;
            let (auth_tx, auth_rx) = tokio::sync::oneshot::channel::<bool>();
            let mgr_log = self.clone();
            // CRITICAL: Keep draining stderr until EOF AFTER seeing PKEXEC_AUTH_MARKER so
            // sing-box never hits a broken pipe (SIGPIPE) when logging warnings/errors!
            let _ = std::thread::Builder::new()
                .name("aether-pkexec-log".into())
                .spawn(move || {
                    use std::io::BufRead;
                    let mut reader = std::io::BufReader::new(stderr);
                    let mut line = String::new();
                    let mut tx = Some(auth_tx);
                    while let Ok(n) = reader.read_line(&mut line) {
                        if n == 0 {
                            break;
                        }
                        if line.contains(PKEXEC_AUTH_MARKER) {
                            if let Some(sender) = tx.take() {
                                let _ = sender.send(true);
                            }
                        } else {
                            mgr_log.push_log("core", &line);
                        }
                        line.clear();
                    }
                    if let Some(sender) = tx.take() {
                        let _ = sender.send(false);
                    }
                });

            let auth_ok = auth_rx.await.unwrap_or(false);
            if !auth_ok || self.current_seq() != seq {
                graceful_stop_child(&mut p, true);
                if self.current_seq() != seq {
                    return Err("iptal edildi".into());
                }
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
            apply_pdeathsig(&mut ccmd);
            let mut p = ccmd
                .args(["run", "-c"])
                .arg(&cfg_path)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|e| format!("cekirdek baslatilamadi: {e}"))?;
            win_job::attach(&p);
            if let Some(cerr) = p.stderr.take() {
                self.spawn_stderr_drain("core", cerr);
            }
            p
        };

        if self.current_seq() != seq {
            graceful_stop_child(&mut proc, is_tun && use_pkexec);
            return Err("iptal edildi".into());
        }

        if !(is_tun && use_pkexec) {
            write_pid_file("core.pid", proc.id());
        }
        let old_core = if let Ok(mut st) = self.inner.lock() {
            let old_pk = st.child_via_pkexec;
            let old = st.child.replace(proc);
            st.child_via_pkexec = is_tun && use_pkexec;
            st.active_id = Some(profile.id.clone());
            st.tun_active = is_tun;
            old.map(|c| (c, old_pk))
        } else {
            None
        };
        if let Some((mut old, old_pk)) = old_core {
            let _ = tokio::task::spawn_blocking(move || graceful_stop_child(&mut old, old_pk)).await;
        }

        self.wait_port_or_exit(local_port, 9000, seq, false).await?;

        let mut exit_res = Err("Tünel zaman aşımı".to_string());
        for i in 0..4 {
            if self.current_seq() != seq {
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
        let proxy_res = exit_res?;
        let mut final_res = proxy_res.clone();

        if is_tun {
            let mut direct_ok = None;
            let mut mismatch_ip = None;
            for i in 0..3 {
                if self.current_seq() != seq {
                    return Err("iptal edildi".into());
                }
                if let Ok(r) = probe_exit_ip(false).await {
                    if ips_match_for_tun(&proxy_res.0, &r.0) {
                        direct_ok = Some(r);
                        break;
                    } else {
                        mismatch_ip = Some(r.0);
                    }
                }
                sleep(Duration::from_millis(400 + i * 300)).await;
            }
            if let Some(d) = direct_ok {
                final_res = d;
            } else if let Some(isp_ip) = mismatch_ip {
                self.push_log(
                    "core",
                    &format!("TUN dogrulama uyusmazligi: proxy={}, direct={}", proxy_res.0, isp_ip),
                );
                return Err(format!(
                    "TUN yönlendirmesi doğrulanamadı (doğrudan çıkış {isp_ip}, VPN çıkışı {}).",
                    proxy_res.0
                ));
            } else {
                return Err("TUN arayüzünden internet trafiği geçmedi.".into());
            }
            clear_system_proxy_async().await;
        } else {
            apply_system_proxy_async().await;
            if self.current_seq() != seq {
                clear_system_proxy_async().await;
                return Err("iptal edildi".into());
            }
        }

        if self.current_seq() != seq {
            return Err("iptal edildi".into());
        }

        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let exit_ip_for_geo = final_res.0.clone();
        if let Ok(mut st) = self.inner.lock() {
            st.exit_ip = final_res.0;
            st.exit_geo = None;
            st.latency_ms = final_res.1;
            st.connected_at = now_ms;
            st.active_id = Some(profile.id.clone());
            st.kill_switch_active = false;
            st.reconnect_attempts = 0;
        }
        self.spawn_traffic_monitor(api_port, api_secret, now_ms, is_tun, seq);
        self.spawn_watchdog(seq);
        let payload = self.status_payload(None, Some(String::new()));
        self.emit(AppEvent::Status(payload.clone()));

        // Fetch exit GeoIP asynchronously so connection completes instantaneously.
        let geo_mgr = self.clone();
        tokio::spawn(async move {
            if let Some(geo) = probe_exit_geo(local_port, &exit_ip_for_geo).await {
                let updated = if let Ok(mut st) = geo_mgr.inner.lock() {
                    if st.connect_seq == seq && st.child.is_some() {
                        st.exit_geo = Some(geo);
                        true
                    } else {
                        false
                    }
                } else {
                    false
                };
                if updated {
                    geo_mgr.emit(AppEvent::Status(geo_mgr.status_payload(None, None)));
                }
            }
        });

        Ok(payload)
    }

    pub async fn start_core(&self, id: &str, transport: &str) -> Result<StatusPayload, String> {
        self.start_core_inner(id, transport, false).await
    }

    async fn start_core_inner(
        &self,
        id: &str,
        transport: &str,
        from_reconnect: bool,
    ) -> Result<StatusPayload, String> {
        // Reserve a fresh sequence number FIRST so any concurrent start_core aborts immediately.
        let (seq, old_reconnect) = {
            let mut st = self.inner.lock().map_err(|_| "lock")?;
            st.connect_seq += 1;
            st.last_profile_id = Some(id.to_string());
            st.last_proto = if transport.is_empty() {
                "auto".to_string()
            } else {
                transport.to_string()
            };
            let old_r = if !from_reconnect {
                st.reconnect_attempts = 0;
                st.reconnect_task.take()
            } else {
                None
            };
            (st.connect_seq, old_r)
        };
        if let Some(r) = old_reconnect {
            r.abort();
        }
        let _op = self.op_lock.lock().await;
        if self.current_seq() != seq {
            return Err("iptal edildi".into());
        }
        self.stop_children_unlocked(false, false, None, from_reconnect && load_store().settings.kill_switch).await;
        if self.current_seq() != seq {
            return Err("iptal edildi".into());
        }

        let store = load_store();
        let settings = store.settings.clone();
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
                if unsafe { libc::geteuid() } == 0 {
                    // Already running as root: run bundled core directly without pkexec.
                    use_pkexec = false;
                } else {
                    let pw = match c_pw {
                        Some(cached) => cached,
                        None => {
                            let found = tokio::task::spawn_blocking(Self::find_passwordless_tun_core)
                                .await
                                .ok()
                                .flatten();
                            if let Ok(mut st) = self.inner.lock() {
                                st.cached_pw_core = Some(found.clone());
                            }
                            found
                        }
                    };
                    let pk = c_pk.unwrap_or_else(Self::has_pkexec);
                    if let Some(p) = pw {
                        core_bin = p;
                    } else if pk {
                        // One-time automatic passwordless TUN setup: ask for admin password ONCE
                        // so every future connect, protocol switch, fallback, and disconnect uses
                        // 0 passwords!
                        self.emit(AppEvent::Status(self.status_payload(
                            None,
                            Some("Şifresiz TUN kuruluyor (yalnızca 1 kez)…".into()),
                        )));
                        let setup_res =
                            tokio::task::spawn_blocking(Self::install_linux_passwordless_tun)
                                .await
                                .map_err(|e| e.to_string())
                                .and_then(|r| r);
                        if self.current_seq() != seq {
                            return Err("iptal edildi".into());
                        }
                        match setup_res {
                            Ok(true) => {
                                self.invalidate_caps_cache();
                                let found = tokio::task::spawn_blocking(Self::find_passwordless_tun_core)
                                    .await
                                    .ok()
                                    .flatten();
                                if let Ok(mut st) = self.inner.lock() {
                                    st.cached_pw_core = Some(found.clone());
                                }
                                if let Some(p) = found {
                                    core_bin = p;
                                    use_pkexec = false;
                                } else {
                                    use_pkexec = true;
                                }
                            }
                            Err(e) if e.contains("setcap") => {
                                // System lacks libcap/setcap: fall back to single-shot pkexec
                                use_pkexec = true;
                            }
                            Err(e) => {
                                return Err(e);
                            }
                            Ok(false) => {
                                use_pkexec = true;
                            }
                        }
                    } else {
                        return Err(
                            "NEED_ADMIN:TUN modu yönetici yetkisi ister (pkexec bulunamadı).".into(),
                        );
                    }
                }
            }
        }

        let uplink = tokio::task::spawn_blocking(detect_uplink)
            .await
            .ok()
            .flatten();
        let known_mitm = store.network.as_ref().map(|n| n.mitm).unwrap_or(false);
        let max_attempts = if is_tun && use_pkexec { 1 } else { 3 };
        let candidates: Vec<Profile> = if transport == "exact" {
            let p = store
                .profiles
                .iter()
                .find(|p| p.id == id)
                .ok_or_else(|| "Düğüm yok".to_string())?;
            vec![p.clone()]
        } else if id == "__auto__" || transport.is_empty() || transport == "auto" {
            let pref = if id == "__auto__" || id.is_empty() {
                None
            } else {
                Some(id)
            };
            let list = smart_auto_candidates(&store, pref, known_mitm);
            if list.is_empty() {
                return Err("Düğüm yok".into());
            }
            // Never prompt pkexec password repeatedly across fallback attempts!
            list.into_iter().take(max_attempts).collect()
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
                    &settings,
                )
                .await
            {
                Ok(p) => return Ok(p),
                Err(e) => {
                    // Only tear down if no newer connection sequence took over.
                    if self.current_seq() == seq {
                        self.stop_children_unlocked(false, false, None, from_reconnect && settings.kill_switch).await;
                    }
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
            // Stage out of AppImage FUSE mount so root (pkexec) can read and install it.
            let staged = Self::stage_for_pkexec(&bin)?;
            let script = build_tun_install_script(LINUX_SYSTEM_CORE);
            let out = Command::new("pkexec")
                .args(["sh", "-c", &script, "_"])
                .arg(&staged)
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
            // Wait for PowerShell UAC launch result so clicking "No" in UAC does NOT close the app.
            let ok = ps
                .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &cmd])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if ok {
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
