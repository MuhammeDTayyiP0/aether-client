use chrono::Utc;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::client::WebPkiServerVerifier;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{ClientConfig, DigitallySignedStruct, RootCertStore, SignatureScheme};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::TlsConnector;
use url::Url;
use x509_parser::prelude::FromDer;

use crate::links::{
    is_reality, parse_aether_headers, parse_ip, parse_mirrors_list, parse_sub_userinfo,
    parse_subscription, parse_subscription_meta,
};
use crate::models::{
    AccountMePayload, AccountSession, AuthConfig, AuthTrialPlan, DiagnosticReport, ExitGeoInfo,
    NetworkInfo, NodePingResult, Profile, SessionItem, SubInfo, UplinkProxy, DEFAULT_SERVER,
    LEGACY_SERVERS, SUB_MIRRORS,
};
use crate::store::effective_local_port;

#[derive(Debug, Clone)]
struct CapturedChain {
    authorized: bool,
    error: String,
    issuer: String,
    pins: Vec<String>,
    leaf: String,
}

#[derive(Debug)]
struct ProbingCertVerifier {
    inner: Arc<WebPkiServerVerifier>,
    captured: Arc<Mutex<Option<CapturedChain>>>,
}

impl ServerCertVerifier for ProbingCertVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let check = self
            .inner
            .verify_server_cert(end_entity, intermediates, server_name, ocsp_response, now);
        let (authorized, error) = match check {
            Ok(_) => (true, String::new()),
            Err(e) => (false, e.to_string()),
        };

        let leaf = hex::encode(Sha256::digest(end_entity.as_ref()));
        let mut issuer = String::new();
        if let Ok((_, cert)) = x509_parser::certificate::X509Certificate::from_der(end_entity.as_ref()) {
            issuer = cert
                .issuer()
                .iter_common_name()
                .next()
                .and_then(|a| a.as_str().ok())
                .or_else(|| {
                    cert.issuer()
                        .iter_organization()
                        .next()
                        .and_then(|a| a.as_str().ok())
                })
                .unwrap_or("")
                .to_string();
        }
        let mut pins = Vec::new();
        for (idx, inter) in intermediates.iter().enumerate() {
            let h = hex::encode(Sha256::digest(inter.as_ref()));
            if !pins.contains(&h) {
                pins.push(h);
            }
            if idx == 0 {
                if let Ok((_, ic)) = x509_parser::certificate::X509Certificate::from_der(inter.as_ref()) {
                    if let Some(cn) = ic
                        .subject()
                        .iter_common_name()
                        .next()
                        .and_then(|a| a.as_str().ok())
                        .or_else(|| {
                            ic.subject()
                                .iter_organization()
                                .next()
                                .and_then(|a| a.as_str().ok())
                        })
                    {
                        if !cn.is_empty() {
                            issuer = cn.to_string();
                        }
                    }
                }
            }
        }

        if let Ok(mut guard) = self.captured.lock() {
            *guard = Some(CapturedChain {
                authorized,
                error,
                issuer,
                pins,
                leaf,
            });
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.inner.verify_tls12_signature(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.inner.verify_tls13_signature(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.inner.supported_verify_schemes()
    }
}

static CRYPTO_PROVIDER: OnceLock<Arc<rustls::crypto::CryptoProvider>> = OnceLock::new();
static ROOT_STORE: OnceLock<Arc<RootCertStore>> = OnceLock::new();
static WEBPKI_VERIFIER: OnceLock<Arc<WebPkiServerVerifier>> = OnceLock::new();
static NET_PROBE_CACHE: OnceLock<Mutex<HashMap<String, (Instant, NetworkInfo)>>> = OnceLock::new();

#[allow(deprecated)]
fn crypto_provider() -> Arc<rustls::crypto::CryptoProvider> {
    CRYPTO_PROVIDER
        .get_or_init(|| Arc::new(rustls::crypto::ring::default_provider()))
        .clone()
}

fn cached_root_store() -> Arc<RootCertStore> {
    ROOT_STORE
        .get_or_init(|| {
            // IMPORTANT: Use Mozilla WebPKI roots ONLY (exclude OS native certs) so corporate/MEB
            // root CAs installed in the system trust store are reliably detected as SSL MITM.
            let mut store = RootCertStore::empty();
            store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
            Arc::new(store)
        })
        .clone()
}

fn cached_webpki_verifier() -> Result<Arc<WebPkiServerVerifier>, String> {
    if let Some(v) = WEBPKI_VERIFIER.get() {
        return Ok(v.clone());
    }
    let v = WebPkiServerVerifier::builder_with_provider(cached_root_store(), crypto_provider())
        .build()
        .map_err(|e| format!("tls verifier: {e}"))?;
    let _ = WEBPKI_VERIFIER.set(v.clone());
    Ok(v)
}

pub fn warm_tls_cache() {
    let _ = cached_webpki_verifier();
}

async fn connect_raw_or_proxy(
    host: &str,
    port: u16,
    uplink: Option<&UplinkProxy>,
) -> Result<TcpStream, String> {
    if let Some(up) = uplink {
        let mut s = timeout(
            Duration::from_secs(7),
            TcpStream::connect((up.server.as_str(), up.server_port)),
        )
        .await
        .map_err(|_| "kurum proxy'si zaman asimi".to_string())?
        .map_err(|e| format!("kurum proxy hatasi: {e}"))?;

        let authority = if host.contains(':') && !host.starts_with('[') {
            format!("[{host}]:{port}")
        } else {
            format!("{host}:{port}")
        };
        let req = format!(
            "CONNECT {authority} HTTP/1.1\r\nHost: {authority}\r\nConnection: keep-alive\r\n\r\n"
        );
        s.write_all(req.as_bytes())
            .await
            .map_err(|e| format!("CONNECT yazilamadi: {e}"))?;
        let buf = timeout(Duration::from_secs(6), async {
            let mut buf = Vec::with_capacity(512);
            let mut b = [0u8; 1];
            loop {
                let n = s
                    .read(&mut b)
                    .await
                    .map_err(|e| format!("CONNECT okunamadi: {e}"))?;
                if n == 0 {
                    return Err("kurum proxy baglantiyi kapatti".to_string());
                }
                buf.push(b[0]);
                if buf.ends_with(b"\r\n\r\n") || buf.len() > 4096 {
                    break;
                }
            }
            Ok::<Vec<u8>, String>(buf)
        })
        .await
        .map_err(|_| "kurum proxy yanit zaman asimi".to_string())??;
        let header = String::from_utf8_lossy(&buf);
        let first = header.lines().next().unwrap_or("");
        if !first.contains(" 200") {
            return Err(format!("kurum proxy'si reddetti ({first})"));
        }
        Ok(s)
    } else {
        timeout(Duration::from_secs(7), TcpStream::connect((host, port)))
            .await
            .map_err(|_| "baglanti zaman asimi".to_string())?
            .map_err(|e| e.to_string())
    }
}

async fn open_probing_tls(
    host: &str,
    servername: &str,
    port: u16,
    uplink: Option<&UplinkProxy>,
) -> Result<(tokio_rustls::client::TlsStream<TcpStream>, Option<CapturedChain>), String> {
    let tcp = connect_raw_or_proxy(host, port, uplink).await?;
    let provider = crypto_provider();
    let inner = cached_webpki_verifier()?;
    let captured = Arc::new(Mutex::new(None));
    let verifier = Arc::new(ProbingCertVerifier {
        inner,
        captured: captured.clone(),
    });
    let mut cfg = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("tls versions: {e}"))?
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_no_client_auth();
    cfg.alpn_protocols = vec![b"http/1.1".to_vec()];

    let sni = ServerName::try_from(servername.to_string())
        .map_err(|_| format!("gecersiz SNI: {servername}"))?;
    let connector = TlsConnector::from(Arc::new(cfg));
    let tls = timeout(Duration::from_secs(7), connector.connect(sni, tcp))
        .await
        .map_err(|_| "TLS zaman asimi".to_string())?
        .map_err(|e| format!("TLS hatasi: {e}"))?;
    let cap = captured.lock().ok().and_then(|g| g.clone());
    Ok((tls, cap))
}

async fn open_verified_tls(
    host: &str,
    servername: &str,
    port: u16,
    uplink: Option<&UplinkProxy>,
) -> Result<tokio_rustls::client::TlsStream<TcpStream>, String> {
    let tcp = connect_raw_or_proxy(host, port, uplink).await?;
    let provider = crypto_provider();
    let mut cfg = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("tls versions: {e}"))?
        .with_root_certificates(cached_root_store())
        .with_no_client_auth();
    cfg.alpn_protocols = vec![b"http/1.1".to_vec()];

    let sni = ServerName::try_from(servername.to_string())
        .map_err(|_| format!("gecersiz SNI: {servername}"))?;
    let connector = TlsConnector::from(Arc::new(cfg));
    timeout(Duration::from_secs(7), connector.connect(sni, tcp))
        .await
        .map_err(|_| "TLS zaman asimi".to_string())?
        .map_err(|e| format!("TLS hatasi: {e}"))
}

fn chain_to_network_info(host: &str, cap: CapturedChain) -> NetworkInfo {
    NetworkInfo {
        host: host.to_string(),
        mitm: !cap.authorized,
        error: if cap.authorized { String::new() } else { cap.error },
        issuer: cap.issuer,
        pins: if cap.authorized { Vec::new() } else { cap.pins },
        leaf: if cap.authorized { String::new() } else { cap.leaf },
        checked_at: Utc::now().to_rfc3339(),
    }
}

pub async fn probe_network(
    host: &str,
    servername: &str,
    port: u16,
    uplink: Option<&UplinkProxy>,
) -> Option<NetworkInfo> {
    let sni = if servername.is_empty() { host } else { servername };
    let key = format!(
        "{host}|{sni}|{port}|{}",
        uplink
            .map(|u| format!("{}:{}", u.server, u.server_port))
            .unwrap_or_default()
    );
    let cache = NET_PROBE_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some((at, info)) = guard.get(&key) {
            if at.elapsed() < Duration::from_secs(30) {
                return Some(info.clone());
            }
        }
    }
    let (_, cap) = open_probing_tls(host, sni, port, uplink).await.ok()?;
    let info = cap.map(|c| chain_to_network_info(sni, c))?;
    if let Ok(mut guard) = cache.lock() {
        if guard.len() > 16 {
            guard.clear();
        }
        guard.insert(key, (Instant::now(), info.clone()));
    }
    Some(info)
}

fn decode_chunked(body: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < body.len() {
        let Some(pos) = body[i..].windows(2).position(|w| w == b"\r\n") else {
            break;
        };
        let Some(line_end) = i.checked_add(pos) else {
            break;
        };
        let size_str = String::from_utf8_lossy(&body[i..line_end]);
        let size_hex = size_str.split(';').next().unwrap_or("").trim();
        let Ok(len) = usize::from_str_radix(size_hex, 16) else {
            break;
        };
        let Some(data_start) = line_end.checked_add(2) else {
            break;
        };
        if len == 0 {
            break;
        }
        let Some(data_end) = data_start.checked_add(len) else {
            break;
        };
        if data_end > body.len() {
            break;
        }
        out.extend_from_slice(&body[data_start..data_end]);
        i = match data_end.checked_add(2) {
            Some(next) => next,
            None => break,
        };
    }
    out
}

async fn read_http_response<R: AsyncRead + Unpin>(
    stream: &mut R,
    max_bytes: usize,
    max_wait: Duration,
    is_head: bool,
) -> Result<Vec<u8>, String> {
    timeout(max_wait, async {
        let mut raw = Vec::with_capacity(4096);
        let mut chunk = [0u8; 8192];
        let mut header_end: Option<usize> = None;
        let mut content_len: Option<usize> = None;
        let mut is_chunked = false;

        loop {
            let n = stream
                .read(&mut chunk)
                .await
                .map_err(|e| format!("yanit okunamadi: {e}"))?;
            if n == 0 {
                break;
            }
            if raw.len().saturating_add(n) > max_bytes {
                return Err("yanit cok buyuk".into());
            }
            raw.extend_from_slice(&chunk[..n]);

            if header_end.is_none() {
                if let Some(sep) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                    let end = sep + 4;
                    header_end = Some(end);
                    if is_head {
                        raw.truncate(end);
                        break;
                    }
                    let head_str = String::from_utf8_lossy(&raw[..sep]);
                    for line in head_str.lines().skip(1) {
                        if let Some((k, v)) = line.split_once(':') {
                            let kl = k.trim().to_ascii_lowercase();
                            if kl == "content-length" {
                                content_len = v.trim().parse::<usize>().ok();
                            } else if kl == "transfer-encoding"
                                && v.to_ascii_lowercase().contains("chunked")
                            {
                                is_chunked = true;
                            }
                        }
                    }
                }
            }

            if let Some(end) = header_end {
                let body_so_far = &raw[end..];
                if let Some(cl) = content_len {
                    if body_so_far.len() >= cl {
                        raw.truncate(end + cl);
                        break;
                    }
                } else if is_chunked
                    && (body_so_far == b"0\r\n\r\n"
                        || body_so_far.ends_with(b"\r\n0\r\n\r\n"))
                {
                    break;
                }
            }
        }
        Ok::<Vec<u8>, String>(raw)
    })
    .await
    .map_err(|_| "zaman asimi".to_string())?
}

#[derive(Debug, Clone, Default)]
pub struct DeviceHeaders {
    pub device_id: String,
    pub device_name: String,
    pub client: String,
}

impl DeviceHeaders {
    fn to_pairs(&self) -> Vec<(String, String)> {
        let mut out = Vec::with_capacity(3);
        let clean = |s: &str| s.replace(['\r', '\n'], "").trim().to_string();
        let id = clean(&self.device_id);
        if !id.is_empty() {
            out.push(("X-Aether-Device-Id".into(), id));
        }
        let name = clean(&self.device_name);
        if !name.is_empty() {
            out.push(("X-Aether-Device-Name".into(), name));
        }
        let client = clean(&self.client);
        if !client.is_empty() {
            out.push(("X-Aether-Client".into(), client));
        }
        out
    }
}

struct RawHttpResponse {
    status_code: u16,
    body: String,
    headers: HashMap<String, String>,
    network: Option<NetworkInfo>,
}

async fn send_https_request(
    method: &str,
    url_str: &str,
    body_opt: Option<&str>,
    extra_headers: &[(String, String)],
    uplink: Option<&UplinkProxy>,
    via_local_vpn: bool,
    skip_network_record: bool,
    version: &str,
) -> Result<RawHttpResponse, String> {
    let is_head = method.eq_ignore_ascii_case("HEAD");
    let allow_redirect = method.eq_ignore_ascii_case("GET") || is_head;
    let mut current = url_str.to_string();
    for _hop in 0..=5 {
        let u = Url::parse(&current).map_err(|e| e.to_string())?;
        if u.scheme() != "https" {
            return Err("abonelik linki https:// olmali".into());
        }
        let host = u
            .host_str()
            .ok_or_else(|| "host eksik".to_string())?
            .to_string();
        let port = u.port().unwrap_or(443);
        let path_q = match u.query() {
            Some(q) => format!("{}?{q}", u.path()),
            None => u.path().to_string(),
        };
        let host_hdr = match u.port() {
            Some(p) => format!("{host}:{p}"),
            None => host.clone(),
        };

        let (mut tls, cap) = if via_local_vpn {
            // Inside the VPN tunnel there is no local SSL MITM — enforce full WebPKI verification.
            (open_verified_tls(&host, &host, port, uplink).await?, None)
        } else {
            open_probing_tls(&host, &host, port, uplink).await?
        };
        let mut req = format!(
            "{method} {path_q} HTTP/1.1\r\nHost: {host_hdr}\r\nUser-Agent: AetherClient/{version}\r\nAccept: application/json, text/plain, */*\r\n"
        );
        for (k, v) in extra_headers {
            if !k.is_empty() && !v.is_empty() {
                req.push_str(&format!("{k}: {v}\r\n"));
            }
        }
        if let Some(body) = body_opt {
            req.push_str("Content-Type: application/json\r\n");
            req.push_str(&format!("Content-Length: {}\r\n", body.len()));
        }
        req.push_str("Connection: close\r\n\r\n");
        if let Some(body) = body_opt {
            req.push_str(body);
        }
        tls.write_all(req.as_bytes())
            .await
            .map_err(|e| format!("istek yazilamadi: {e}"))?;

        let raw = read_http_response(&mut tls, 2_500_000, Duration::from_secs(12), is_head).await?;

        let Some(sep) = raw.windows(4).position(|w| w == b"\r\n\r\n") else {
            return Err("gecersiz HTTP yaniti".into());
        };
        let head_str = String::from_utf8_lossy(&raw[..sep]);
        let mut lines = head_str.lines();
        let status_line = lines.next().unwrap_or("");
        let status_code: u16 = status_line
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let mut headers = HashMap::new();
        for line in lines {
            if let Some((k, v)) = line.split_once(':') {
                headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
            }
        }

        if allow_redirect && (300..400).contains(&status_code) {
            if let Some(loc) = headers.get("location") {
                current = u.join(loc).map_err(|e| e.to_string())?.to_string();
                continue;
            }
        }

        let body = if is_head {
            String::new()
        } else {
            let body_raw = &raw[sep + 4..];
            let body_bytes = if headers
                .get("transfer-encoding")
                .map(|v| v.to_ascii_lowercase().contains("chunked"))
                .unwrap_or(false)
            {
                decode_chunked(body_raw)
            } else {
                body_raw.to_vec()
            };
            String::from_utf8_lossy(&body_bytes).to_string()
        };
        let network = if !skip_network_record {
            cap.map(|c| chain_to_network_info(&host, c))
        } else {
            None
        };
        return Ok(RawHttpResponse {
            status_code,
            body,
            headers,
            network,
        });
    }
    Err("cok fazla yonlendirme".into())
}

pub fn subscription_candidates(
    raw_url: &str,
    extra_mirrors: &[String],
    include_format_json: bool,
) -> Result<Vec<String>, String> {
    let mut primary = Url::parse(raw_url).map_err(|e| e.to_string())?;
    if include_format_json {
        let pairs: Vec<(String, String)> = primary
            .query_pairs()
            .filter(|(k, _)| k != "format")
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect();
        let mut qp = primary.query_pairs_mut();
        qp.clear();
        for (k, v) in pairs {
            qp.append_pair(&k, &v);
        }
        qp.append_pair("format", "json");
    }
    let mut list = vec![primary.to_string()];
    let host = primary.host_str().unwrap_or("").to_ascii_lowercase();
    let is_own = host == DEFAULT_SERVER.to_ascii_lowercase()
        || LEGACY_SERVERS
            .iter()
            .any(|l| l.eq_ignore_ascii_case(&host));

    let mut mirror_hosts: Vec<String> = Vec::new();
    if is_own {
        for m in SUB_MIRRORS {
            let ml = m.to_ascii_lowercase();
            if ml != host && !mirror_hosts.contains(&ml) {
                mirror_hosts.push(ml);
            }
        }
    }
    for m in parse_mirrors_list(extra_mirrors) {
        if m != host && !mirror_hosts.contains(&m) {
            mirror_hosts.push(m);
        }
    }
    for mirror in mirror_hosts {
        let mut m = primary.clone();
        if m.set_host(Some(&mirror)).is_ok() {
            let s = m.to_string();
            if !list.contains(&s) {
                list.push(s);
            }
        }
    }
    Ok(list)
}

pub fn extract_sub_info(headers: &HashMap<String, String>, body: &str) -> Option<SubInfo> {
    let mut info = SubInfo::default();
    let mut has_any = false;
    let mut has_userinfo_hdr = false;

    if let Some((_, h)) = headers
        .iter()
        .find(|(k, _)| k.trim().eq_ignore_ascii_case("subscription-userinfo"))
    {
        if let Some(ui) = parse_sub_userinfo(h) {
            info.upload = ui.upload;
            info.download = ui.download;
            info.total = ui.total;
            info.expire = ui.expire;
            has_any = true;
            has_userinfo_hdr = true;
        }
    }

    if let Some(jm) = parse_subscription_meta(body) {
        if !has_userinfo_hdr {
            info.upload = jm.upload;
            info.download = jm.download;
            info.total = jm.total;
            info.expire = jm.expire;
        }
        if jm.speed_limit_mbps > 0 {
            info.speed_limit_mbps = jm.speed_limit_mbps;
        }
        if !jm.warp_mode.is_empty() {
            info.warp_mode = jm.warp_mode;
        }
        if !jm.notice.is_empty() {
            info.notice = jm.notice;
        }
        if !jm.user_name.is_empty() {
            info.user_name = jm.user_name;
        }
        if !jm.status.is_empty() {
            info.status = jm.status;
        }
        if !jm.quota_reset.is_empty() {
            info.quota_reset = jm.quota_reset;
        }
        if !jm.plan.is_empty() {
            info.plan = jm.plan;
        }
        if jm.devices_used > 0 || jm.max_devices > 0 {
            info.devices_used = jm.devices_used;
            info.max_devices = jm.max_devices;
        }
        if !jm.mirrors.is_empty() {
            info.mirrors = jm.mirrors;
        }
        has_any = true;
    }

    let has_aether_hdr = headers.keys().any(|k| {
        let low = k.trim().to_ascii_lowercase();
        matches!(
            low.as_str(),
            "x-aether-speedlimit"
                | "x-aether-warp"
                | "x-aether-warp-server"
                | "x-aether-warp-user"
                | "x-aether-user"
                | "x-aether-notice"
                | "x-aether-status"
                | "x-aether-quota-reset"
                | "x-aether-quotareset"
                | "x-aether-plan"
                | "x-aether-devices"
                | "x-aether-mirrors"
        )
    });
    if has_aether_hdr {
        parse_aether_headers(headers, &mut info);
        has_any = true;
    }

    if has_any || info != SubInfo::default() {
        Some(info)
    } else {
        None
    }
}

pub struct PullSubError {
    pub message: String,
    pub sub_info: Option<SubInfo>,
    pub network: Option<NetworkInfo>,
    pub unauthorized: bool,
}

fn extract_error_msg(status_code: u16, body: &str) -> String {
    let trimmed = body.trim();
    if trimmed.starts_with('{') {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(trimmed) {
            if let Some(msg) = v.get("error").or_else(|| v.get("message")).and_then(|s| s.as_str()) {
                let clean = msg.trim();
                if !clean.is_empty() {
                    return clean.chars().take(180).collect();
                }
            }
        }
    }
    let msg: String = trimmed.chars().take(160).collect();
    if msg.is_empty() {
        format!("HTTP {status_code}")
    } else {
        msg
    }
}

pub async fn pull_remote_subscription(
    sub_url: &str,
    extra_mirrors: &[String],
    dev_headers: &DeviceHeaders,
    uplink: Option<&UplinkProxy>,
    via_local_vpn: bool,
    skip_network_record: bool,
    version: &str,
) -> Result<(Vec<Profile>, Option<SubInfo>, Option<NetworkInfo>), PullSubError> {
    let candidates = subscription_candidates(sub_url, extra_mirrors, true).map_err(|e| PullSubError {
        message: e,
        sub_info: None,
        network: None,
        unauthorized: false,
    })?;
    let hdr_pairs = dev_headers.to_pairs();
    let mut last_err = "abonelik alinamadi".to_string();
    for cand in candidates {
        match send_https_request(
            "GET",
            &cand,
            None,
            &hdr_pairs,
            uplink,
            via_local_vpn,
            skip_network_record,
            version,
        )
        .await
        {
            Ok(res) if res.status_code == 200 => {
                let profiles = parse_subscription(&res.body).map_err(|e| PullSubError {
                    message: e,
                    sub_info: extract_sub_info(&res.headers, &res.body),
                    network: res.network.clone(),
                    unauthorized: false,
                })?;
                let sub_info = extract_sub_info(&res.headers, &res.body);
                return Ok((profiles, sub_info, res.network));
            }
            Ok(res) if res.status_code == 403 => {
                let sub_info = extract_sub_info(&res.headers, &res.body);
                let message = extract_error_msg(res.status_code, &res.body);
                return Err(PullSubError {
                    message,
                    sub_info,
                    network: res.network,
                    unauthorized: false,
                });
            }
            Ok(res) if res.status_code == 404 => {
                return Err(PullSubError {
                    message: extract_error_msg(res.status_code, &res.body),
                    sub_info: None,
                    network: res.network,
                    unauthorized: false,
                });
            }
            Ok(res) => {
                last_err = extract_error_msg(res.status_code, &res.body);
            }
            Err(e) => last_err = e,
        }
    }
    Err(PullSubError {
        message: last_err,
        sub_info: None,
        network: None,
        unauthorized: false,
    })
}

pub async fn head_subscription_meta(
    sub_url: &str,
    extra_mirrors: &[String],
    dev_headers: &DeviceHeaders,
    uplink: Option<&UplinkProxy>,
    via_local_vpn: bool,
    version: &str,
) -> Option<SubInfo> {
    let candidates = subscription_candidates(sub_url, extra_mirrors, false).ok()?;
    let hdr_pairs = dev_headers.to_pairs();
    for cand in candidates {
        if let Ok(res) = send_https_request(
            "HEAD",
            &cand,
            None,
            &hdr_pairs,
            uplink,
            via_local_vpn,
            true,
            version,
        )
        .await
        {
            if res.status_code == 200 || res.status_code == 403 {
                if let Some(info) = extract_sub_info(&res.headers, "") {
                    return Some(info);
                }
            }
            if res.status_code == 404 {
                return None;
            }
        }
    }
    None
}

pub async fn post_redeem_coupon(
    url_str: &str,
    extra_mirrors: &[String],
    body_json: &str,
    dev_headers: &DeviceHeaders,
    uplink: Option<&UplinkProxy>,
    via_local_vpn: bool,
    version: &str,
) -> Result<serde_json::Value, String> {
    let candidates = subscription_candidates(url_str, extra_mirrors, false)?;
    let hdr_pairs = dev_headers.to_pairs();
    let mut last_err = "Kupon uygulanamadı".to_string();
    for cand in candidates {
        match send_https_request(
            "POST",
            &cand,
            Some(body_json),
            &hdr_pairs,
            uplink,
            via_local_vpn,
            true,
            version,
        )
        .await
        {
            Ok(res) if (200..300).contains(&res.status_code) => {
                let parsed: serde_json::Value = serde_json::from_str(&res.body)
                    .unwrap_or_else(|_| serde_json::json!({ "ok": true }));
                return Ok(parsed);
            }
            Ok(res) if (400..500).contains(&res.status_code) => {
                return Err(extract_error_msg(res.status_code, &res.body));
            }
            Ok(res) => {
                last_err = extract_error_msg(res.status_code, &res.body);
            }
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}

pub fn normalize_server_host(raw: &str) -> String {
    let mut s = raw.trim().to_ascii_lowercase();
    for pref in ["https://", "http://"] {
        if let Some(rest) = s.strip_prefix(pref) {
            s = rest.to_string();
        }
    }
    if let Some((host, _)) = s.split_once('/') {
        s = host.to_string();
    }
    s = s.trim().trim_end_matches('/').to_string();
    if s.is_empty()
        || LEGACY_SERVERS
            .iter()
            .any(|l| l.eq_ignore_ascii_case(&s))
    {
        DEFAULT_SERVER.to_string()
    } else {
        s
    }
}

fn parse_expiry_ts(date_str: &str) -> u64 {
    let trimmed = date_str.trim();
    if trimmed.is_empty() {
        return 0;
    }
    chrono::DateTime::parse_from_rfc3339(&format!("{trimmed}T23:59:59+03:00"))
        .map(|dt| dt.timestamp().max(0) as u64)
        .unwrap_or(0)
}

pub fn parse_account_json_sub_info(v: &serde_json::Value) -> SubInfo {
    let a = v.get("account").unwrap_or(v);
    let quota_gb = a.get("quotaGb").and_then(|x| x.as_f64()).unwrap_or(0.0).max(0.0);
    let used_bytes = a.get("usedBytes").and_then(|x| x.as_u64()).unwrap_or(0);
    let up_bytes = a.get("upBytes").and_then(|x| x.as_u64()).unwrap_or(0);
    let down_bytes = a
        .get("downBytes")
        .and_then(|x| x.as_u64())
        .unwrap_or_else(|| used_bytes.saturating_sub(up_bytes));
    let expire = a
        .get("expiry")
        .and_then(|x| x.as_str())
        .map(parse_expiry_ts)
        .unwrap_or(0);
    let speed_limit_mbps = a
        .get("speedLimitMbps")
        .and_then(|x| x.as_f64())
        .map(|f| f.max(0.0).round() as u64)
        .unwrap_or(0);
    let mirrors = a
        .get("mirrors")
        .and_then(|x| x.as_array())
        .map(|arr| {
            let list: Vec<String> = arr
                .iter()
                .filter_map(|i| i.as_str().map(|s| s.to_string()))
                .collect();
            parse_mirrors_list(&list)
        })
        .unwrap_or_default();
    SubInfo {
        upload: up_bytes,
        download: down_bytes,
        total: (quota_gb * 1_073_741_824.0).round() as u64,
        expire,
        speed_limit_mbps,
        warp_mode: a
            .get("warpMode")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim()
            .to_string(),
        warp_enabled: a
            .get("warpEnabled")
            .and_then(|x| x.as_bool())
            .unwrap_or(true),
        server_warp_mode: a
            .get("serverWarpMode")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim()
            .to_string(),
        notice: a
            .get("notice")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim()
            .to_string(),
        user_name: a
            .get("name")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim()
            .to_string(),
        status: a
            .get("status")
            .and_then(|x| x.as_str())
            .unwrap_or("active")
            .trim()
            .to_string(),
        quota_reset: a
            .get("quotaReset")
            .and_then(|x| x.as_str())
            .unwrap_or("none")
            .trim()
            .to_string(),
        plan: a
            .get("plan")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim()
            .to_string(),
        devices_used: a.get("devicesUsed").and_then(|x| x.as_u64()).unwrap_or(0) as u32,
        max_devices: a.get("maxDevices").and_then(|x| x.as_u64()).unwrap_or(0) as u32,
        mirrors,
    }
}

pub fn parse_sessions_json(v: &serde_json::Value) -> Vec<SessionItem> {
    v.get("sessions")
        .and_then(|x| x.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    let id = item.get("id")?.as_str()?.trim().to_string();
                    if id.is_empty() {
                        return None;
                    }
                    Some(SessionItem {
                        id,
                        device_id: item
                            .get("deviceId")
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string(),
                        device_name: item
                            .get("deviceName")
                            .and_then(|x| x.as_str())
                            .unwrap_or("Cihaz")
                            .to_string(),
                        client: item
                            .get("client")
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string(),
                        created_at: item
                            .get("createdAt")
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string(),
                        last_used_at: item
                            .get("lastUsedAt")
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string(),
                        current: item
                            .get("current")
                            .and_then(|x| x.as_bool())
                            .unwrap_or(false),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn parse_account_me_payload(
    server: &str,
    fallback_token: &str,
    v: &serde_json::Value,
) -> AccountMePayload {
    let a = v.get("account").unwrap_or(v);
    let access_token = v
        .get("accessToken")
        .and_then(|x| x.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(fallback_token)
        .to_string();
    let session = AccountSession {
        server: normalize_server_host(server),
        username: a
            .get("username")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim()
            .to_string(),
        name: a
            .get("name")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim()
            .to_string(),
        email: a
            .get("email")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim()
            .to_string(),
        access_token,
        session_id: v
            .get("sessionId")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim()
            .to_string(),
        mobile_sub_url: v
            .get("subUrl")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim()
            .to_string(),
    };
    let recovery_code = v
        .get("recoveryCode")
        .and_then(|x| x.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    AccountMePayload {
        session,
        sub_info: parse_account_json_sub_info(v),
        sessions: parse_sessions_json(v),
        recovery_code,
    }
}

pub async fn fetch_auth_config(
    server: &str,
    extra_mirrors: &[String],
    uplink: Option<&UplinkProxy>,
    via_local_vpn: bool,
    version: &str,
) -> Result<AuthConfig, String> {
    let host = normalize_server_host(server);
    let url = format!("https://{host}/api/auth/config");
    let candidates = subscription_candidates(&url, extra_mirrors, false)?;
    let mut last_err = "Sunucu yapılandırması alınamadı".to_string();
    for cand in candidates {
        match send_https_request(
            "GET",
            &cand,
            None,
            &[],
            uplink,
            via_local_vpn,
            true,
            version,
        )
        .await
        {
            Ok(res) if res.status_code == 200 => {
                let v: serde_json::Value =
                    serde_json::from_str(&res.body).map_err(|e| e.to_string())?;
                let trial_plan = v.get("trialPlan").and_then(|tp| {
                    if tp.is_null() {
                        return None;
                    }
                    Some(AuthTrialPlan {
                        id: tp.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                        name: tp
                            .get("name")
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string(),
                        quota_gb: tp.get("quotaGb").and_then(|x| x.as_u64()).unwrap_or(0),
                        days: tp.get("days").and_then(|x| x.as_u64()).unwrap_or(0),
                        speed_limit_mbps: tp
                            .get("speedLimitMbps")
                            .and_then(|x| x.as_u64())
                            .unwrap_or(0),
                        max_devices: tp
                            .get("maxDevices")
                            .and_then(|x| x.as_u64())
                            .unwrap_or(0) as u32,
                    })
                });
                let mirrors = v
                    .get("mirrors")
                    .and_then(|x| x.as_array())
                    .map(|arr| {
                        let list: Vec<String> = arr
                            .iter()
                            .filter_map(|i| i.as_str().map(|s| s.to_string()))
                            .collect();
                        parse_mirrors_list(&list)
                    })
                    .unwrap_or_default();
                return Ok(AuthConfig {
                    registration_mode: v
                        .get("registrationMode")
                        .and_then(|x| x.as_str())
                        .unwrap_or("invite")
                        .to_string(),
                    trial_plan,
                    mirrors,
                });
            }
            Ok(res) => last_err = extract_error_msg(res.status_code, &res.body),
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}

pub async fn post_auth_endpoint(
    server: &str,
    path: &str,
    body_json: &str,
    extra_mirrors: &[String],
    dev_headers: &DeviceHeaders,
    uplink: Option<&UplinkProxy>,
    via_local_vpn: bool,
    version: &str,
) -> Result<serde_json::Value, String> {
    let host = normalize_server_host(server);
    let url = format!("https://{host}{path}");
    let candidates = subscription_candidates(&url, extra_mirrors, false)?;
    let hdr_pairs = dev_headers.to_pairs();
    let mut last_err = "Sunucuya bağlanılamadı".to_string();
    for cand in candidates {
        match send_https_request(
            "POST",
            &cand,
            Some(body_json),
            &hdr_pairs,
            uplink,
            via_local_vpn,
            true,
            version,
        )
        .await
        {
            Ok(res) if (200..300).contains(&res.status_code) => {
                let parsed: serde_json::Value =
                    serde_json::from_str(&res.body).map_err(|e| e.to_string())?;
                return Ok(parsed);
            }
            Ok(res) if (400..500).contains(&res.status_code) => {
                return Err(extract_error_msg(res.status_code, &res.body));
            }
            Ok(res) => last_err = extract_error_msg(res.status_code, &res.body),
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}

#[allow(clippy::too_many_arguments)]
pub async fn account_api_request(
    method: &str,
    server: &str,
    path: &str,
    access_token: &str,
    body_json: Option<&str>,
    extra_mirrors: &[String],
    dev_headers: &DeviceHeaders,
    uplink: Option<&UplinkProxy>,
    via_local_vpn: bool,
    version: &str,
) -> Result<serde_json::Value, (u16, String)> {
    let host = normalize_server_host(server);
    let url = format!("https://{host}{path}");
    let candidates =
        subscription_candidates(&url, extra_mirrors, false).map_err(|e| (0u16, e))?;
    let mut hdr_pairs = dev_headers.to_pairs();
    hdr_pairs.push(("Authorization".into(), format!("Bearer {}", access_token.trim())));
    let mut last_err = "Hesap sunucusuna erişilemedi".to_string();
    for cand in candidates {
        match send_https_request(
            method,
            &cand,
            body_json,
            &hdr_pairs,
            uplink,
            via_local_vpn,
            true,
            version,
        )
        .await
        {
            Ok(res) if (200..300).contains(&res.status_code) => {
                let parsed: serde_json::Value = serde_json::from_str(&res.body)
                    .unwrap_or_else(|_| serde_json::json!({ "success": true }));
                return Ok(parsed);
            }
            Ok(res) if (400..500).contains(&res.status_code) => {
                return Err((res.status_code, extract_error_msg(res.status_code, &res.body)));
            }
            Ok(res) => last_err = extract_error_msg(res.status_code, &res.body),
            Err(e) => last_err = e,
        }
    }
    Err((0, last_err))
}

#[allow(clippy::too_many_arguments)]
pub async fn pull_account_nodes(
    auth: &AccountSession,
    extra_mirrors: &[String],
    dev_headers: &DeviceHeaders,
    uplink: Option<&UplinkProxy>,
    via_local_vpn: bool,
    skip_network_record: bool,
    version: &str,
) -> Result<(Vec<Profile>, Option<SubInfo>, Option<NetworkInfo>), PullSubError> {
    let host = normalize_server_host(&auth.server);
    let url = format!("https://{host}/api/account/nodes");
    let candidates =
        subscription_candidates(&url, extra_mirrors, true).map_err(|e| PullSubError {
            message: e,
            sub_info: None,
            network: None,
            unauthorized: false,
        })?;
    let mut hdr_pairs = dev_headers.to_pairs();
    hdr_pairs.push((
        "Authorization".into(),
        format!("Bearer {}", auth.access_token.trim()),
    ));
    let mut last_err = "Sunucu listesi alınamadı".to_string();
    for cand in candidates {
        match send_https_request(
            "GET",
            &cand,
            None,
            &hdr_pairs,
            uplink,
            via_local_vpn,
            skip_network_record,
            version,
        )
        .await
        {
            Ok(res) if res.status_code == 200 => {
                let profiles = parse_subscription(&res.body).map_err(|e| PullSubError {
                    message: e,
                    sub_info: extract_sub_info(&res.headers, &res.body),
                    network: res.network.clone(),
                    unauthorized: false,
                })?;
                let sub_info = extract_sub_info(&res.headers, &res.body);
                return Ok((profiles, sub_info, res.network));
            }
            Ok(res) if res.status_code == 401 => {
                return Err(PullSubError {
                    message: extract_error_msg(res.status_code, &res.body),
                    sub_info: None,
                    network: res.network,
                    unauthorized: true,
                });
            }
            Ok(res) if res.status_code == 403 => {
                let sub_info = extract_sub_info(&res.headers, &res.body);
                return Err(PullSubError {
                    message: extract_error_msg(res.status_code, &res.body),
                    sub_info,
                    network: res.network,
                    unauthorized: false,
                });
            }
            Ok(res) => last_err = extract_error_msg(res.status_code, &res.body),
            Err(e) => last_err = e,
        }
    }
    Err(PullSubError {
        message: last_err,
        sub_info: None,
        network: None,
        unauthorized: false,
    })
}

pub async fn head_account_meta(
    auth: &AccountSession,
    extra_mirrors: &[String],
    dev_headers: &DeviceHeaders,
    uplink: Option<&UplinkProxy>,
    via_local_vpn: bool,
    version: &str,
) -> Result<Option<SubInfo>, u16> {
    let host = normalize_server_host(&auth.server);
    let url = format!("https://{host}/api/account/nodes");
    let Ok(candidates) = subscription_candidates(&url, extra_mirrors, false) else {
        return Ok(None);
    };
    let mut hdr_pairs = dev_headers.to_pairs();
    hdr_pairs.push((
        "Authorization".into(),
        format!("Bearer {}", auth.access_token.trim()),
    ));
    for cand in candidates {
        if let Ok(res) = send_https_request(
            "HEAD",
            &cand,
            None,
            &hdr_pairs,
            uplink,
            via_local_vpn,
            true,
            version,
        )
        .await
        {
            if res.status_code == 401 {
                return Err(401);
            }
            if res.status_code == 200 || res.status_code == 403 {
                if let Some(info) = extract_sub_info(&res.headers, "") {
                    return Ok(Some(info));
                }
            }
        }
    }
    Ok(None)
}

async fn probe_http_ip(url_str: &str, via_proxy: bool) -> Result<(String, u64), String> {
    let started = Instant::now();
    let u = Url::parse(url_str).map_err(|e| e.to_string())?;
    let host = u.host_str().unwrap_or("");
    let port = u.port().unwrap_or(80);
    let mut stream = if via_proxy {
        timeout(
            Duration::from_secs(4),
            TcpStream::connect(("127.0.0.1", effective_local_port())),
        )
        .await
        .map_err(|_| "tunel zaman asimi".to_string())?
        .map_err(|e| e.to_string())?
    } else {
        timeout(Duration::from_secs(4), TcpStream::connect((host, port)))
            .await
            .map_err(|_| "tunel zaman asimi".to_string())?
            .map_err(|e| e.to_string())?
    };

    let target = if via_proxy {
        url_str.to_string()
    } else {
        u.path().to_string()
    };
    let req = format!(
        "GET {target} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: Aether\r\nConnection: close\r\n\r\n"
    );
    stream
        .write_all(req.as_bytes())
        .await
        .map_err(|e| e.to_string())?;
    let raw = read_http_response(&mut stream, 65_536, Duration::from_secs(4), false)
        .await
        .map_err(|_| "tunel zaman asimi".to_string())?;
    let Some(sep) = raw.windows(4).position(|w| w == b"\r\n\r\n") else {
        return Err("gecersiz yanit".into());
    };
    let head = String::from_utf8_lossy(&raw[..sep]);
    let status_code: u16 = head
        .lines()
        .next()
        .unwrap_or("")
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    if status_code != 200 {
        return Err(format!("HTTP {status_code}"));
    }
    let is_chunked = head.lines().skip(1).any(|line| {
        line.split_once(':')
            .map(|(k, v)| {
                k.trim().eq_ignore_ascii_case("transfer-encoding")
                    && v.to_ascii_lowercase().contains("chunked")
            })
            .unwrap_or(false)
    });
    let body_raw = &raw[sep + 4..];
    let body_bytes = if is_chunked {
        decode_chunked(body_raw)
    } else {
        body_raw.to_vec()
    };
    let body_text = String::from_utf8_lossy(&body_bytes);
    let ip = parse_ip(&body_text);
    if ip.is_empty() {
        return Err("ip alinamadi".into());
    }
    Ok((ip, started.elapsed().as_millis() as u64))
}

pub async fn probe_exit_ip(via_proxy: bool) -> Result<(String, u64), String> {
    let urls: [&'static str; 3] = if via_proxy {
        [
            "http://cloudflare.com/cdn-cgi/trace",
            "http://ipv4.icanhazip.com/",
            "http://checkip.amazonaws.com/",
        ]
    } else {
        [
            "http://checkip.amazonaws.com/",
            "http://ipv4.icanhazip.com/",
            "http://cloudflare.com/cdn-cgi/trace",
        ]
    };

    // True first-success race: return IMMEDIATELY when the fastest probe succeeds,
    // instead of waiting up to 4 seconds for slow/blocked endpoints to time out!
    let (tx, mut rx) = tokio::sync::mpsc::channel::<Result<(String, u64), String>>(3);
    let mut handles = Vec::with_capacity(3);
    for url in urls {
        let tx_c = tx.clone();
        handles.push(tokio::spawn(async move {
            let res = probe_http_ip(url, via_proxy).await;
            let _ = tx_c.send(res).await;
        }));
    }
    drop(tx);

    let mut winner: Option<(String, u64)> = None;
    while let Some(res) = rx.recv().await {
        if let Ok(ok) = res {
            winner = Some(ok);
            break;
        }
    }
    for h in handles {
        h.abort();
    }

    winner.ok_or_else(|| {
        if via_proxy {
            "tunel zaman asimi".to_string()
        } else {
            "TUN arayüzünden internet trafiği geçmedi (güvenlik duvarı veya yönlendirme engeli)."
                .to_string()
        }
    })
}

/// Resolves IPv4 (first) and IPv6 addresses for TUN `route_exclude_address` bypass.
pub async fn resolve_host_ipv4(host: &str) -> Vec<String> {
    let clean = host.trim().trim_start_matches('[').trim_end_matches(']');
    if clean.is_empty() {
        return Vec::new();
    }
    if let Ok(ip) = clean.parse::<IpAddr>() {
        return vec![ip.to_string()];
    }
    let Ok(Ok(addrs)) = timeout(
        Duration::from_secs(4),
        tokio::net::lookup_host((clean, 443)),
    )
    .await
    else {
        return Vec::new();
    };
    let mut v4_out = Vec::new();
    let mut v6_out = Vec::new();
    for a in addrs {
        let s = a.ip().to_string();
        match a.ip() {
            IpAddr::V4(_) => {
                if !v4_out.contains(&s) {
                    v4_out.push(s);
                }
            }
            IpAddr::V6(_) => {
                if !v6_out.contains(&s) {
                    v6_out.push(s);
                }
            }
        }
    }
    v4_out.extend(v6_out);
    v4_out
}

async fn connect_tcp_with_timeout(
    host: &str,
    port: u16,
    uplink: Option<&UplinkProxy>,
    limit: Duration,
) -> Result<TcpStream, String> {
    if let Some(up) = uplink {
        let mut s = timeout(limit, TcpStream::connect((up.server.as_str(), up.server_port)))
            .await
            .map_err(|_| "zaman asimi".to_string())?
            .map_err(|e| format!("proxy hatasi: {e}"))?;
        let authority = if host.contains(':') && !host.starts_with('[') {
            format!("[{host}]:{port}")
        } else {
            format!("{host}:{port}")
        };
        let req = format!(
            "CONNECT {authority} HTTP/1.1\r\nHost: {authority}\r\nConnection: keep-alive\r\n\r\n"
        );
        timeout(limit, s.write_all(req.as_bytes()))
            .await
            .map_err(|_| "zaman asimi".to_string())?
            .map_err(|e| format!("CONNECT hatasi: {e}"))?;
        let buf = timeout(limit, async {
            let mut buf = Vec::with_capacity(512);
            let mut b = [0u8; 1];
            loop {
                let n = s.read(&mut b).await.map_err(|e| format!("CONNECT okuma: {e}"))?;
                if n == 0 {
                    return Err("proxy kapandi".to_string());
                }
                buf.push(b[0]);
                if buf.ends_with(b"\r\n\r\n") || buf.len() > 4096 {
                    break;
                }
            }
            Ok::<Vec<u8>, String>(buf)
        })
        .await
        .map_err(|_| "zaman asimi".to_string())??;
        let header = String::from_utf8_lossy(&buf);
        let first = header.lines().next().unwrap_or("");
        if !first.contains(" 200") {
            return Err(format!("proxy reddetti ({first})"));
        }
        Ok(s)
    } else {
        timeout(limit, TcpStream::connect((host, port)))
            .await
            .map_err(|_| "zaman asimi".to_string())?
            .map_err(|e| e.to_string())
    }
}

pub async fn ping_profile(profile: &Profile, uplink: Option<&UplinkProxy>) -> NodePingResult {
    let server = profile
        .outbound
        .get("server")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(profile.domain.as_str())
        .trim()
        .to_string();
    let port = profile
        .outbound
        .get("server_port")
        .and_then(|v| v.as_u64())
        .and_then(|p| u16::try_from(p).ok())
        .filter(|&p| p > 0)
        .unwrap_or(443);

    if server.is_empty() {
        return NodePingResult {
            profile_id: profile.id.clone(),
            latency_ms: None,
            error: Some("sunucu eksik".into()),
        };
    }

    let tls_enabled = profile
        .outbound
        .pointer("/tls/enabled")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let reality = is_reality(&profile.outbound);
    let is_udp_proto = matches!(
        profile.meta.proto.as_str(),
        "hysteria2" | "tuic" | "wireguard"
    );
    let do_tls = tls_enabled && !reality && !is_udp_proto;
    let sni = profile
        .outbound
        .pointer("/tls/server_name")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&server)
        .to_string();

    let limit = Duration::from_millis(3500);
    let started = Instant::now();
    let res = timeout(limit, async {
        if is_udp_proto && uplink.is_none() {
            // UDP protocols (Hysteria2/TUIC/WireGuard): avoid TCP SYN to UDP-only port.
            // For QUIC-based protocols (HY2/TUIC), send a QUIC Version Negotiation probe (unknown version 0x0a0a0a0a)
            // which elicits an immediate UDP reply; fall back to TCP 443 RTT check if blocked.
            let target_addr = tokio::net::lookup_host((server.as_str(), port))
                .await
                .map_err(|e| format!("DNS: {e}"))?
                .next()
                .ok_or_else(|| "DNS sonucu yok".to_string())?;
            if matches!(profile.meta.proto.as_str(), "hysteria2" | "tuic") {
                let bind_addr = if target_addr.is_ipv6() { "[::]:0" } else { "0.0.0.0:0" };
                if let Ok(udp) = tokio::net::UdpSocket::bind(bind_addr).await {
                    if udp.connect(target_addr).await.is_ok() {
                        let mut pkt = [0u8; 24];
                        pkt[0] = 0xc0; // Long header
                        pkt[1..5].copy_from_slice(&[0x0a, 0x0a, 0x0a, 0x0a]); // Invalid version -> triggers VN reply
                        pkt[5] = 8; // DCID len
                        pkt[6..14].copy_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
                        pkt[14] = 8; // SCID len
                        pkt[15..23].copy_from_slice(&[9, 10, 11, 12, 13, 14, 15, 16]);
                        if udp.send(&pkt).await.is_ok() {
                            let mut recv_buf = [0u8; 64];
                            if let Ok(Ok(n)) = timeout(Duration::from_millis(1800), udp.recv(&mut recv_buf)).await {
                                if n > 0 {
                                    return Ok::<(), String>(());
                                }
                            }
                        }
                    }
                }
            }
            // Fallback for WireGuard or filtered QUIC VN: measure host reachability on TCP 443
            let _ = connect_tcp_with_timeout(&server, 443, None, Duration::from_millis(2000)).await?;
            return Ok::<(), String>(());
        }
        let tcp = connect_tcp_with_timeout(&server, port, uplink, limit).await?;
        if do_tls {
            let provider = crypto_provider();
            let inner = cached_webpki_verifier()?;
            let captured = Arc::new(Mutex::new(None));
            let verifier = Arc::new(ProbingCertVerifier { inner, captured });
            let mut cfg = ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .map_err(|e| format!("tls: {e}"))?
                .dangerous()
                .with_custom_certificate_verifier(verifier)
                .with_no_client_auth();
            cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
            if let Ok(server_name) = ServerName::try_from(sni.clone()) {
                let connector = TlsConnector::from(Arc::new(cfg));
                let _tls = connector
                    .connect(server_name, tcp)
                    .await
                    .map_err(|e| format!("TLS: {e}"))?;
            }
        }
        Ok::<(), String>(())
    })
    .await;

    match res {
        Ok(Ok(())) => NodePingResult {
            profile_id: profile.id.clone(),
            latency_ms: Some((started.elapsed().as_millis() as u64).max(1)),
            error: None,
        },
        Ok(Err(e)) => NodePingResult {
            profile_id: profile.id.clone(),
            latency_ms: None,
            error: Some(e),
        },
        Err(_) => NodePingResult {
            profile_id: profile.id.clone(),
            latency_ms: None,
            error: Some("zaman asimi".into()),
        },
    }
}

pub async fn ping_all_profiles(
    profiles: &[Profile],
    uplink: Option<UplinkProxy>,
) -> Vec<NodePingResult> {
    let sem = Arc::new(tokio::sync::Semaphore::new(8));
    let mut handles = Vec::with_capacity(profiles.len());
    for p in profiles {
        let prof = p.clone();
        let up = uplink.clone();
        let sem_c = sem.clone();
        handles.push(tokio::spawn(async move {
            let _permit = sem_c.acquire().await;
            ping_profile(&prof, up.as_ref()).await
        }));
    }
    let mut out = Vec::with_capacity(handles.len());
    for h in handles {
        if let Ok(res) = h.await {
            out.push(res);
        }
    }
    out
}

async fn fetch_json_endpoint(
    url_str: &str,
    proxy_port: u16,
    limit: Duration,
) -> Result<serde_json::Value, String> {
    let u = Url::parse(url_str).map_err(|e| e.to_string())?;
    let is_https = u.scheme() == "https";
    let host = u
        .host_str()
        .ok_or_else(|| "host eksik".to_string())?
        .to_string();
    let port = u.port().unwrap_or(if is_https { 443 } else { 80 });
    let path_q = match u.query() {
        Some(q) => format!("{}?{q}", u.path()),
        None => u.path().to_string(),
    };
    let via_proxy = proxy_port > 0;

    let raw = timeout(limit, async {
        if is_https {
            let uplink = via_proxy.then(|| UplinkProxy {
                server: "127.0.0.1".into(),
                server_port: proxy_port,
            });
            let tcp = connect_tcp_with_timeout(&host, port, uplink.as_ref(), limit).await?;
            let provider = crypto_provider();
            let mut cfg = ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .map_err(|e| format!("tls: {e}"))?
                .with_root_certificates(cached_root_store())
                .with_no_client_auth();
            cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
            let sni = ServerName::try_from(host.clone()).map_err(|_| "gecersiz SNI".to_string())?;
            let mut tls = TlsConnector::from(Arc::new(cfg))
                .connect(sni, tcp)
                .await
                .map_err(|e| format!("TLS: {e}"))?;
            let req = format!(
                "GET {path_q} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: Aether\r\nAccept: application/json\r\nConnection: close\r\n\r\n"
            );
            tls.write_all(req.as_bytes()).await.map_err(|e| e.to_string())?;
            read_http_response(&mut tls, 131_072, limit, false).await
        } else {
            let mut stream = if via_proxy {
                TcpStream::connect(("127.0.0.1", proxy_port))
                    .await
                    .map_err(|e| e.to_string())?
            } else {
                TcpStream::connect((host.as_str(), port))
                    .await
                    .map_err(|e| e.to_string())?
            };
            let target = if via_proxy {
                url_str.to_string()
            } else {
                path_q
            };
            let req = format!(
                "GET {target} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: Aether\r\nAccept: application/json\r\nConnection: close\r\n\r\n"
            );
            stream.write_all(req.as_bytes()).await.map_err(|e| e.to_string())?;
            read_http_response(&mut stream, 131_072, limit, false).await
        }
    })
    .await
    .map_err(|_| "zaman asimi".to_string())??;

    let Some(sep) = raw.windows(4).position(|w| w == b"\r\n\r\n") else {
        return Err("gecersiz HTTP yaniti".into());
    };
    let head = String::from_utf8_lossy(&raw[..sep]);
    let status_code: u16 = head
        .lines()
        .next()
        .unwrap_or("")
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    if status_code != 200 {
        return Err(format!("HTTP {status_code}"));
    }
    let is_chunked = head.lines().skip(1).any(|line| {
        line.split_once(':')
            .map(|(k, v)| {
                k.trim().eq_ignore_ascii_case("transfer-encoding")
                    && v.to_ascii_lowercase().contains("chunked")
            })
            .unwrap_or(false)
    });
    let body_raw = &raw[sep + 4..];
    let body_bytes = if is_chunked {
        decode_chunked(body_raw)
    } else {
        body_raw.to_vec()
    };
    serde_json::from_slice::<serde_json::Value>(&body_bytes).map_err(|e| format!("json: {e}"))
}

fn parse_ipwhois_json(v: &serde_json::Value, fallback_ip: &str) -> Option<ExitGeoInfo> {
    if v.get("success").and_then(|x| x.as_bool()) == Some(false) {
        return None;
    }
    let ip = v
        .get("ip")
        .and_then(|x| x.as_str())
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback_ip)
        .to_string();
    let country = v
        .get("country")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let country_code = v
        .get("country_code")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    let city = v
        .get("city")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let isp = v
        .pointer("/connection/isp")
        .or_else(|| v.pointer("/connection/org"))
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if ip.is_empty() && country.is_empty() {
        return None;
    }
    Some(ExitGeoInfo {
        ip,
        country,
        country_code,
        city,
        isp,
    })
}

fn parse_ipapi_json(v: &serde_json::Value, fallback_ip: &str) -> Option<ExitGeoInfo> {
    if let Some(status) = v.get("status").and_then(|x| x.as_str()) {
        if !status.eq_ignore_ascii_case("success") {
            return None;
        }
    }
    let ip = v
        .get("query")
        .and_then(|x| x.as_str())
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback_ip)
        .to_string();
    let country = v
        .get("country")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let country_code = v
        .get("countryCode")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    let city = v
        .get("city")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let isp = v
        .get("isp")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if ip.is_empty() && country.is_empty() {
        return None;
    }
    Some(ExitGeoInfo {
        ip,
        country,
        country_code,
        city,
        isp,
    })
}

pub async fn probe_exit_geo(proxy_port: u16, fallback_ip: &str) -> Option<ExitGeoInfo> {
    let limit = Duration::from_secs(4);
    if let Ok(v) = fetch_json_endpoint("https://ipwho.is/", proxy_port, limit).await {
        if let Some(info) = parse_ipwhois_json(&v, fallback_ip) {
            return Some(info);
        }
    }
    if let Ok(v) = fetch_json_endpoint(
        "http://ip-api.com/json/?fields=status,query,country,countryCode,city,isp",
        proxy_port,
        limit,
    )
    .await
    {
        if let Some(info) = parse_ipapi_json(&v, fallback_ip) {
            return Some(info);
        }
    }
    None
}

fn read_system_dns_hint() -> String {
    #[cfg(target_os = "linux")]
    {
        if let Ok(raw) = std::fs::read_to_string("/etc/resolv.conf") {
            for line in raw.lines() {
                let t = line.trim();
                if let Some(rest) = t.strip_prefix("nameserver") {
                    let ns = rest.trim();
                    if !ns.is_empty() {
                        return ns.to_string();
                    }
                }
            }
        }
    }
    "System DNS".into()
}

pub async fn run_diagnostics_probe(
    running: bool,
    tun_active: bool,
    dns_preset: &str,
    proxy_port: u16,
    exit_ip: &str,
    ipv6_enabled: bool,
) -> DiagnosticReport {
    let effective_proxy_port = if running { proxy_port } else { 0 };

    let (ip_probe, cf_dns, gg_dns, ipv6_probe) = tokio::join!(
        probe_exit_ip(running),
        timeout(
            Duration::from_millis(3500),
            tokio::net::lookup_host(("cloudflare.com", 443)),
        ),
        timeout(
            Duration::from_millis(3500),
            tokio::net::lookup_host(("google.com", 443)),
        ),
        async {
            if running && !ipv6_enabled {
                timeout(
                    Duration::from_millis(1800),
                    TcpStream::connect("[2606:4700:4700::1111]:443"),
                )
                .await
                .map(|r| r.is_ok())
                .unwrap_or(false)
            } else {
                false
            }
        }
    );

    let (tunnel_ok, live_ip, latency_ms) = match ip_probe {
        Ok((ip, ms)) => (true, ip, ms),
        Err(_) => (false, exit_ip.to_string(), 0),
    };

    let exit_geo = probe_exit_geo(effective_proxy_port, &live_ip).await;
    let dns_ok = cf_dns.map(|r| r.is_ok()).unwrap_or(false)
        || gg_dns.map(|r| r.is_ok()).unwrap_or(false);
    let dns_resolver = if running {
        if !dns_ok {
            "DNS (Yanıt yok)".to_string()
        } else if dns_preset == "system" {
            format!("Sistem DNS ({})", read_system_dns_hint())
        } else if tun_active {
            format!("VPN TUN DNS ({dns_preset})")
        } else {
            format!("Proxy DNS ({dns_preset})")
        }
    } else {
        read_system_dns_hint()
    };
    let ipv6_leak = ipv6_probe;

    let geo_label = exit_geo
        .as_ref()
        .map(|g| {
            let loc = if !g.city.is_empty() && !g.country_code.is_empty() {
                format!("{}, {}", g.country_code, g.city)
            } else if !g.country.is_empty() {
                g.country.clone()
            } else {
                String::new()
            };
            if loc.is_empty() {
                g.ip.clone()
            } else {
                format!("{} ({loc})", g.ip)
            }
        })
        .unwrap_or_else(|| {
            if live_ip.is_empty() {
                "-".into()
            } else {
                live_ip.clone()
            }
        });

    let mut parts = Vec::new();
    if running {
        parts.push(if tunnel_ok {
            format!("Tünel OK · {geo_label} · {latency_ms}ms")
        } else {
            "Tünel yanıt vermedi".to_string()
        });
    } else {
        parts.push(if tunnel_ok {
            format!("Doğrudan · {geo_label} · {latency_ms}ms")
        } else {
            "İnternet erişimi yok".to_string()
        });
    }
    parts.push(if dns_ok {
        format!("DNS çözüldü (ayar: {dns_resolver})")
    } else {
        "DNS başarısız".to_string()
    });
    if running && !ipv6_enabled {
        parts.push(if ipv6_leak {
            "IPv6 erişilebilir".to_string()
        } else {
            "IPv6 yanıtı yok".to_string()
        });
    }

    DiagnosticReport {
        tunnel_ok,
        exit_geo,
        latency_ms,
        dns_resolver,
        dns_ok,
        ipv6_checked: running && !ipv6_enabled,
        ipv6_leak,
        summary: parts.join(" · "),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_chunked_handles_normal_and_overflow_inputs_without_panic() {
        assert_eq!(
            decode_chunked(b"5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n"),
            b"hello world"
        );
        // Malicious/corrupt huge chunk length must never overflow or panic!
        assert!(decode_chunked(b"ffffffffffffffff\r\nabc\r\n").is_empty());
        assert!(decode_chunked(b"7fffffffffffffff\r\nabc").is_empty());
    }

    #[test]
    fn parses_geoip_json_responses_cleanly() {
        let ipwhois = serde_json::json!({
            "success": true,
            "ip": "203.0.113.42",
            "country": "Germany",
            "country_code": "de",
            "city": "Frankfurt",
            "connection": { "isp": "Hetzner Online GmbH" }
        });
        let g = parse_ipwhois_json(&ipwhois, "").unwrap();
        assert_eq!(g.ip, "203.0.113.42");
        assert_eq!(g.country_code, "DE");
        assert_eq!(g.city, "Frankfurt");
        assert_eq!(g.isp, "Hetzner Online GmbH");

        let ipapi = serde_json::json!({
            "status": "success",
            "query": "198.51.100.9",
            "country": "Netherlands",
            "countryCode": "NL",
            "city": "Amsterdam",
            "isp": "DigitalOcean"
        });
        let g2 = parse_ipapi_json(&ipapi, "").unwrap();
        assert_eq!(g2.ip, "198.51.100.9");
        assert_eq!(g2.country_code, "NL");
        assert_eq!(g2.isp, "DigitalOcean");
    }

    #[test]
    fn extract_sub_info_merges_userinfo_aether_headers_and_json() {
        use base64::engine::general_purpose::STANDARD;
        use base64::Engine;

        // X-Aether-* headers without Subscription-Userinfo
        let mut h_only = HashMap::new();
        h_only.insert("x-aether-speedlimit".into(), "10".into());
        h_only.insert("x-aether-warp".into(), "all".into());
        h_only.insert("x-aether-user".into(), STANDARD.encode("Mehmet"));
        h_only.insert("x-aether-notice".into(), STANDARD.encode("Duyuru testi"));
        let info = extract_sub_info(&h_only, "plain-body").expect("aether headers create SubInfo");
        assert_eq!(info.speed_limit_mbps, 10);
        assert_eq!(info.warp_mode, "all");
        assert_eq!(info.user_name, "Mehmet");
        assert_eq!(info.notice, "Duyuru testi");

        // Subscription-Userinfo + JSON fields fallback
        let mut h_ui = HashMap::new();
        h_ui.insert(
            "subscription-userinfo".into(),
            "upload=10; download=20; total=300; expire=1900000000".into(),
        );
        let body = r#"{"user":"Ali","speedLimitMbps":5,"warpMode":"domains","notice":"Planli bakim"}"#;
        let merged = extract_sub_info(&h_ui, body).expect("merged info");
        assert_eq!(merged.upload, 10);
        assert_eq!(merged.download, 20);
        assert_eq!(merged.total, 300);
        assert_eq!(merged.expire, 1900000000);
        assert_eq!(merged.user_name, "Ali");
        assert_eq!(merged.speed_limit_mbps, 5);
        assert_eq!(merged.warp_mode, "domains");
        assert_eq!(merged.notice, "Planli bakim");
    }

    #[test]
    fn parses_account_me_payload_and_normalizes_server_host() {
        assert_eq!(normalize_server_host(""), DEFAULT_SERVER);
        assert_eq!(
            normalize_server_host("https://vpn.geldesat.com/api/auth"),
            DEFAULT_SERVER
        );
        assert_eq!(
            normalize_server_host("https://custom.example.com/path"),
            "custom.example.com"
        );

        let v = serde_json::json!({
            "accessToken": "aeth_sess_abc123",
            "sessionId": "ses-deadbeef",
            "recoveryCode": "REC-ABCD-EFGH-JKLM",
            "subUrl": "https://12bmuminleri.geldesat.com/sub/tok123",
            "account": {
                "name": "Ahmet",
                "username": "ahmet_01",
                "email": "ahmet@example.com",
                "plan": "Pro",
                "status": "active",
                "quotaGb": 100,
                "usedBytes": 10737418240u64,
                "upBytes": 1073741824u64,
                "speedLimitMbps": 50,
                "quotaReset": "monthly",
                "expiry": "2027-06-15",
                "devicesUsed": 2,
                "maxDevices": 3,
                "mirrors": ["vlist.geldesat.com", "backup.example.com"]
            },
            "sessions": [
                { "id": "ses-deadbeef", "deviceName": "Linux · host", "client": "AetherClient/2.0", "current": true, "lastUsedAt": "2026-12-27T10:00:00Z" }
            ]
        });
        let me = parse_account_me_payload("12bmuminleri.geldesat.com", "", &v);
        assert_eq!(me.session.username, "ahmet_01");
        assert_eq!(me.session.access_token, "aeth_sess_abc123");
        assert_eq!(me.session.mobile_sub_url, "https://12bmuminleri.geldesat.com/sub/tok123");
        assert_eq!(me.recovery_code.as_deref(), Some("REC-ABCD-EFGH-JKLM"));
        assert_eq!(me.sub_info.plan, "Pro");
        assert_eq!(me.sub_info.speed_limit_mbps, 50);
        assert_eq!(me.sub_info.devices_used, 2);
        assert_eq!(me.sub_info.max_devices, 3);
        assert_eq!(me.sessions.len(), 1);
        assert!(me.sessions[0].current);
    }
}
