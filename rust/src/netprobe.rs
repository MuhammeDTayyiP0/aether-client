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
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::TlsConnector;
use url::Url;
use x509_parser::prelude::FromDer;

use crate::links::{parse_ip, parse_sub_userinfo, parse_subscription};
use crate::models::{
    NetworkInfo, Profile, SubInfo, UplinkProxy, DEFAULT_SERVER, LEGACY_SERVERS, LOCAL_PORT,
    SUB_MIRRORS,
};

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
            let mut store = RootCertStore::empty();
            store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
            let native = rustls_native_certs::load_native_certs();
            for cert in native.certs {
                let _ = store.add(cert);
            }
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

        let req = format!(
            "CONNECT {host}:{port} HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: keep-alive\r\n\r\n"
        );
        s.write_all(req.as_bytes())
            .await
            .map_err(|e| format!("CONNECT yazilamadi: {e}"))?;
        let mut buf = Vec::with_capacity(512);
        let mut b = [0u8; 1];
        loop {
            let n = timeout(Duration::from_secs(6), s.read(&mut b))
                .await
                .map_err(|_| "kurum proxy yanit zaman asimi".to_string())?
                .map_err(|e| format!("CONNECT okunamadi: {e}"))?;
            if n == 0 {
                return Err("kurum proxy baglantiyi kapatti".into());
            }
            buf.push(b[0]);
            if buf.ends_with(b"\r\n\r\n") || buf.len() > 4096 {
                break;
            }
        }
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
    let mut i = 0;
    while i < body.len() {
        let Some(pos) = body[i..].windows(2).position(|w| w == b"\r\n") else {
            break;
        };
        let size_str = String::from_utf8_lossy(&body[i..i + pos]);
        let size_hex = size_str.split(';').next().unwrap_or("").trim();
        let Ok(len) = usize::from_str_radix(size_hex, 16) else {
            break;
        };
        i += pos + 2;
        if len == 0 || i + len > body.len() {
            break;
        }
        out.extend_from_slice(&body[i..i + len]);
        i += len + 2;
    }
    out
}

pub struct HttpFetchResult {
    pub body: String,
    pub headers: HashMap<String, String>,
    pub network: Option<NetworkInfo>,
}

pub async fn fetch_https(
    url_str: &str,
    uplink: Option<&UplinkProxy>,
    via_local_vpn: bool,
    version: &str,
) -> Result<HttpFetchResult, String> {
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

        let (mut tls, cap) = open_probing_tls(&host, &host, port, uplink).await?;
        let req = format!(
            "GET {path_q} HTTP/1.1\r\nHost: {host_hdr}\r\nUser-Agent: AetherClient/{version}\r\nAccept: application/json, text/plain, */*\r\nConnection: close\r\n\r\n"
        );
        tls.write_all(req.as_bytes())
            .await
            .map_err(|e| format!("istek yazilamadi: {e}"))?;

        let mut raw = Vec::new();
        timeout(Duration::from_secs(12), tls.read_to_end(&mut raw))
            .await
            .map_err(|_| "zaman asimi".to_string())?
            .map_err(|e| format!("yanit okunamadi: {e}"))?;
        if raw.len() > 2_500_000 {
            return Err("yanit cok buyuk".into());
        }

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

        if (300..400).contains(&status_code) {
            if let Some(loc) = headers.get("location") {
                current = u.join(loc).map_err(|e| e.to_string())?.to_string();
                continue;
            }
        }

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
        let body = String::from_utf8_lossy(&body_bytes).to_string();
        if status_code != 200 {
            let msg = body.trim().chars().take(120).collect::<String>();
            return Err(if msg.is_empty() {
                format!("HTTP {status_code}")
            } else {
                msg
            });
        }
        let network = if !via_local_vpn {
            cap.map(|c| chain_to_network_info(&host, c))
        } else {
            None
        };
        return Ok(HttpFetchResult {
            body,
            headers,
            network,
        });
    }
    Err("cok fazla yonlendirme".into())
}

pub fn subscription_candidates(raw_url: &str) -> Result<Vec<String>, String> {
    let mut primary = Url::parse(raw_url).map_err(|e| e.to_string())?;
    let pairs: Vec<(String, String)> = primary
        .query_pairs()
        .filter(|(k, _)| k != "format")
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    {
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
    if is_own {
        for mirror in SUB_MIRRORS {
            if !mirror.eq_ignore_ascii_case(&host) {
                let mut m = primary.clone();
                if m.set_host(Some(mirror)).is_ok() {
                    list.push(m.to_string());
                }
            }
        }
    }
    Ok(list)
}

pub fn extract_sub_info(headers: &HashMap<String, String>, body: &str) -> Option<SubInfo> {
    if let Some(h) = headers.get("subscription-userinfo") {
        if let Some(info) = parse_sub_userinfo(h) {
            return Some(info);
        }
    }
    if let Ok(j) = serde_json::from_str::<serde_json::Value>(body) {
        if j.get("quotaGb").is_some() || j.get("usedBytes").is_some() || j.get("expiry").is_some() {
            let used = j.get("usedBytes").and_then(|v| v.as_u64()).unwrap_or(0);
            let quota_gb = j.get("quotaGb").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let total = (quota_gb.max(0.0) * 1024.0 * 1024.0 * 1024.0) as u64;
            let expire = j
                .get("expiry")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .and_then(|d| {
                    chrono::DateTime::parse_from_rfc3339(&format!("{d}T23:59:59+03:00"))
                        .ok()
                        .map(|dt| dt.timestamp().max(0) as u64)
                })
                .unwrap_or(0);
            return Some(SubInfo {
                upload: 0,
                download: used,
                total,
                expire,
            });
        }
    }
    None
}

pub async fn pull_remote_subscription(
    sub_url: &str,
    uplink: Option<&UplinkProxy>,
    via_local_vpn: bool,
    version: &str,
) -> Result<(Vec<Profile>, Option<SubInfo>, Option<NetworkInfo>), String> {
    let candidates = subscription_candidates(sub_url)?;
    let mut last_err = "abonelik alinamadi".to_string();
    for cand in candidates {
        match fetch_https(&cand, uplink, via_local_vpn, version).await {
            Ok(res) => {
                let profiles = parse_subscription(&res.body)?;
                let sub_info = extract_sub_info(&res.headers, &res.body);
                return Ok((profiles, sub_info, res.network));
            }
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}

async fn probe_http_ip(url_str: &str, via_proxy: bool) -> Result<(String, u64), String> {
    let started = Instant::now();
    let u = Url::parse(url_str).map_err(|e| e.to_string())?;
    let host = u.host_str().unwrap_or("");
    let port = u.port().unwrap_or(80);
    let mut stream = if via_proxy {
        timeout(
            Duration::from_secs(4),
            TcpStream::connect(("127.0.0.1", LOCAL_PORT)),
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
    let mut raw = Vec::new();
    timeout(Duration::from_secs(4), stream.read_to_end(&mut raw))
        .await
        .map_err(|_| "tunel zaman asimi".to_string())?
        .map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&raw);
    let body = text
        .split_once("\r\n\r\n")
        .map(|(_, b)| b)
        .unwrap_or(&text);
    let ip = parse_ip(body);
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
    let mut out = Vec::new();
    for a in addrs {
        if let IpAddr::V4(v4) = a.ip() {
            let s = v4.to_string();
            if !out.contains(&s) {
                out.push(s);
            }
        }
    }
    out
}
