use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, OnceLock, RwLock};
use url::Url;

use crate::links::migrate_subscription_url;
use crate::models::{Store, DEFAULT_SERVER, LEGACY_SERVERS};

static DATA_DIR_CACHE: OnceLock<PathBuf> = OnceLock::new();
static STORE_CACHE: OnceLock<RwLock<Store>> = OnceLock::new();
static DISK_WRITE_LOCK: Mutex<()> = Mutex::new(());
static BG_WRITER_TX: OnceLock<Sender<()>> = OnceLock::new();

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
    }
    let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, content).map_err(|e| e.to_string())?;
    fs::rename(&tmp, file).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn migrate_store(mut store: Store) -> Store {
    if store.locale != "en" {
        store.locale = "tr".into();
    }
    if store.theme != "light" {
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
    if let Some(ref net) = store.network {
        if LEGACY_SERVERS
            .iter()
            .any(|l| l.eq_ignore_ascii_case(&net.host))
        {
            store.network = None;
        }
    }
    let has_sub = store.subscription.is_some();
    store
        .profiles
        .retain(|p| p.source == "local" || has_sub);
    store
}

fn load_store_from_disk() -> Store {
    let path = data_path("profiles.json");
    let raw = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(_) => return Store::default(),
    };
    let parsed: Store = serde_json::from_str(&raw).unwrap_or_default();
    migrate_store(parsed)
}

fn store_lock() -> &'static RwLock<Store> {
    STORE_CACHE.get_or_init(|| RwLock::new(load_store_from_disk()))
}

pub fn load_store() -> Store {
    store_lock()
        .read()
        .map(|g| g.clone())
        .unwrap_or_else(|_| load_store_from_disk())
}

fn flush_store_to_disk(store: &Store) -> Result<(), String> {
    let _guard = DISK_WRITE_LOCK.lock().map_err(|_| "disk lock".to_string())?;
    let text = serde_json::to_string_pretty(store).map_err(|e| e.to_string())?;
    write_atomic(&data_path("profiles.json"), &text)
}

pub fn save_store(store: &Store) -> Result<(), String> {
    if let Ok(mut w) = store_lock().write() {
        *w = store.clone();
    }
    flush_store_to_disk(store)
}

pub fn save_store_bg(store: Store) {
    if let Ok(mut w) = store_lock().write() {
        *w = store;
    }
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

pub fn mask_subscription(raw_url: &str) -> String {
    match Url::parse(raw_url) {
        Ok(u) => {
            let host = u.host_str().unwrap_or("");
            let segs: Vec<&str> = u.path().split('/').collect();
            if let Some((token, prefix)) = segs.split_last() {
                let short: String = token.chars().take(4).collect();
                format!("{}{}/{}…", host, prefix.join("/"), short)
            } else {
                raw_url.chars().take(28).collect()
            }
        }
        Err(_) => raw_url.chars().take(28).collect(),
    }
}
