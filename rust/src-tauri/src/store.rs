use std::fs;
use std::path::{Path, PathBuf};
use url::Url;

use crate::links::migrate_subscription_url;
use crate::models::{Store, DEFAULT_SERVER, LEGACY_SERVERS};

pub fn data_dir() -> PathBuf {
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

pub fn load_store() -> Store {
    let path = data_path("profiles.json");
    let raw = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(_) => return Store::default(),
    };
    let parsed: Store = serde_json::from_str(&raw).unwrap_or_default();
    migrate_store(parsed)
}

pub fn save_store(store: &Store) -> Result<(), String> {
    let text = serde_json::to_string_pretty(store).map_err(|e| e.to_string())?;
    write_atomic(&data_path("profiles.json"), &text)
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
