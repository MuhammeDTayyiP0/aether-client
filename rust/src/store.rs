use rand::Rng;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, OnceLock, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use url::Url;

use crate::links::{migrate_subscription_url, parse_mirrors_list};
use crate::models::{Store, DEFAULT_SERVER, LEGACY_SERVERS, LOCAL_PORT};

static DATA_DIR_CACHE: OnceLock<PathBuf> = OnceLock::new();
static STORE_CACHE: OnceLock<RwLock<Store>> = OnceLock::new();
static DISK_WRITE_LOCK: Mutex<()> = Mutex::new(());
static BG_WRITER_TX: OnceLock<Sender<()>> = OnceLock::new();
static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

#[cfg(unix)]
fn tighten_dir_perms(dir: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
}

#[cfg(not(unix))]
fn tighten_dir_perms(_dir: &Path) {}

pub fn data_dir() -> PathBuf {
    DATA_DIR_CACHE
        .get_or_init(|| {
            for arg in std::env::args() {
                if let Some(custom) = arg.strip_prefix("--aether-data-dir=") {
                    let trimmed = custom.trim();
                    if !trimmed.is_empty() {
                        return PathBuf::from(trimmed);
                    }
                }
            }
            let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
            base.join("aether-rs")
        })
        .clone()
}

pub fn data_path(name: &str) -> PathBuf {
    data_dir().join(name)
}

pub fn write_atomic(file: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        tighten_dir_perms(parent);
    }
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let file_name = file
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("aether");
    let tmp = file.with_file_name(format!(".{file_name}.{}.{seq}.tmp", std::process::id()));

    let write_res = (|| -> Result<(), String> {
        let mut opts = OpenOptions::new();
        opts.create(true).write(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp).map_err(|e| e.to_string())?;
        f.write_all(content.as_bytes()).map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
        Ok(())
    })();

    if let Err(e) = write_res {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }

    let mut last_err = String::new();
    for attempt in 0..4 {
        match fs::rename(&tmp, file) {
            Ok(()) => {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = fs::set_permissions(file, fs::Permissions::from_mode(0o600));
                }
                return Ok(());
            }
            Err(e) => {
                last_err = e.to_string();
                if attempt < 3 {
                    std::thread::sleep(Duration::from_millis(25 * (attempt as u64 + 1)));
                }
            }
        }
    }
    let _ = fs::remove_file(&tmp);
    Err(last_err)
}

fn generate_device_id() -> String {
    let mut bytes = [0u8; 12];
    rand::thread_rng().fill(&mut bytes);
    hex::encode(bytes)
}

pub fn device_display_name() -> String {
    let os = if cfg!(target_os = "windows") {
        "Windows"
    } else if cfg!(target_os = "macos") {
        "macOS"
    } else {
        "Linux"
    };
    let host = std::env::var("HOSTNAME")
        .or_else(|_| std::env::var("COMPUTERNAME"))
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            fs::read_to_string("/etc/hostname")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        })
        .unwrap_or_default();
    let label = if host.is_empty() {
        os.to_string()
    } else {
        format!("{os} · {}", host.trim())
    };
    label.chars().take(48).collect()
}

pub fn migrate_store(mut store: Store) -> Store {
    if store.locale != "en" {
        store.locale = "tr".into();
    }
    if !matches!(store.theme.as_str(), "light" | "system") {
        store.theme = "dark".into();
    }
    if !matches!(store.mood.as_str(), "sage" | "apricot" | "pearl" | "rose") {
        store.mood = "sage".into();
    }
    if !matches!(
        store.selected_proto.as_str(),
        "auto" | "xh" | "direct" | "upg" | "ws" | "grpc"
    ) {
        store.selected_proto = "auto".into();
    }
    if let Some(ref mut sub) = store.subscription {
        sub.url = migrate_subscription_url(&sub.url, DEFAULT_SERVER, LEGACY_SERVERS);
    }
    for sub in &mut store.extra_subscriptions {
        sub.url = migrate_subscription_url(&sub.url, DEFAULT_SERVER, LEGACY_SERVERS);
    }
    if let Some(ref net) = store.network {
        if LEGACY_SERVERS
            .iter()
            .any(|l| l.eq_ignore_ascii_case(&net.host))
        {
            store.network = None;
        }
    }
    if let Some(ref mut auth) = store.auth {
        if auth.access_token.trim().is_empty() || auth.username.trim().is_empty() {
            store.auth = None;
        } else {
            let srv = auth.server.trim();
            if srv.is_empty()
                || LEGACY_SERVERS
                    .iter()
                    .any(|l| l.eq_ignore_ascii_case(srv))
            {
                auth.server = DEFAULT_SERVER.to_string();
            }
        }
    }
    let has_sub = store.auth.is_some()
        || store.subscription.is_some()
        || !store.extra_subscriptions.is_empty();
    store
        .profiles
        .retain(|p| p.source == "local" || has_sub);
    store
        .favorites
        .retain(|fid| store.profiles.iter().any(|p| &p.id == fid));
    if !matches!(
        store.settings.routing_mode.as_str(),
        "global" | "smart_tr" | "bypass"
    ) {
        store.settings.routing_mode = "global".into();
    }
    if !matches!(
        store.settings.dns_preset.as_str(),
        "cloudflare" | "google" | "quad9" | "system" | "custom"
    ) {
        store.settings.dns_preset = "cloudflare".into();
    }
    store.settings.tun_mtu = store.settings.tun_mtu.clamp(1280, 1500);
    if store.settings.local_port < 1024 {
        store.settings.local_port = LOCAL_PORT;
    }
    if !matches!(store.settings.sub_refresh_hours, 0 | 6 | 12 | 24) {
        store.settings.sub_refresh_hours = 12;
    }
    let valid_dev_id = store.device_id.len() >= 16
        && store.device_id.len() <= 64
        && store.device_id.chars().all(|c| c.is_ascii_hexdigit());
    if !valid_dev_id {
        store.device_id = generate_device_id();
    }
    store.mirrors = parse_mirrors_list(&store.mirrors);
    store
}

pub fn effective_local_port() -> u16 {
    let p = load_store().settings.local_port;
    if p < 1024 { LOCAL_PORT } else { p }
}

fn load_store_from_disk() -> Store {
    let path = data_path("profiles.json");
    let raw = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(_) => return migrate_store(Store::default()),
    };
    let parsed: Store = match serde_json::from_str(&raw) {
        Ok(s) => s,
        Err(_) => {
            if !raw.trim().is_empty() {
                let ts = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let backup = data_path(&format!("profiles.json.corrupt.{ts}"));
                let _ = fs::copy(&path, &backup);
            }
            Store::default()
        }
    };
    migrate_store(parsed)
}

fn store_lock() -> &'static RwLock<Store> {
    STORE_CACHE.get_or_init(|| RwLock::new(load_store_from_disk()))
}

pub fn load_store() -> Store {
    store_lock()
        .read()
        .map(|g| g.clone())
        .unwrap_or_else(|e| e.into_inner().clone())
}

fn flush_store_to_disk(store: &Store) -> Result<(), String> {
    let _guard = DISK_WRITE_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let text = serde_json::to_string_pretty(store).map_err(|e| e.to_string())?;
    write_atomic(&data_path("profiles.json"), &text)
}

fn enqueue_bg_flush() {
    let tx = BG_WRITER_TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<()>();
        let _ = std::thread::Builder::new()
            .name("aether-store".into())
            .spawn(move || {
                while rx.recv().is_ok() {
                    // Coalesce burst clicks into one atomic flush of the latest snapshot
                    while rx.try_recv().is_ok() {}
                    let latest = load_store();
                    let _ = flush_store_to_disk(&latest);
                }
            });
        tx
    });
    let _ = tx.send(());
}

#[allow(dead_code)]
pub fn save_store(store: &Store) -> Result<(), String> {
    {
        let mut w = store_lock().write().unwrap_or_else(|e| e.into_inner());
        *w = store.clone();
    }
    flush_store_to_disk(store)
}

#[allow(dead_code)]
pub fn save_store_bg(store: Store) {
    {
        let mut w = store_lock().write().unwrap_or_else(|e| e.into_inner());
        *w = store;
    }
    enqueue_bg_flush();
}

/// Atomic read-modify-write under the store lock, flushing synchronously to disk.
pub fn update_store<F>(f: F) -> Result<Store, String>
where
    F: FnOnce(&mut Store),
{
    let snapshot = {
        let mut w = store_lock().write().unwrap_or_else(|e| e.into_inner());
        f(&mut w);
        w.clone()
    };
    flush_store_to_disk(&snapshot)?;
    Ok(snapshot)
}

/// Atomic read-modify-write under the store lock, coalesced async flush to disk.
pub fn update_store_bg<F>(f: F) -> Store
where
    F: FnOnce(&mut Store),
{
    let snapshot = {
        let mut w = store_lock().write().unwrap_or_else(|e| e.into_inner());
        f(&mut w);
        w.clone()
    };
    enqueue_bg_flush();
    snapshot
}

pub fn mask_subscription(raw_url: &str) -> String {
    match Url::parse(raw_url) {
        Ok(u) => {
            let host = u.host_str().unwrap_or("");
            let trimmed_path = u.path().trim_end_matches('/');
            let segs: Vec<&str> = trimmed_path.split('/').collect();
            if let Some((token, prefix)) = segs.split_last() {
                if !token.is_empty() {
                    let short: String = token.chars().take(4).collect();
                    return format!("{}{}/{}…", host, prefix.join("/"), short);
                }
            }
            if !host.is_empty() {
                format!("{host}/…")
            } else {
                raw_url.chars().take(28).collect()
            }
        }
        Err(_) => raw_url.chars().take(28).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_subscription_even_with_trailing_slash() {
        assert_eq!(
            mask_subscription("https://example.com/sub/SECRET_TOKEN_9999/"),
            "example.com/sub/SECR…"
        );
        assert_eq!(
            mask_subscription("https://example.com/sub/ABCD1234"),
            "example.com/sub/ABCD…"
        );
    }
}
