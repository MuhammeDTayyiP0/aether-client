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
    #[serde(default)]
    pub raw_uri: String,
    #[serde(default)]
    pub sub_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Subscription {
    pub url: String,
    #[serde(default)]
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct AccountSession {
    pub server: String,
    pub username: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub email: String,
    pub access_token: String,
    #[serde(default)]
    pub session_id: String,
    #[serde(default)]
    pub mobile_sub_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct SessionItem {
    pub id: String,
    #[serde(default)]
    pub device_id: String,
    #[serde(default)]
    pub device_name: String,
    #[serde(default)]
    pub client: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub last_used_at: String,
    #[serde(default)]
    pub current: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct AuthTrialPlan {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub quota_gb: u64,
    #[serde(default)]
    pub days: u64,
    #[serde(default)]
    pub speed_limit_mbps: u64,
    #[serde(default)]
    pub max_devices: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct AuthConfig {
    #[serde(default)]
    pub registration_mode: String,
    #[serde(default)]
    pub trial_plan: Option<AuthTrialPlan>,
    #[serde(default)]
    pub mirrors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AccountMePayload {
    pub session: AccountSession,
    pub sub_info: SubInfo,
    pub sessions: Vec<SessionItem>,
    pub recovery_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SubInfo {
    #[serde(default)]
    pub upload: u64,
    #[serde(default)]
    pub download: u64,
    #[serde(default)]
    pub total: u64,
    #[serde(default)]
    pub expire: u64,
    #[serde(default)]
    pub speed_limit_mbps: u64,
    #[serde(default)]
    pub warp_mode: String,
    #[serde(default = "default_true")]
    pub warp_enabled: bool,
    #[serde(default)]
    pub server_warp_mode: String,
    #[serde(default)]
    pub notice: String,
    #[serde(default)]
    pub user_name: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub quota_reset: String,
    #[serde(default)]
    pub plan: String,
    #[serde(default)]
    pub devices_used: u32,
    #[serde(default)]
    pub max_devices: u32,
    #[serde(default)]
    pub mirrors: Vec<String>,
}

impl Default for SubInfo {
    fn default() -> Self {
        Self {
            upload: 0,
            download: 0,
            total: 0,
            expire: 0,
            speed_limit_mbps: 0,
            warp_mode: String::new(),
            warp_enabled: true,
            server_warp_mode: String::new(),
            notice: String::new(),
            user_name: String::new(),
            status: String::new(),
            quota_reset: String::new(),
            plan: String::new(),
            devices_used: 0,
            max_devices: 0,
            mirrors: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current: String,
    pub latest: String,
    pub tag: String,
    pub download_url: String,
    pub release_url: String,
    pub asset_name: String,
    pub notes: String,
    pub can_self_update: bool,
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

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExitGeoInfo {
    pub ip: String,
    #[serde(default)]
    pub country: String,
    #[serde(default)]
    pub country_code: String,
    #[serde(default)]
    pub city: String,
    #[serde(default)]
    pub isp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NodePingResult {
    pub profile_id: String,
    pub latency_ms: Option<u64>,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticReport {
    pub tunnel_ok: bool,
    pub exit_geo: Option<ExitGeoInfo>,
    pub latency_ms: u64,
    pub dns_resolver: String,
    pub dns_ok: bool,
    pub ipv6_checked: bool,
    pub ipv6_leak: bool,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct VpnSettings {
    /// "global" | "smart_tr" | "bypass"
    #[serde(default = "default_routing_mode")]
    pub routing_mode: String,
    /// "cloudflare" | "google" | "quad9" | "system" | "custom"
    #[serde(default = "default_dns_preset")]
    pub dns_preset: String,
    #[serde(default)]
    pub custom_dns: String,
    #[serde(default)]
    pub bypass_domains: String,
    #[serde(default)]
    pub bypass_apps: String,
    #[serde(default)]
    pub block_ads: bool,
    #[serde(default)]
    pub ipv6_enabled: bool,
    #[serde(default = "default_tun_mtu")]
    pub tun_mtu: u16,
    #[serde(default)]
    pub autostart: bool,
    #[serde(default)]
    pub auto_connect: bool,
    #[serde(default = "default_true")]
    pub auto_reconnect: bool,
    #[serde(default)]
    pub kill_switch: bool,
    #[serde(default)]
    pub allow_lan: bool,
    #[serde(default = "default_local_port")]
    pub local_port: u16,
    #[serde(default)]
    pub ambient_bg: bool,
    #[serde(default)]
    pub reduce_motion: bool,
    #[serde(default = "default_sub_refresh_hours")]
    pub sub_refresh_hours: u16,
}

fn default_routing_mode() -> String { "global".into() }
fn default_dns_preset() -> String { "cloudflare".into() }
fn default_tun_mtu() -> u16 { 1400 }
fn default_local_port() -> u16 { LOCAL_PORT }
fn default_sub_refresh_hours() -> u16 { 12 }
fn default_true() -> bool { true }
fn default_tun_mode() -> bool { cfg!(target_os = "linux") }

impl Default for VpnSettings {
    fn default() -> Self {
        Self {
            routing_mode: default_routing_mode(),
            dns_preset: default_dns_preset(),
            custom_dns: String::new(),
            bypass_domains: String::new(),
            bypass_apps: String::new(),
            block_ads: false,
            ipv6_enabled: false,
            tun_mtu: default_tun_mtu(),
            autostart: false,
            auto_connect: false,
            auto_reconnect: true,
            kill_switch: false,
            allow_lan: false,
            local_port: default_local_port(),
            ambient_bg: false,
            reduce_motion: false,
            sub_refresh_hours: default_sub_refresh_hours(),
        }
    }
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
    #[serde(default = "default_tun_mode")]
    pub tun_mode: bool,
    #[serde(default = "default_true")]
    pub auto_node: bool,
    #[serde(default)]
    pub selected_id: Option<String>,
    #[serde(default = "default_proto")]
    pub selected_proto: String,
    #[serde(default)]
    pub subscription: Option<Subscription>,
    #[serde(default)]
    pub extra_subscriptions: Vec<Subscription>,
    #[serde(default)]
    pub favorites: Vec<String>,
    #[serde(default)]
    pub sub_info: Option<SubInfo>,
    #[serde(default)]
    pub remote_at: Option<String>,
    #[serde(default)]
    pub network: Option<NetworkInfo>,
    #[serde(default)]
    pub settings: VpnSettings,
    #[serde(default)]
    pub device_id: String,
    #[serde(default)]
    pub mirrors: Vec<String>,
    #[serde(default)]
    pub auth: Option<AccountSession>,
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
            tun_mode: default_tun_mode(),
            auto_node: true,
            selected_id: None,
            selected_proto: default_proto(),
            subscription: None,
            extra_subscriptions: Vec::new(),
            favorites: Vec::new(),
            sub_info: None,
            remote_at: None,
            network: None,
            settings: VpnSettings::default(),
            device_id: String::new(),
            mirrors: Vec::new(),
            auth: None,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_geo: Option<ExitGeoInfo>,
    pub latency_ms: u64,
    pub connected_at: u64,
    pub tun_mode: bool,
    pub tun_armed: bool,
    pub tun_passwordless: bool,
    pub can_install_tun_service: bool,
    #[serde(default)]
    pub kill_switch_active: bool,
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
