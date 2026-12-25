use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const DEFAULT_SERVER: &str = "12bmuminleri.geldesat.com";
pub const LEGACY_SERVERS: &[&str] = &["vpn.geldesat.com"];
pub const SUB_MIRRORS: &[&str] = &["vlist.geldesat.com"];
pub const LOCAL_PORT: u16 = 17890;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileMeta {
    pub proto: String,
    pub net: String,
    pub server: String,
    pub cred: String,
    #[serde(default)]
    pub encrypted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub domain: String,
    pub outbound: Value,
    pub meta: ProfileMeta,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Subscription {
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SubInfo {
    pub upload: u64,
    pub download: u64,
    pub total: u64,
    pub expire: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkInfo {
    pub host: String,
    pub mitm: bool,
    #[serde(default)]
    pub error: String,
    #[serde(default)]
    pub issuer: String,
    #[serde(default)]
    pub pins: Vec<String>,
    #[serde(default)]
    pub leaf: String,
    #[serde(default)]
    pub checked_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Store {
    #[serde(default)]
    pub profiles: Vec<Profile>,
    #[serde(default = "default_locale")]
    pub locale: String,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_mood")]
    pub mood: String,
    #[serde(default)]
    pub tun_mode: bool,
    #[serde(default)]
    pub selected_id: Option<String>,
    #[serde(default = "default_proto")]
    pub selected_proto: String,
    #[serde(default)]
    pub subscription: Option<Subscription>,
    #[serde(default)]
    pub sub_info: Option<SubInfo>,
    #[serde(default)]
    pub remote_at: Option<String>,
    #[serde(default)]
    pub network: Option<NetworkInfo>,
}

fn default_locale() -> String { "tr".into() }
fn default_theme() -> String { "dark".into() }
fn default_mood() -> String { "sage".into() }
fn default_proto() -> String { "auto".into() }

impl Default for Store {
    fn default() -> Self {
        Self {
            profiles: Vec::new(),
            locale: default_locale(),
            theme: default_theme(),
            mood: default_mood(),
            tun_mode: false,
            selected_id: None,
            selected_proto: default_proto(),
            subscription: None,
            sub_info: None,
            remote_at: None,
            network: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UplinkProxy {
    pub server: String,
    pub server_port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemProxyInfo {
    pub supported: bool,
    pub reason: String,
    pub desktop: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusPayload {
    pub running: bool,
    pub active_id: Option<String>,
    pub core_ok: bool,
    pub xray_ok: bool,
    pub platform: String,
    pub desktop_env: String,
    pub system_proxy: SystemProxyInfo,
    pub version: String,
    pub exit_ip: String,
    pub latency_ms: u64,
    pub connected_at: u64,
    pub tun_mode: bool,
    pub tun_armed: bool,
    pub tun_passwordless: bool,
    pub can_install_tun_service: bool,
    pub subscription: String,
    pub network: Option<NetworkInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub connecting_note: Option<String>,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FullStatePayload {
    #[serde(flatten)]
    pub status: StatusPayload,
    pub profiles: Vec<Profile>,
    pub locale: String,
    pub theme: String,
    pub mood: String,
    pub selected_id: Option<String>,
    pub selected_proto: String,
    pub remote_at: Option<String>,
    pub sub_info: Option<SubInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrafficPayload {
    pub up_bps: u64,
    pub down_bps: u64,
    pub total_up: u64,
    pub total_down: u64,
    pub connected_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VlistPayload {
    pub profiles: Vec<Profile>,
    pub remote_at: Option<String>,
    pub network: Option<NetworkInfo>,
    pub sub_info: Option<SubInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserLaunchResult {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub browser: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}
