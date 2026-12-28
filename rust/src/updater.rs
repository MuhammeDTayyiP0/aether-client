use rustls::pki_types::ServerName;
use rustls::{ClientConfig, RootCertStore};
use serde_json::Value;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufWriter, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::TlsConnector;
use url::Url;

use crate::models::UpdateInfo;

const RELEASES_LATEST_URL: &str =
    "https://api.github.com/repos/MuhammeDTayyiP0/aether-client/releases/latest";
pub const RELEASES_PAGE_URL: &str =
    "https://github.com/MuhammeDTayyiP0/aether-client/releases/latest";
const USER_AGENT: &str = "Aether-VPN-Client";
const MAX_REDIRECTS: usize = 5;
const MAX_META_BYTES: usize = 1024 * 1024;
const MAX_HEADER_BYTES: usize = 32 * 1024;
const MAX_DOWNLOAD_BYTES: u64 = 200 * 1024 * 1024;
const CHECK_TIMEOUT: Duration = Duration::from_secs(10);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(120);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(8);
const NOTES_MAX_CHARS: usize = 420;

#[derive(Debug, Default)]
pub struct UpdateProgress {
    pub downloaded: AtomicU64,
    pub total: AtomicU64,
}

impl UpdateProgress {
    pub fn snapshot(&self) -> (u64, u64) {
        (
            self.downloaded.load(Ordering::Relaxed),
            self.total.load(Ordering::Relaxed),
        )
    }

    pub fn reset(&self) {
        self.downloaded.store(0, Ordering::Relaxed);
        self.total.store(0, Ordering::Relaxed);
    }
}

static TLS_CONFIG: OnceLock<Arc<ClientConfig>> = OnceLock::new();

#[derive(Debug, Clone, PartialEq, Eq)]
struct ReleaseAsset {
    name: String,
    download_url: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TargetPlatform {
    LinuxAppImage,
    LinuxOther,
    Windows,
    Other,
}

fn current_platform() -> TargetPlatform {
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("APPIMAGE").filter(|s| !s.is_empty()).is_some() {
            TargetPlatform::LinuxAppImage
        } else {
            TargetPlatform::LinuxOther
        }
    }
    #[cfg(target_os = "windows")]
    {
        TargetPlatform::Windows
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        TargetPlatform::Other
    }
}

fn tls_client_config() -> Result<Arc<ClientConfig>, String> {
    if let Some(cfg) = TLS_CONFIG.get() {
        return Ok(cfg.clone());
    }
    let mut store = RootCertStore::empty();
    store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut cfg = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("TLS sürüm hatası: {e}"))?
        .with_root_certificates(Arc::new(store))
        .with_no_client_auth();
    cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
    let arc = Arc::new(cfg);
    let _ = TLS_CONFIG.set(arc.clone());
    Ok(arc)
}

async fn connect_via_local_proxy(
    host: &str,
    port: u16,
    proxy_port: u16,
) -> Result<TcpStream, String> {
    let mut stream = timeout(CONNECT_TIMEOUT, TcpStream::connect(("127.0.0.1", proxy_port)))
        .await
        .map_err(|_| "yerel proxy bağlantı zaman aşımı".to_string())?
        .map_err(|e| format!("yerel proxy hatası: {e}"))?;

    let authority = if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    };
    let req = format!(
        "CONNECT {authority} HTTP/1.1\r\nHost: {authority}\r\nProxy-Connection: keep-alive\r\n\r\n"
    );
    stream
        .write_all(req.as_bytes())
        .await
        .map_err(|e| format!("CONNECT yazılamadı: {e}"))?;

    let header_buf = timeout(CONNECT_TIMEOUT, async {
        let mut buf = Vec::with_capacity(256);
        let mut b = [0u8; 1];
        loop {
            let n = stream
                .read(&mut b)
                .await
                .map_err(|e| format!("CONNECT yanıtı okunamadı: {e}"))?;
            if n == 0 {
                return Err("yerel proxy bağlantıyı kapattı".to_string());
            }
            buf.push(b[0]);
            if buf.ends_with(b"\r\n\r\n") || buf.len() > 4096 {
                break;
            }
        }
        Ok::<Vec<u8>, String>(buf)
    })
    .await
    .map_err(|_| "yerel proxy yanıt zaman aşımı".to_string())??;

    let head = String::from_utf8_lossy(&header_buf);
    let status = head
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .unwrap_or("");
    if status != "200" {
        return Err(format!("yerel proxy reddetti (HTTP {status})"));
    }
    Ok(stream)
}

async fn open_https_stream(
    host: &str,
    port: u16,
    proxy_port: Option<u16>,
) -> Result<tokio_rustls::client::TlsStream<TcpStream>, String> {
    let tcp = if let Some(p) = proxy_port {
        connect_via_local_proxy(host, port, p).await?
    } else {
        timeout(CONNECT_TIMEOUT, TcpStream::connect((host, port)))
            .await
            .map_err(|_| "bağlantı zaman aşımı".to_string())?
            .map_err(|e| format!("bağlantı hatası: {e}"))?
    };

    let cfg = tls_client_config()?;
    let sni = ServerName::try_from(host.to_string())
        .map_err(|_| format!("geçersiz sunucu adı: {host}"))?;
    let connector = TlsConnector::from(cfg);
    timeout(CONNECT_TIMEOUT, connector.connect(sni, tcp))
        .await
        .map_err(|_| "TLS zaman aşımı".to_string())?
        .map_err(|e| format!("TLS hatası: {e}"))
}

struct ParsedHeaders {
    status_code: u16,
    headers: HashMap<String, String>,
    leftover: Vec<u8>,
}

async fn read_http_headers<R: AsyncRead + Unpin>(stream: &mut R) -> Result<ParsedHeaders, String> {
    let mut raw = Vec::with_capacity(2048);
    let mut chunk = [0u8; 4096];
    let sep = loop {
        let n = stream
            .read(&mut chunk)
            .await
            .map_err(|e| format!("yanıt okunamadı: {e}"))?;
        if n == 0 {
            return Err("eksik HTTP başlığı".to_string());
        }
        raw.extend_from_slice(&chunk[..n]);
        if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos;
        }
        if raw.len() > MAX_HEADER_BYTES {
            return Err("HTTP başlığı çok büyük".to_string());
        }
    };

    let head_str = String::from_utf8_lossy(&raw[..sep]);
    let mut lines = head_str.lines();
    let status_line = lines.next().unwrap_or("");
    let status_code = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(0);

    let mut headers = HashMap::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }

    let leftover = raw[sep + 4..].to_vec();
    Ok(ParsedHeaders {
        status_code,
        headers,
        leftover,
    })
}

fn is_redirect_status(code: u16) -> bool {
    matches!(code, 301 | 302 | 303 | 307 | 308)
}

fn format_request_target(u: &Url) -> String {
    let path = if u.path().is_empty() { "/" } else { u.path() };
    match u.query() {
        Some(q) => format!("{path}?{q}"),
        None => path.to_string(),
    }
}

fn format_host_header(u: &Url, host: &str) -> String {
    match u.port() {
        Some(p) => format!("{host}:{p}"),
        None => host.to_string(),
    }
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

async fn fetch_json_https(url_str: &str, proxy_port: Option<u16>) -> Result<Vec<u8>, String> {
    let mut current = url_str.to_string();
    for _hop in 0..=MAX_REDIRECTS {
        let u = Url::parse(&current).map_err(|e| format!("geçersiz URL: {e}"))?;
        if u.scheme() != "https" {
            return Err("yalnızca HTTPS desteklenir".to_string());
        }
        let host = u
            .host_str()
            .ok_or_else(|| "URL host eksik".to_string())?
            .to_string();
        let port = u.port().unwrap_or(443);
        let target = format_request_target(&u);
        let host_hdr = format_host_header(&u, &host);

        let mut tls = open_https_stream(&host, port, proxy_port).await?;
        let req = format!(
            "GET {target} HTTP/1.1\r\nHost: {host_hdr}\r\nUser-Agent: {USER_AGENT}\r\nAccept: application/vnd.github+json\r\nConnection: close\r\n\r\n"
        );
        tls.write_all(req.as_bytes())
            .await
            .map_err(|e| format!("istek yazılamadı: {e}"))?;

        let parsed = read_http_headers(&mut tls).await?;
        if is_redirect_status(parsed.status_code) {
            if let Some(loc) = parsed.headers.get("location") {
                let next = u.join(loc).map_err(|e| format!("yönlendirme hatası: {e}"))?;
                if next.scheme() != "https" {
                    return Err("HTTPS olmayan yönlendirme reddedildi".to_string());
                }
                current = next.to_string();
                continue;
            }
        }

        if parsed.status_code != 200 {
            return Err(format!("HTTP {}", parsed.status_code));
        }

        let content_len = parsed
            .headers
            .get("content-length")
            .and_then(|v| v.parse::<usize>().ok());
        if let Some(cl) = content_len {
            if cl > MAX_META_BYTES {
                return Err("yanıt çok büyük".to_string());
            }
        }
        let is_chunked = parsed
            .headers
            .get("transfer-encoding")
            .map(|v| v.to_ascii_lowercase().contains("chunked"))
            .unwrap_or(false);

        let mut body_raw = parsed.leftover;
        if body_raw.len() > MAX_META_BYTES {
            return Err("yanıt çok büyük".to_string());
        }
        let mut buf = [0u8; 8192];
        loop {
            if let Some(cl) = content_len {
                if body_raw.len() >= cl {
                    body_raw.truncate(cl);
                    break;
                }
            } else if is_chunked
                && (body_raw == b"0\r\n\r\n" || body_raw.ends_with(b"\r\n0\r\n\r\n"))
            {
                break;
            }
            let n = tls
                .read(&mut buf)
                .await
                .map_err(|e| format!("yanıt okunamadı: {e}"))?;
            if n == 0 {
                break;
            }
            if body_raw.len().saturating_add(n) > MAX_META_BYTES {
                return Err("yanıt çok büyük".to_string());
            }
            body_raw.extend_from_slice(&buf[..n]);
        }

        return Ok(if is_chunked {
            decode_chunked(&body_raw)
        } else {
            body_raw
        });
    }
    Err("çok fazla yönlendirme".to_string())
}

async fn fill_buf_until_crlf<R: AsyncRead + Unpin>(
    stream: &mut R,
    buf: &mut Vec<u8>,
) -> Result<usize, String> {
    let mut tmp = [0u8; 4096];
    loop {
        if let Some(pos) = buf.windows(2).position(|w| w == b"\r\n") {
            return Ok(pos);
        }
        if buf.len() > 4096 {
            return Err("geçersiz chunk başlığı".to_string());
        }
        let n = stream
            .read(&mut tmp)
            .await
            .map_err(|e| format!("indirme akışı okunamadı: {e}"))?;
        if n == 0 {
            return Err("indirme beklenmeden sonlandı".to_string());
        }
        buf.extend_from_slice(&tmp[..n]);
    }
}

async fn read_exact_buffered<R: AsyncRead + Unpin>(
    stream: &mut R,
    buf: &mut Vec<u8>,
    count: usize,
) -> Result<(), String> {
    let mut tmp = [0u8; 4096];
    while buf.len() < count {
        let n = stream
            .read(&mut tmp)
            .await
            .map_err(|e| format!("indirme akışı okunamadı: {e}"))?;
        if n == 0 {
            return Err("indirme beklenmeden sonlandı".to_string());
        }
        buf.extend_from_slice(&tmp[..n]);
    }
    Ok(())
}

async fn stream_chunked_to_writer<R: AsyncRead + Unpin, W: Write>(
    stream: &mut R,
    leftover: Vec<u8>,
    writer: &mut W,
    progress: Option<&UpdateProgress>,
) -> Result<u64, String> {
    let mut buf = leftover;
    let mut written: u64 = 0;
    let mut io_buf = [0u8; 64 * 1024];

    loop {
        let line_end = fill_buf_until_crlf(stream, &mut buf).await?;
        let size_line = String::from_utf8_lossy(&buf[..line_end]).to_string();
        buf.drain(..line_end + 2);

        let size_hex = size_line.split(';').next().unwrap_or("").trim();
        let chunk_len = usize::from_str_radix(size_hex, 16)
            .map_err(|_| "geçersiz chunk boyutu".to_string())?;
        if chunk_len == 0 {
            break;
        }

        let mut remaining = chunk_len;
        if !buf.is_empty() {
            let take = remaining.min(buf.len());
            written = written.saturating_add(take as u64);
            if written > MAX_DOWNLOAD_BYTES {
                return Err("dosya boyut sınırını aştı (200 MB)".to_string());
            }
            writer
                .write_all(&buf[..take])
                .map_err(|e| format!("dosyaya yazılamadı: {e}"))?;
            if let Some(pr) = progress {
                pr.downloaded.store(written, Ordering::Relaxed);
            }
            buf.drain(..take);
            remaining -= take;
        }

        while remaining > 0 {
            let to_read = remaining.min(io_buf.len());
            let n = stream
                .read(&mut io_buf[..to_read])
                .await
                .map_err(|e| format!("indirme akışı okunamadı: {e}"))?;
            if n == 0 {
                return Err("indirme beklenmeden sonlandı".to_string());
            }
            written = written.saturating_add(n as u64);
            if written > MAX_DOWNLOAD_BYTES {
                return Err("dosya boyut sınırını aştı (200 MB)".to_string());
            }
            writer
                .write_all(&io_buf[..n])
                .map_err(|e| format!("dosyaya yazılamadı: {e}"))?;
            if let Some(pr) = progress {
                pr.downloaded.store(written, Ordering::Relaxed);
            }
            remaining -= n;
        }

        // Consume trailing CRLF after each chunk
        read_exact_buffered(stream, &mut buf, 2).await?;
        buf.drain(..2);
    }

    Ok(written)
}

#[allow(dead_code)]
async fn download_to_file(
    url_str: &str,
    dest: &Path,
    proxy_port: Option<u16>,
    progress: Option<&UpdateProgress>,
) -> Result<u64, String> {
    if !is_allowed_download_url(url_str) {
        return Err("güvenli olmayan indirme bağlantısı reddedildi".to_string());
    }
    if let Some(pr) = progress {
        pr.reset();
    }

    let res = timeout(DOWNLOAD_TIMEOUT, async {
        let mut current = url_str.to_string();
        for _hop in 0..=MAX_REDIRECTS {
            let u = Url::parse(&current).map_err(|e| format!("geçersiz URL: {e}"))?;
            if u.scheme() != "https" {
                return Err("yalnızca HTTPS bağlantıları desteklenir".to_string());
            }
            let host = u
                .host_str()
                .ok_or_else(|| "URL host eksik".to_string())?
                .to_string();
            let port = u.port().unwrap_or(443);
            let target = format_request_target(&u);
            let host_hdr = format_host_header(&u, &host);

            let mut tls = open_https_stream(&host, port, proxy_port).await?;
            let req = format!(
                "GET {target} HTTP/1.1\r\nHost: {host_hdr}\r\nUser-Agent: {USER_AGENT}\r\nAccept: application/octet-stream, */*\r\nConnection: close\r\n\r\n"
            );
            tls.write_all(req.as_bytes())
                .await
                .map_err(|e| format!("indirme isteği yazılamadı: {e}"))?;

            let parsed = read_http_headers(&mut tls).await?;
            if is_redirect_status(parsed.status_code) {
                if let Some(loc) = parsed.headers.get("location") {
                    let next = u.join(loc).map_err(|e| format!("yönlendirme hatası: {e}"))?;
                    if next.scheme() != "https" || next.host_str().is_none() {
                        return Err("HTTPS olmayan yönlendirme reddedildi".to_string());
                    }
                    current = next.to_string();
                    continue;
                }
            }

            if parsed.status_code != 200 {
                return Err(format!("indirme hatası (HTTP {})", parsed.status_code));
            }

            let content_len = parsed
                .headers
                .get("content-length")
                .and_then(|v| v.parse::<u64>().ok());
            if let Some(cl) = content_len {
                if cl > MAX_DOWNLOAD_BYTES {
                    return Err("dosya boyut sınırını aştı (200 MB)".to_string());
                }
                if let Some(pr) = progress {
                    pr.total.store(cl, Ordering::Relaxed);
                }
            }
            let is_chunked = parsed
                .headers
                .get("transfer-encoding")
                .map(|v| v.to_ascii_lowercase().contains("chunked"))
                .unwrap_or(false);

            let file = File::create(dest)
                .map_err(|e| format!("geçici dosya oluşturulamadı: {e}"))?;
            let mut writer = BufWriter::with_capacity(64 * 1024, file);

            let total_written = if is_chunked {
                stream_chunked_to_writer(&mut tls, parsed.leftover, &mut writer, progress).await?
            } else {
                let mut written: u64 = 0;
                if !parsed.leftover.is_empty() {
                    let take = match content_len {
                        Some(cl) => (parsed.leftover.len() as u64).min(cl) as usize,
                        None => parsed.leftover.len(),
                    };
                    written = written.saturating_add(take as u64);
                    if written > MAX_DOWNLOAD_BYTES {
                        return Err("dosya boyut sınırını aştı (200 MB)".to_string());
                    }
                    writer
                        .write_all(&parsed.leftover[..take])
                        .map_err(|e| format!("dosyaya yazılamadı: {e}"))?;
                    if let Some(pr) = progress {
                        pr.downloaded.store(written, Ordering::Relaxed);
                    }
                }

                let mut buf = [0u8; 64 * 1024];
                loop {
                    if let Some(cl) = content_len {
                        if written >= cl {
                            break;
                        }
                    }
                    let n = tls
                        .read(&mut buf)
                        .await
                        .map_err(|e| format!("indirme okunamadı: {e}"))?;
                    if n == 0 {
                        break;
                    }
                    let to_write = match content_len {
                        Some(cl) => (n as u64).min(cl.saturating_sub(written)) as usize,
                        None => n,
                    };
                    written = written.saturating_add(to_write as u64);
                    if written > MAX_DOWNLOAD_BYTES {
                        return Err("dosya boyut sınırını aştı (200 MB)".to_string());
                    }
                    writer
                        .write_all(&buf[..to_write])
                        .map_err(|e| format!("dosyaya yazılamadı: {e}"))?;
                    if let Some(pr) = progress {
                        pr.downloaded.store(written, Ordering::Relaxed);
                    }
                }

                if let Some(cl) = content_len {
                    if written < cl {
                        return Err("indirme eksik tamamlandı".to_string());
                    }
                }
                written
            };

            writer
                .flush()
                .map_err(|e| format!("dosya diske yazılamadı: {e}"))?;
            if total_written == 0 {
                return Err("indirilen dosya boş".to_string());
            }
            return Ok(total_written);
        }
        Err("çok fazla yönlendirme".to_string())
    })
    .await
    .map_err(|_| "indirme zaman aşımına uğradı".to_string())?;

    if res.is_err() {
        let _ = fs::remove_file(dest);
    }
    res
}

pub(crate) fn parse_semver(ver: &str) -> Option<(u64, u64, u64)> {
    let trimmed = ver.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?.trim();
    if core.is_empty() {
        return None;
    }
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

pub(crate) fn is_newer_version(current: &str, latest: &str) -> bool {
    let (Some(cur), Some(lat)) = (parse_semver(current), parse_semver(latest)) else {
        return false;
    };
    lat > cur
}

fn is_allowed_download_url(url_str: &str) -> bool {
    let allowed_prefix = url_str.starts_with("https://github.com/")
        || url_str.starts_with("https://objects.githubusercontent.com/")
        || url_str.starts_with("https://release-assets.githubusercontent.com/");
    if !allowed_prefix {
        return false;
    }
    let Ok(u) = Url::parse(url_str) else {
        return false;
    };
    if u.scheme() != "https" {
        return false;
    }
    matches!(
        u.host_str().map(|h| h.to_ascii_lowercase()).as_deref(),
        Some("github.com")
            | Some("objects.githubusercontent.com")
            | Some("release-assets.githubusercontent.com")
    )
}

fn truncate_notes(raw: &str) -> String {
    let normalized = raw.replace("\r\n", "\n");
    let trimmed = normalized.trim();
    if trimmed.chars().count() <= NOTES_MAX_CHARS {
        return trimmed.to_string();
    }
    let prefix: String = trimmed.chars().take(NOTES_MAX_CHARS - 1).collect();
    let clean = match prefix.rfind(|c: char| c.is_whitespace()) {
        Some(idx) if idx > prefix.len() / 2 => prefix[..idx].trim_end(),
        _ => prefix.trim_end(),
    };
    format!("{clean}…")
}

fn select_asset(assets: &[ReleaseAsset], platform: TargetPlatform) -> (Option<ReleaseAsset>, bool) {
    match platform {
        TargetPlatform::LinuxAppImage => {
            let chosen = assets
                .iter()
                .find(|a| a.name.contains("aether-rs-") && a.name.ends_with("-linux-amd64.AppImage"))
                .cloned();
            let can_self = chosen.is_some();
            (chosen, can_self)
        }
        TargetPlatform::LinuxOther => {
            let chosen = assets
                .iter()
                .find(|a| a.name.contains("aether-rs-") && a.name.ends_with("-linux-amd64.deb"))
                .or_else(|| assets.iter().find(|a| a.name.ends_with("-linux-amd64.deb")))
                .or_else(|| {
                    assets.iter().find(|a| {
                        a.name.contains("aether-rs-") && a.name.ends_with("-linux-amd64.AppImage")
                    })
                })
                .or_else(|| assets.iter().find(|a| a.name.ends_with(".AppImage")))
                .cloned();
            (chosen, false)
        }
        TargetPlatform::Windows => {
            let chosen = assets
                .iter()
                .find(|a| a.name.contains("aether-rs-") && a.name.ends_with("-windows-setup.exe"))
                .cloned();
            let can_self = chosen.is_some();
            (chosen, can_self)
        }
        TargetPlatform::Other => (None, false),
    }
}

#[allow(dead_code)]
fn verify_file_magic(path: &Path, expected: &[u8]) -> Result<(), String> {
    let mut f = File::open(path).map_err(|e| format!("dosya açılamadı: {e}"))?;
    let mut buf = vec![0u8; expected.len()];
    f.read_exact(&mut buf)
        .map_err(|_| "dosya başlığı okunamadı".to_string())?;
    if buf.as_slice() != expected {
        return Err("dosya formatı doğrulanamadı".to_string());
    }
    Ok(())
}

pub async fn check_for_update_detailed(
    current_ver: &str,
    proxy_port: Option<u16>,
) -> Result<Option<UpdateInfo>, String> {
    let first = timeout(
        CHECK_TIMEOUT,
        fetch_json_https(RELEASES_LATEST_URL, proxy_port),
    )
    .await
    .map_err(|_| "GitHub bağlantısı zaman aşımına uğradı".to_string())
    .and_then(|r| r);

    let body = match first {
        Ok(b) => b,
        Err(first_err) if proxy_port.is_some() => timeout(
            CHECK_TIMEOUT,
            fetch_json_https(RELEASES_LATEST_URL, None),
        )
        .await
        .map_err(|_| first_err.clone())
        .and_then(|r| r)
        .map_err(|_| first_err)?,
        Err(e) => {
            if e.contains("HTTP 403") {
                return Err("GitHub API hız sınırı aşıldı — birazdan tekrar deneyin".into());
            }
            return Err(format!("Güncelleme kontrol edilemedi: {e}"));
        }
    };

    let json: Value =
        serde_json::from_slice(&body).map_err(|_| "GitHub sürüm yanıtı okunamadı".to_string())?;
    let tag = json
        .get("tag_name")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Yayınlanmış sürüm bulunamadı".to_string())?;
    let latest = tag.trim_start_matches(['v', 'V']).to_string();
    let current = current_ver.trim().trim_start_matches(['v', 'V']).to_string();

    // Dev fallback guard: Cargo.toml defaults to 2.0.0 when AETHER_VERSION is unset.
    if current == "2.0.0" && option_env!("AETHER_VERSION").is_none() {
        if !is_newer_version("2.0.0", &latest) {
            return Ok(None);
        }
    } else if !is_newer_version(&current, &latest) {
        return Ok(None);
    }

    let release_url = json
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or(RELEASES_PAGE_URL)
        .trim()
        .to_string();
    let notes = json
        .get("body")
        .and_then(|v| v.as_str())
        .map(truncate_notes)
        .unwrap_or_default();

    let assets: Vec<ReleaseAsset> = json
        .get("assets")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    let name = item.get("name")?.as_str()?.trim().to_string();
                    let download_url = item
                        .get("browser_download_url")?
                        .as_str()?
                        .trim()
                        .to_string();
                    if name.is_empty() || download_url.is_empty() {
                        return None;
                    }
                    Some(ReleaseAsset { name, download_url })
                })
                .collect()
        })
        .unwrap_or_default();

    let (chosen, mut can_self_update) = select_asset(&assets, current_platform());
    let (asset_name, download_url) = match chosen {
        Some(a) => {
            if can_self_update && !is_allowed_download_url(&a.download_url) {
                can_self_update = false;
            }
            (a.name, a.download_url)
        }
        None => (String::new(), String::new()),
    };

    Ok(Some(UpdateInfo {
        current,
        latest,
        tag,
        download_url,
        release_url,
        asset_name,
        notes,
        can_self_update,
    }))
}

#[allow(dead_code)]
pub async fn check_for_update(current_ver: &str, proxy_port: Option<u16>) -> Option<UpdateInfo> {
    check_for_update_detailed(current_ver, proxy_port)
        .await
        .ok()
        .flatten()
}

pub async fn apply_update_with_progress(
    info: &UpdateInfo,
    proxy_port: Option<u16>,
    progress: Option<Arc<UpdateProgress>>,
) -> Result<String, String> {
    if !info.can_self_update || info.download_url.is_empty() {
        open_release_page(&info.release_url);
        return Ok("İndirme sayfası açıldı.".into());
    }

    if !is_allowed_download_url(&info.download_url) {
        return Err("Güvenli olmayan indirme bağlantısı reddedildi.".into());
    }

    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::PermissionsExt;
        use std::os::unix::process::CommandExt;
        use std::path::PathBuf;

        let Some(appimage_os) = std::env::var_os("APPIMAGE").filter(|s| !s.is_empty()) else {
            open_release_page(&info.release_url);
            return Ok("İndirme sayfası açıldı.".into());
        };
        let appimage_path = PathBuf::from(&appimage_os);
        let mut new_os = appimage_os;
        new_os.push(".new");
        let new_path = PathBuf::from(new_os);

        download_to_file(&info.download_url, &new_path, proxy_port, progress.as_deref()).await?;

        if let Err(e) = verify_file_magic(&new_path, b"\x7fELF") {
            let _ = fs::remove_file(&new_path);
            return Err(format!("Geçersiz AppImage dosyası: {e}"));
        }

        if let Err(e) = fs::set_permissions(&new_path, fs::Permissions::from_mode(0o755)) {
            let _ = fs::remove_file(&new_path);
            return Err(format!("Çalıştırma izni verilemedi: {e}"));
        }

        if let Err(e) = fs::rename(&new_path, &appimage_path) {
            let _ = fs::remove_file(&new_path);
            return Err(format!("AppImage güncellenemedi: {e}"));
        }

        let mut cmd = Command::new(&appimage_path);
        cmd.arg("--update-restart")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        unsafe {
            cmd.pre_exec(|| {
                let _ = libc::setsid();
                Ok(())
            });
        }
        cmd.spawn()
            .map_err(|e| format!("Yeni sürüm başlatılamadı: {e}"))?;

        Ok("Güncelleme indirildi, yeniden başlatılıyor…".into())
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;

        let setup_path = std::env::temp_dir().join("aether-rs-update-setup.exe");
        download_to_file(&info.download_url, &setup_path, proxy_port, progress.as_deref()).await?;

        if let Err(e) = verify_file_magic(&setup_path, b"MZ") {
            let _ = fs::remove_file(&setup_path);
            return Err(format!("Geçersiz kurulum dosyası: {e}"));
        }

        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        Command::new(&setup_path)
            .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Kurulum başlatılamadı: {e}"))?;

        Ok("Kurulum başlatıldı…".into())
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = (proxy_port, progress);
        open_release_page(&info.release_url);
        Ok("İndirme sayfası açıldı.".into())
    }
}

#[allow(dead_code)]
pub async fn apply_update(info: &UpdateInfo, proxy_port: Option<u16>) -> Result<String, String> {
    apply_update_with_progress(info, proxy_port, None).await
}

pub fn open_release_page(url: &str) {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") {
        return;
    }
    if Url::parse(trimmed).is_err() {
        return;
    }
    if trimmed
        .chars()
        .any(|c| c.is_control() || matches!(c, '"' | '\'' | '&' | '|' | '<' | '>' | '^' | '`' | ' '))
    {
        return;
    }

    #[cfg(target_os = "linux")]
    {
        let _ = Command::new("xdg-open")
            .arg(trimmed)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let _ = Command::new("cmd")
            .args(["/C", "start", "", trimmed])
            .creation_flags(0x0800_0000)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = Command::new("open")
            .arg(trimmed)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_newer_version() {
        assert!(is_newer_version("1.2.60", "1.2.61"));
        assert!(is_newer_version("1.2.60", "v1.2.61"));
        assert!(is_newer_version("v1.9.9", "v1.10.0"));
        assert!(is_newer_version("1.2.60", "2.0.0"));
        assert!(!is_newer_version("1.2.61", "1.2.61"));
        assert!(!is_newer_version("1.2.62", "1.2.61"));
        // Dev fallback 2.0.0 is up-to-date vs 1.x releases, only superseded by >2.0.0
        assert!(!is_newer_version("2.0.0", "1.2.61"));
        assert!(is_newer_version("2.0.0", "2.0.1"));
        assert!(!is_newer_version("invalid", "1.2.61"));
        assert!(!is_newer_version("1.2.60", "invalid"));
    }

    #[test]
    fn test_select_asset() {
        let assets = vec![
            ReleaseAsset {
                name: "aether-rs-1.2.61-linux-amd64.AppImage".into(),
                download_url: "https://github.com/MuhammeDTayyiP0/aether-client/releases/download/v1.2.61/aether-rs-1.2.61-linux-amd64.AppImage".into(),
            },
            ReleaseAsset {
                name: "aether-rs-1.2.61-linux-amd64.deb".into(),
                download_url: "https://github.com/MuhammeDTayyiP0/aether-client/releases/download/v1.2.61/aether-rs-1.2.61-linux-amd64.deb".into(),
            },
            ReleaseAsset {
                name: "aether-rs-1.2.61-windows-setup.exe".into(),
                download_url: "https://github.com/MuhammeDTayyiP0/aether-client/releases/download/v1.2.61/aether-rs-1.2.61-windows-setup.exe".into(),
            },
        ];

        let (appimg, self_upd) = select_asset(&assets, TargetPlatform::LinuxAppImage);
        assert!(self_upd);
        assert_eq!(
            appimg.map(|a| a.name),
            Some("aether-rs-1.2.61-linux-amd64.AppImage".to_string())
        );

        let (deb, self_upd_deb) = select_asset(&assets, TargetPlatform::LinuxOther);
        assert!(!self_upd_deb);
        assert_eq!(
            deb.map(|a| a.name),
            Some("aether-rs-1.2.61-linux-amd64.deb".to_string())
        );

        let (win, self_upd_win) = select_asset(&assets, TargetPlatform::Windows);
        assert!(self_upd_win);
        assert_eq!(
            win.map(|a| a.name),
            Some("aether-rs-1.2.61-windows-setup.exe".to_string())
        );

        let (none_asset, self_upd_empty) = select_asset(&[], TargetPlatform::Windows);
        assert!(!self_upd_empty);
        assert!(none_asset.is_none());
    }

    #[test]
    fn test_allowed_download_url() {
        assert!(is_allowed_download_url(
            "https://github.com/MuhammeDTayyiP0/aether-client/releases/download/v1.2.61/a.AppImage"
        ));
        assert!(is_allowed_download_url(
            "https://objects.githubusercontent.com/github-production-release-asset-2e65be/file"
        ));
        assert!(is_allowed_download_url(
            "https://release-assets.githubusercontent.com/github-production-release-asset/file"
        ));
        assert!(!is_allowed_download_url(
            "http://github.com/MuhammeDTayyiP0/aether-client/releases/download/v1.2.61/a.AppImage"
        ));
        assert!(!is_allowed_download_url(
            "https://github.com.evil.example/file"
        ));
        assert!(!is_allowed_download_url("https://example.com/file"));
    }

    #[test]
    fn test_truncate_notes_utf8() {
        let short = "Hızlı düzeltme";
        assert_eq!(truncate_notes(short), short);

        let long = "Güncelleme notları: ".repeat(30);
        let truncated = truncate_notes(&long);
        assert!(truncated.ends_with('…'));
        assert!(truncated.chars().count() <= NOTES_MAX_CHARS);
    }
}
