use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD};
use base64::Engine;
use serde_json::{json, Map, Value};
use sha1::{Digest, Sha1};
use std::collections::{HashMap, HashSet};
use std::net::IpAddr;
use url::Url;

use crate::models::{NetworkInfo, Profile, ProfileMeta, Store, SubInfo, UplinkProxy, VpnSettings};

pub const DIRECT_DOMAINS: &[&str] = &["gov.tr", "edu.tr", "k12.tr"];
pub const NCSI_DOMAINS: &[&str] = &["msftconnecttest.com", "msftncsi.com"];
pub const PKEXEC_AUTH_MARKER: &str = "__AETHER_AUTH_OK__";

pub const SMART_TR_DOMAINS: &[&str] = &[
    "gov.tr",
    "edu.tr",
    "k12.tr",
    "com.tr",
    "org.tr",
    "net.tr",
    "bel.tr",
    "pol.tr",
    "tsk.tr",
    "turkiye.gov.tr",
    "ziraatbank.com.tr",
    "garantibbva.com.tr",
    "isbank.com.tr",
    "yapikredi.com.tr",
    "akbank.com",
    "vakifbank.com.tr",
    "halkbank.com.tr",
    "qnbfinansbank.com",
    "enpara.com",
    "papara.com",
    "sahibinden.com",
    "trendyol.com",
    "hepsiburada.com",
    "getir.com",
    "yemeksepeti.com",
    "migros.com.tr",
    "e-devlet.gov.tr",
    "turktelekom.com.tr",
    "turkcell.com.tr",
    "vodafone.com.tr",
];

pub const AD_BLOCK_DOMAINS: &[&str] = &[
    // Major ad networks & exchanges
    "doubleclick.net",
    "googlesyndication.com",
    "googleadservices.com",
    "google-analytics.com",
    "googletagmanager.com",
    "adservice.google.com",
    "pagead2.googlesyndication.com",
    "tpc.googlesyndication.com",
    "ads.google.com",
    "partner.googleadservices.com",
    "ads.facebook.com",
    "an.facebook.com",
    "pixel.facebook.com",
    "ads.instagram.com",
    "ads.twitter.com",
    "ads-api.twitter.com",
    "analytics.twitter.com",
    "analytics.tiktok.com",
    "ads.tiktok.com",
    "ads-sg.tiktok.com",
    "business-api.tiktok.com",
    "ads.reddit.com",
    "events.redditmedia.com",
    "ads.linkedin.com",
    "px.ads.linkedin.com",
    "ads.pinterest.com",
    "trk.pinterest.com",
    "ads.snapchat.com",
    "sc-static.net",
    "ads.yahoo.com",
    "analytics.yahoo.com",
    "advertising.com",
    "adnxs.com",
    "criteo.com",
    "criteo.net",
    "rubiconproject.com",
    "pubmatic.com",
    "openx.net",
    "casalemedia.com",
    "indexww.com",
    "bidswitch.net",
    "smartadserver.com",
    "adform.net",
    "adsrvr.org",
    "rlcdn.com",
    "sharethrough.com",
    "33across.com",
    "triplelift.com",
    "yieldmo.com",
    "media.net",
    "amazon-adsystem.com",
    "aax-us-east.amazon-adsystem.com",
    // Native/content recommendation & popups
    "taboola.com",
    "outbrain.com",
    "mgid.com",
    "revcontent.com",
    "zedo.com",
    "popads.net",
    "popcash.net",
    "propellerads.com",
    "exoclick.com",
    "juicyads.com",
    "trafficjunky.net",
    // Analytics, telemetry & attribution SDKs
    "scorecardresearch.com",
    "quantserve.com",
    "chartbeat.com",
    "chartbeat.net",
    "hotjar.com",
    "hotjar.io",
    "mixpanel.com",
    "amplitude.com",
    "segment.io",
    "segment.com",
    "branch.io",
    "adjust.com",
    "appsflyer.com",
    "app-measurement.com",
    "crashlytics.com",
    "flurry.com",
    "bugsnag.com",
    "clarity.ms",
    "bat.bing.com",
    "telemetry.microsoft.com",
    "vortex.data.microsoft.com",
    "watson.telemetry.microsoft.com",
    "mc.yandex.ru",
    "an.yandex.ru",
    "metric.gstatic.com",
    "omtrdc.net",
    "demdex.net",
    "everesttech.net",
    "krxd.net",
    "bluekai.com",
    "tapad.com",
    "moatads.com",
    "doubleverify.com",
    "adsafeprotected.com",
];

pub fn has_link_scheme(text: &str) -> bool {
    let low = text.trim().to_ascii_lowercase();
    low.starts_with("vless://")
        || low.starts_with("trojan://")
        || low.starts_with("vmess://")
        || low.starts_with("ss://")
        || low.starts_with("hy2://")
        || low.starts_with("hysteria2://")
        || low.starts_with("tuic://")
        || low.starts_with("wg://")
        || low.starts_with("wireguard://")
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (
                (bytes[i + 1] as char).to_digit(16),
                (bytes[i + 2] as char).to_digit(16),
            ) {
                out.push(((h << 4) | l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn parse_raw_query(raw_query: Option<&str>) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Some(q) = raw_query else {
        return map;
    };
    for pair in q.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        let key = percent_decode(k);
        let val = percent_decode(v);
        if !key.is_empty() {
            map.insert(key, val);
        }
    }
    map
}

pub fn decode_base64_flexible(raw: &str) -> Result<String, String> {
    let trimmed: String = raw.trim().chars().filter(|c| !c.is_whitespace()).collect();
    let bytes = STANDARD
        .decode(&trimmed)
        .or_else(|_| STANDARD_NO_PAD.decode(&trimmed))
        .or_else(|_| URL_SAFE.decode(&trimmed))
        .or_else(|_| URL_SAFE_NO_PAD.decode(&trimmed))
        .map_err(|e| format!("base64 cozulemedi: {e}"))?;
    String::from_utf8(bytes).map_err(|e| format!("utf8 hatasi: {e}"))
}

fn decode_base64_bytes_flexible(raw: &str) -> Result<Vec<u8>, String> {
    let trimmed: String = raw.trim().chars().filter(|c| !c.is_whitespace()).collect();
    STANDARD
        .decode(&trimmed)
        .or_else(|_| STANDARD_NO_PAD.decode(&trimmed))
        .or_else(|_| URL_SAFE.decode(&trimmed))
        .or_else(|_| URL_SAFE_NO_PAD.decode(&trimmed))
        .map_err(|e| format!("base64 cozulemedi: {e}"))
}

fn split_host_port(raw: &str, default_port: u16) -> Result<(String, u16), String> {
    let s = raw.trim().trim_end_matches('/');
    if s.is_empty() {
        return Err("sunucu adresi bos".into());
    }
    if let Some(rest) = s.strip_prefix('[') {
        let Some((host, tail)) = rest.split_once(']') else {
            return Err("gecersiz IPv6 adresi".into());
        };
        let port = if let Some(p) = tail.strip_prefix(':') {
            p.parse::<u16>().map_err(|_| "gecersiz port".to_string())?
        } else {
            default_port
        };
        if host.is_empty() || port == 0 {
            return Err("sunucu veya port eksik".into());
        }
        return Ok((host.to_string(), port));
    }
    if let Some((host, p)) = s.rsplit_once(':') {
        if !host.contains(':') {
            let port = p.parse::<u16>().map_err(|_| "gecersiz port".to_string())?;
            if host.is_empty() || port == 0 {
                return Err("sunucu veya port eksik".into());
            }
            return Ok((host.to_string(), port));
        }
    }
    Ok((s.to_string(), default_port))
}

fn parse_bool_flag(val: Option<&String>) -> bool {
    val.map(|s| {
        let l = s.trim().to_ascii_lowercase();
        l == "1" || l == "true" || l == "yes"
    })
    .unwrap_or(false)
}

pub fn is_reality(outbound: &Value) -> bool {
    outbound
        .pointer("/tls/reality/enabled")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

pub fn needs_xray(outbound: &Value) -> bool {
    if is_reality(outbound) {
        return true;
    }
    if outbound
        .pointer("/transport/type")
        .and_then(|v| v.as_str())
        == Some("xhttp")
    {
        return true;
    }
    if outbound.get("type").and_then(|v| v.as_str()) == Some("vless") {
        if let Some(enc) = outbound.get("encryption").and_then(|v| v.as_str()) {
            if !enc.is_empty() && enc != "none" {
                return true;
            }
        }
    }
    false
}

fn parse_pins(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    for part in raw.split(|c: char| c.is_whitespace() || c == ',' || c == ';') {
        let pin = part.trim().to_ascii_lowercase().replace(':', "");
        if pin.len() == 64
            && pin.chars().all(|c| c.is_ascii_hexdigit())
            && !out.contains(&pin)
        {
            out.push(pin);
        }
    }
    out
}

fn tls_block(sni: &str, net_type: &str, alpn_raw: Option<&str>, fp: Option<&str>, enabled: bool) -> Option<Value> {
    if !enabled {
        return None;
    }
    let alpn: Vec<String> = alpn_raw
        .map(|s| {
            s.split(',')
                .map(|x| x.trim().to_string())
                .filter(|x| !x.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let alpn = if !alpn.is_empty() {
        alpn
    } else if net_type == "grpc" {
        vec!["h2".into()]
    } else if net_type == "xhttp" {
        vec!["h2".into(), "http/1.1".into()]
    } else {
        vec!["http/1.1".into()]
    };
    Some(json!({
        "enabled": true,
        "server_name": sni,
        "insecure": false,
        "alpn": alpn,
        "utls": { "enabled": true, "fingerprint": fp.filter(|s| !s.is_empty()).unwrap_or("chrome") }
    }))
}

fn reality_tls_block(sni: &str, fp: Option<&str>, pbk: &str, sid: &str, spx: Option<&str>) -> Value {
    let mut reality = Map::new();
    reality.insert("enabled".into(), json!(true));
    reality.insert("public_key".into(), json!(pbk));
    reality.insert("short_id".into(), json!(sid));
    if let Some(s) = spx.map(|v| v.trim()).filter(|v| !v.is_empty()) {
        reality.insert("spider_x".into(), json!(s));
    }
    json!({
        "enabled": true,
        "server_name": sni,
        "utls": { "enabled": true, "fingerprint": fp.filter(|s| !s.is_empty()).unwrap_or("chrome") },
        "reality": Value::Object(reality)
    })
}

fn split_ws_early_data(raw_path: &str) -> (String, u32) {
    let p = if raw_path.is_empty() { "/" } else { raw_path };
    let Some(idx) = p.find('?') else {
        return (p.to_string(), 0);
    };
    let base = if idx == 0 { "/" } else { &p[..idx] };
    let query = &p[idx + 1..];
    let mut ed: u32 = 0;
    let mut rest = Vec::new();
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        if k == "ed" {
            if let Ok(n) = v.parse::<u32>() {
                if n > 0 {
                    ed = n.min(65536);
                    continue;
                }
            }
        }
        rest.push(pair);
    }
    if ed == 0 {
        return (p.to_string(), 0);
    }
    let final_path = if rest.is_empty() {
        base.to_string()
    } else {
        format!("{base}?{}", rest.join("&"))
    };
    (final_path, ed)
}

fn transport_block(
    net_type: &str,
    host: &str,
    path_val: Option<&str>,
    service_name: Option<&str>,
    mode: Option<&str>,
    extra: Option<Value>,
) -> Option<Value> {
    match net_type {
        "xhttp" => {
            let mut obj = Map::new();
            obj.insert("type".into(), json!("xhttp"));
            obj.insert("host".into(), json!(host));
            obj.insert("path".into(), json!(path_val.filter(|s| !s.is_empty()).unwrap_or("/")));
            obj.insert("mode".into(), json!(mode.filter(|s| !s.is_empty()).unwrap_or("packet-up")));
            if let Some(ex) = extra {
                if ex.is_object() {
                    obj.insert("extra".into(), ex);
                }
            }
            Some(Value::Object(obj))
        }
        "grpc" => Some(json!({
            "type": "grpc",
            "service_name": service_name.filter(|s| !s.is_empty()).unwrap_or("aether-grpc")
        })),
        "httpupgrade" => Some(json!({
            "type": "httpupgrade",
            "host": host,
            "path": path_val.filter(|s| !s.is_empty()).unwrap_or("/")
        })),
        "ws" => {
            let (path, ed) = split_ws_early_data(path_val.unwrap_or("/"));
            let mut obj = Map::new();
            obj.insert("type".into(), json!("ws"));
            obj.insert("path".into(), json!(path));
            obj.insert("headers".into(), json!({ "Host": host }));
            if ed > 0 {
                obj.insert("max_early_data".into(), json!(ed));
                obj.insert("early_data_header_name".into(), json!("Sec-WebSocket-Protocol"));
            }
            Some(Value::Object(obj))
        }
        _ => None,
    }
}

fn vmess_security(scy: &str) -> String {
    let low = scy.trim().to_ascii_lowercase();
    if low.is_empty() || low == "auto" || low == "aes-128-gcm" {
        "chacha20-poly1305".into()
    } else {
        low
    }
}

fn parse_shadowsocks(trimmed: &str) -> Result<(String, Value), String> {
    let raw = &trimmed[5..]; // strip "ss://"
    let (without_frag, frag) = match raw.split_once('#') {
        Some((a, b)) => (a, Some(percent_decode(b))),
        None => (raw, None),
    };
    let (main_part, _query) = match without_frag.split_once('?') {
        Some((a, b)) => (a, Some(b)),
        None => (without_frag, None),
    };

    let (method, password, server, port) = if let Some((userinfo, hostport)) = main_part.rsplit_once('@') {
        // SIP002: ss://base64(method:password)@host:port or plain method:password@host:port
        let decoded_ui = percent_decode(userinfo);
        let cred_str = if decoded_ui.contains(':') {
            decoded_ui
        } else {
            decode_base64_flexible(&decoded_ui)?
        };
        let (m, p) = cred_str
            .split_once(':')
            .ok_or_else(|| "shadowsocks method:password eksik".to_string())?;
        let (srv, prt) = split_host_port(hostport, 8388)?;
        (m.trim().to_string(), p.to_string(), srv, prt)
    } else {
        // Legacy: ss://base64(method:password@host:port)
        let decoded = decode_base64_flexible(main_part)?;
        let (cred_str, hostport) = decoded
            .rsplit_once('@')
            .ok_or_else(|| "shadowsocks @ eksik".to_string())?;
        let (m, p) = cred_str
            .split_once(':')
            .ok_or_else(|| "shadowsocks method:password eksik".to_string())?;
        let (srv, prt) = split_host_port(hostport, 8388)?;
        (m.trim().to_string(), p.to_string(), srv, prt)
    };

    if method.is_empty() || password.is_empty() || server.is_empty() || port == 0 {
        return Err("shadowsocks alanlari eksik".into());
    }

    let name = frag
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("{server} (ss)"));
    let ob = json!({
        "type": "shadowsocks",
        "tag": "proxy",
        "server": server,
        "server_port": port,
        "method": method,
        "password": password
    });
    Ok((name, ob))
}

fn parse_hysteria2(trimmed: &str) -> Result<(String, Value), String> {
    let u = Url::parse(trimmed).map_err(|e| format!("hysteria2 link gecersiz: {e}"))?;
    let password = match u.password() {
        Some(pw) => format!("{}:{}", percent_decode(u.username()), percent_decode(pw)),
        None => percent_decode(u.username()),
    };
    let server = u
        .host_str()
        .unwrap_or("")
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_string();
    let port = u.port().filter(|&p| p > 0).unwrap_or(443);
    if server.is_empty() || password.is_empty() {
        return Err("hysteria2 sunucu veya parola eksik".into());
    }
    let q = parse_raw_query(u.query());
    let sni = q
        .get("sni")
        .or_else(|| q.get("peer"))
        .filter(|s| !s.is_empty())
        .cloned()
        .unwrap_or_else(|| server.clone());
    let insecure = parse_bool_flag(q.get("insecure").or_else(|| q.get("allowInsecure")));
    let alpn: Vec<String> = q
        .get("alpn")
        .map(|s| {
            s.split(',')
                .map(|x| x.trim().to_string())
                .filter(|x| !x.is_empty())
                .collect()
        })
        .filter(|v: &Vec<String>| !v.is_empty())
        .unwrap_or_else(|| vec!["h3".into()]);
    let name = u
        .fragment()
        .map(percent_decode)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("{server} (hy2)"));

    let mut ob = Map::new();
    ob.insert("type".into(), json!("hysteria2"));
    ob.insert("tag".into(), json!("proxy"));
    ob.insert("server".into(), json!(server));
    ob.insert("server_port".into(), json!(port));
    ob.insert("password".into(), json!(password));
    ob.insert(
        "tls".into(),
        json!({
            "enabled": true,
            "server_name": sni,
            "insecure": insecure,
            "alpn": alpn
        }),
    );

    if let Some(obfs_type) = q.get("obfs").map(|s| s.trim()).filter(|s| !s.is_empty() && *s != "none") {
        let obfs_pw = q
            .get("obfs-password")
            .or_else(|| q.get("obfs_password"))
            .cloned()
            .unwrap_or_default();
        ob.insert(
            "obfs".into(),
            json!({
                "type": obfs_type,
                "password": obfs_pw
            }),
        );
    }
    if let Some(up) = q.get("upmbps").and_then(|s| s.parse::<u32>().ok()).filter(|&n| n > 0) {
        ob.insert("up_mbps".into(), json!(up));
    }
    if let Some(down) = q.get("downmbps").and_then(|s| s.parse::<u32>().ok()).filter(|&n| n > 0) {
        ob.insert("down_mbps".into(), json!(down));
    }

    Ok((name, Value::Object(ob)))
}

fn parse_tuic(trimmed: &str) -> Result<(String, Value), String> {
    let u = Url::parse(trimmed).map_err(|e| format!("tuic link gecersiz: {e}"))?;
    let uuid = percent_decode(u.username());
    let password = u.password().map(percent_decode).unwrap_or_default();
    let server = u
        .host_str()
        .unwrap_or("")
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_string();
    let port = u.port().filter(|&p| p > 0).unwrap_or(443);
    if server.is_empty() || uuid.is_empty() {
        return Err("tuic sunucu veya uuid eksik".into());
    }
    let q = parse_raw_query(u.query());
    let sni = q
        .get("sni")
        .or_else(|| q.get("peer"))
        .filter(|s| !s.is_empty())
        .cloned()
        .unwrap_or_else(|| server.clone());
    let congestion_control = q
        .get("congestion_control")
        .or_else(|| q.get("congestion"))
        .filter(|s| !s.is_empty())
        .cloned()
        .unwrap_or_else(|| "bbr".into());
    let udp_relay_mode = q
        .get("udp_relay_mode")
        .filter(|s| !s.is_empty())
        .cloned()
        .unwrap_or_else(|| "native".into());
    let insecure = parse_bool_flag(
        q.get("insecure")
            .or_else(|| q.get("allow_insecure"))
            .or_else(|| q.get("allowInsecure")),
    );
    let alpn: Vec<String> = q
        .get("alpn")
        .map(|s| {
            s.split(',')
                .map(|x| x.trim().to_string())
                .filter(|x| !x.is_empty())
                .collect()
        })
        .filter(|v: &Vec<String>| !v.is_empty())
        .unwrap_or_else(|| vec!["h3".into()]);
    let name = u
        .fragment()
        .map(percent_decode)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("{server} (tuic)"));

    let ob = json!({
        "type": "tuic",
        "tag": "proxy",
        "server": server,
        "server_port": port,
        "uuid": uuid,
        "password": password,
        "congestion_control": congestion_control,
        "udp_relay_mode": udp_relay_mode,
        "tls": {
            "enabled": true,
            "server_name": sni,
            "insecure": insecure,
            "alpn": alpn
        }
    });
    Ok((name, ob))
}

fn parse_wireguard(trimmed: &str) -> Result<(String, Value), String> {
    let scheme_end = trimmed.find("://").ok_or("wireguard link gecersiz")?;
    let rest = &trimmed[scheme_end + 3..];
    let (without_frag, frag) = match rest.split_once('#') {
        Some((a, b)) => (a, Some(percent_decode(b))),
        None => (rest, None),
    };
    let (authority, raw_query) = match without_frag.split_once('?') {
        Some((a, b)) => (a, Some(b)),
        None => (without_frag, None),
    };
    let (priv_raw, hostport) = authority
        .rsplit_once('@')
        .ok_or_else(|| "wireguard private key eksik".to_string())?;
    let private_key = percent_decode(priv_raw).trim().to_string();
    let (server, port) = split_host_port(hostport, 51820)?;
    if private_key.is_empty() || server.is_empty() {
        return Err("wireguard sunucu veya ozel anahtar eksik".into());
    }
    let q = parse_raw_query(raw_query);
    let public_key = q
        .get("publickey")
        .or_else(|| q.get("public_key"))
        .or_else(|| q.get("peer_public_key"))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "wireguard publickey eksik".to_string())?;

    let local_address: Vec<String> = q
        .get("address")
        .or_else(|| q.get("local_address"))
        .map(|raw| {
            raw.split(',')
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map(|entry| {
                    if entry.contains('/') {
                        entry.to_string()
                    } else if entry.contains(':') {
                        format!("{entry}/128")
                    } else {
                        format!("{entry}/32")
                    }
                })
                .collect()
        })
        .filter(|v: &Vec<String>| !v.is_empty())
        .unwrap_or_else(|| vec!["10.0.0.2/32".into()]);

    let mtu = q
        .get("mtu")
        .and_then(|s| s.trim().parse::<u16>().ok())
        .map(|m| m.clamp(1280, 1500))
        .unwrap_or(1408);

    let name = frag
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("{server} (wg)"));

    let mut ob = Map::new();
    ob.insert("type".into(), json!("wireguard"));
    ob.insert("tag".into(), json!("proxy"));
    ob.insert("server".into(), json!(server));
    ob.insert("server_port".into(), json!(port));
    ob.insert("local_address".into(), json!(local_address));
    ob.insert("private_key".into(), json!(private_key));
    ob.insert("peer_public_key".into(), json!(public_key));
    ob.insert("mtu".into(), json!(mtu));

    if let Some(psk) = q
        .get("presharedkey")
        .or_else(|| q.get("pre_shared_key"))
        .or_else(|| q.get("psk"))
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
    {
        ob.insert("pre_shared_key".into(), json!(psk));
    }

    if let Some(res_raw) = q.get("reserved").map(|s| s.trim()).filter(|s| !s.is_empty()) {
        let nums: Vec<u8> = res_raw
            .split(',')
            .filter_map(|p| p.trim().parse::<u8>().ok())
            .collect();
        if nums.len() == 3 {
            ob.insert("reserved".into(), json!(nums));
        } else if let Ok(bytes) = decode_base64_bytes_flexible(res_raw) {
            if bytes.len() == 3 {
                ob.insert("reserved".into(), json!(bytes));
            }
        }
    }

    Ok((name, Value::Object(ob)))
}

pub fn parse_link(link: &str) -> Result<(String, Value), String> {
    let trimmed = link.trim();
    let low = trimmed.to_ascii_lowercase();
    if low.starts_with("vmess://") {
        let raw = &trimmed[8..];
        let decoded = decode_base64_flexible(raw)?;
        let d: Value = serde_json::from_str(&decoded).map_err(|e| format!("vmess json: {e}"))?;
        let server = d.get("add").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        let id = d.get("id").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        if server.is_empty() || id.is_empty() {
            return Err("vmess sunucu veya id eksik".into());
        }
        let port = d
            .get("port")
            .and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())))
            .and_then(|p| u16::try_from(p).ok())
            .filter(|&p| p > 0)
            .unwrap_or(443);
        let aid = d
            .get("aid")
            .and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
            .unwrap_or(0);
        let net_type = d.get("net").and_then(|v| v.as_str()).unwrap_or("tcp").to_ascii_lowercase();
        let host = d
            .get("host")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(&server)
            .to_string();
        let sni = d
            .get("sni")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(&host)
            .to_string();
        let path_val = d.get("path").and_then(|v| v.as_str());
        let scy = d.get("scy").and_then(|v| v.as_str()).unwrap_or("auto");
        let name = d
            .get("ps")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("{server} (vmess)"));

        let mut ob = Map::new();
        ob.insert("type".into(), json!("vmess"));
        ob.insert("tag".into(), json!("proxy"));
        ob.insert("server".into(), json!(server));
        ob.insert("server_port".into(), json!(port));
        ob.insert("uuid".into(), json!(id));
        ob.insert("security".into(), json!(vmess_security(scy)));
        ob.insert("alter_id".into(), json!(aid));
        if let Some(tls) = tls_block(
            &sni,
            &net_type,
            d.get("alpn").and_then(|v| v.as_str()),
            d.get("fp").and_then(|v| v.as_str()),
            d.get("tls").and_then(|v| v.as_str()) == Some("tls"),
        ) {
            ob.insert("tls".into(), tls);
        }
        if let Some(tr) = transport_block(&net_type, &host, path_val, path_val, None, None) {
            ob.insert("transport".into(), tr);
        }
        return Ok((name, Value::Object(ob)));
    }

    if low.starts_with("vless://") || low.starts_with("trojan://") {
        let u = Url::parse(trimmed).map_err(|e| format!("link gecersiz: {e}"))?;
        let proto = u.scheme().to_ascii_lowercase();
        let cred = match u.password() {
            Some(pw) if proto == "trojan" => {
                format!("{}:{}", percent_decode(u.username()), percent_decode(pw))
            }
            _ => percent_decode(u.username()),
        };
        let server = u
            .host_str()
            .unwrap_or("")
            .trim_start_matches('[')
            .trim_end_matches(']')
            .to_string();
        let port = u.port().filter(|&p| p > 0).unwrap_or(443);
        if server.is_empty() || cred.is_empty() {
            return Err("sunucu veya kimlik eksik".into());
        }
        let q = parse_raw_query(u.query());
        let net_type = q
            .get("type")
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_else(|| "tcp".into());
        let host = q
            .get("host")
            .filter(|s| !s.is_empty())
            .cloned()
            .unwrap_or_else(|| server.clone());
        let sni = q
            .get("sni")
            .or_else(|| q.get("peer"))
            .filter(|s| !s.is_empty())
            .cloned()
            .unwrap_or_else(|| host.clone());
        let name = u
            .fragment()
            .map(percent_decode)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("{server} ({proto})"));

        let mut ob = Map::new();
        ob.insert("type".into(), json!(proto));
        ob.insert("tag".into(), json!("proxy"));
        ob.insert("server".into(), json!(server));
        ob.insert("server_port".into(), json!(port));
        if proto == "vless" {
            ob.insert("uuid".into(), json!(cred));
            ob.insert("packet_encoding".into(), json!("xudp"));
            if let Some(flow) = q.get("flow").filter(|s| !s.is_empty()) {
                ob.insert("flow".into(), json!(flow));
            }
            if let Some(enc) = q.get("encryption").map(|s| s.trim()).filter(|s| !s.is_empty() && *s != "none") {
                ob.insert("encryption".into(), json!(enc));
            }
        } else {
            ob.insert("password".into(), json!(cred));
        }

        let sec_default = if proto == "trojan" { "tls" } else { "none" };
        let security = q
            .get("security")
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_else(|| sec_default.into());
        if security == "reality" {
            let pbk = q.get("pbk").map(|s| s.trim()).unwrap_or("");
            if pbk.is_empty() {
                return Err("Reality linkinde pbk eksik".into());
            }
            let sid = q.get("sid").map(|s| s.trim()).unwrap_or("");
            let spx = q.get("spx").map(|s| s.as_str());
            ob.insert(
                "tls".into(),
                reality_tls_block(&sni, q.get("fp").map(|s| s.as_str()), pbk, sid, spx),
            );
        } else if let Some(tls) = tls_block(
            &sni,
            &net_type,
            q.get("alpn").map(|s| s.as_str()),
            q.get("fp").map(|s| s.as_str()),
            security == "tls",
        ) {
            ob.insert("tls".into(), tls);
        }

        let extra = q
            .get("extra")
            .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
            .filter(|v| v.is_object());
        if let Some(tr) = transport_block(
            &net_type,
            &host,
            q.get("path").map(|s| s.as_str()),
            q.get("serviceName").map(|s| s.as_str()),
            q.get("mode").map(|s| s.as_str()),
            extra,
        ) {
            ob.insert("transport".into(), tr);
        }

        let mut val = Value::Object(ob);
        if let Some(pcs) = q.get("pcs") {
            let pins = parse_pins(pcs);
            if needs_xray(&val) && !is_reality(&val) && !pins.is_empty() {
                if let Some(tls_obj) = val.get_mut("tls").and_then(|v| v.as_object_mut()) {
                    tls_obj.insert("pins".into(), json!(pins));
                }
            }
        }
        return Ok((name, val));
    }

    if low.starts_with("ss://") {
        return parse_shadowsocks(trimmed);
    }
    if low.starts_with("hy2://") || low.starts_with("hysteria2://") {
        return parse_hysteria2(trimmed);
    }
    if low.starts_with("tuic://") {
        return parse_tuic(trimmed);
    }
    if low.starts_with("wg://") || low.starts_with("wireguard://") {
        return parse_wireguard(trimmed);
    }

    Err("desteklenmeyen link".into())
}

pub fn make_profile(outbound: Value, name: String, source: &str, explicit_id: Option<String>) -> Profile {
    let proto = outbound
        .get("type")
        .and_then(|v| v.as_str())
        .unwrap_or("vless")
        .to_string();
    let net_type = if is_reality(&outbound) {
        "reality".to_string()
    } else if let Some(tr) = outbound.pointer("/transport/type").and_then(|v| v.as_str()) {
        tr.to_string()
    } else {
        match proto.as_str() {
            "hysteria2" | "tuic" => "quic".to_string(),
            "wireguard" => "wg".to_string(),
            "shadowsocks" => "ss".to_string(),
            _ => "tcp".to_string(),
        }
    };
    let server = outbound
        .get("server")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let cred = outbound
        .get("uuid")
        .or_else(|| outbound.get("password"))
        .or_else(|| outbound.get("private_key"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let encrypted = matches!(
        proto.as_str(),
        "vmess" | "shadowsocks" | "hysteria2" | "tuic" | "wireguard"
    ) || net_type == "reality"
        || (proto == "vless"
            && outbound
                .get("encryption")
                .and_then(|v| v.as_str())
                .map(|s| !s.is_empty() && s != "none")
                .unwrap_or(false));

    let id = explicit_id.unwrap_or_else(|| {
        let port = outbound
            .get("server_port")
            .and_then(|v| v.as_u64())
            .unwrap_or(443);
        let sni = outbound
            .pointer("/tls/server_name")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let host = outbound
            .pointer("/transport/host")
            .or_else(|| outbound.pointer("/transport/headers/Host"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let path = outbound
            .pointer("/transport/path")
            .or_else(|| outbound.pointer("/transport/service_name"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let enc = outbound
            .get("encryption")
            .or_else(|| outbound.get("method"))
            .or_else(|| outbound.get("peer_public_key"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let key = format!("{proto}|{net_type}|{server}|{port}|{sni}|{host}|{path}|{enc}|{cred}");
        let hash = hex::encode(Sha1::digest(key.as_bytes()));
        format!("p-{}", &hash[..12])
    });

    let display = if name.trim().is_empty() {
        server.clone()
    } else {
        name
    };

    Profile {
        id,
        name: display,
        domain: server.clone(),
        outbound,
        meta: ProfileMeta {
            proto,
            net: net_type,
            server,
            cred,
            encrypted,
        },
        source: source.to_string(),
        raw_uri: String::new(),
        sub_name: String::new(),
    }
}

pub fn normalize_subscription(input: &str, default_server: &str) -> Result<String, String> {
    let t = input.trim();
    if t.to_ascii_lowercase().starts_with("http://")
        || t.to_ascii_lowercase().starts_with("https://")
    {
        let mut u = Url::parse(t).map_err(|_| "Geçersiz abonelik adresi".to_string())?;
        u.set_fragment(None);
        let _ = u.set_scheme("https");
        let kept: Vec<(String, String)> = u
            .query_pairs()
            .filter(|(k, _)| k != "format")
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect();
        if kept.is_empty() {
            u.set_query(None);
        } else {
            let mut qp = u.query_pairs_mut();
            qp.clear();
            for (k, v) in kept {
                qp.append_pair(&k, &v);
            }
        }
        return Ok(u.to_string());
    }
    let stripped = t.trim_start_matches('/');
    let token = stripped
        .strip_prefix("sub/")
        .unwrap_or(stripped)
        .trim();
    let ok = token.len() >= 8
        && token.len() <= 64
        && token
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if !ok {
        return Err("Geçersiz abonelik kodu".into());
    }
    Ok(format!("https://{default_server}/sub/{token}"))
}

pub fn migrate_subscription_url(url: &str, default_server: &str, legacy_servers: &[&str]) -> String {
    if url.is_empty() || default_server.is_empty() {
        return url.to_string();
    }
    let Ok(mut u) = Url::parse(url) else {
        return url.to_string();
    };
    if let Some(host) = u.host_str() {
        if legacy_servers.iter().any(|l| l.eq_ignore_ascii_case(host)) {
            let _ = u.set_host(Some(default_server));
            return u.to_string();
        }
    }
    url.to_string()
}

pub fn parse_sub_userinfo(header: &str) -> Option<SubInfo> {
    let raw = header.trim();
    if raw.is_empty() {
        return None;
    }
    let mut upload = None;
    let mut download = None;
    let mut total = None;
    let mut expire = None;
    for part in raw.split(|c| c == ';' || c == ',') {
        let Some((k, v)) = part.split_once('=') else {
            continue;
        };
        let Ok(num) = v.trim().parse::<u64>() else {
            continue;
        };
        match k.trim().to_ascii_lowercase().as_str() {
            "upload" => upload = Some(num),
            "download" => download = Some(num),
            "total" => total = Some(num),
            "expire" => expire = Some(num),
            _ => {}
        }
    }
    if upload.is_none() && download.is_none() && total.is_none() && expire.is_none() {
        return None;
    }
    Some(SubInfo {
        upload: upload.unwrap_or(0),
        download: download.unwrap_or(0),
        total: total.unwrap_or(0),
        expire: expire.unwrap_or(0),
        ..SubInfo::default()
    })
}

pub fn is_coupon_code(input: &str) -> bool {
    let t = input.trim().to_ascii_uppercase();
    let bytes = t.as_bytes();
    if bytes.len() != 14 {
        return false;
    }
    &bytes[0..5] == b"AETH-"
        && bytes[9] == b'-'
        && bytes[5..9].iter().all(|b| b.is_ascii_alphanumeric())
        && bytes[10..14].iter().all(|b| b.is_ascii_alphanumeric())
}

pub fn parse_deep_link(input: &str) -> Option<String> {
    let raw = input.trim();
    if raw.len() < 9 || !raw[..9].eq_ignore_ascii_case("aether://") {
        return None;
    }
    let rest = &raw[9..];
    let (head, query) = match rest.split_once('?') {
        Some((h, q)) => (h, Some(q)),
        None => (rest, None),
    };
    let head = head.trim_start_matches('/');
    let mut parts = head.splitn(2, '/');
    let host = parts.next().unwrap_or("").to_ascii_lowercase();
    let tail = parts.next().unwrap_or("").trim();

    if host == "sub" {
        let val = percent_decode(tail).trim().to_string();
        if !val.is_empty() {
            return Some(val);
        }
    }
    if host == "import" || host == "sub" {
        if let Some(q) = query {
            let map = parse_raw_query(Some(q));
            if let Some(val) = map
                .get("url")
                .or_else(|| map.get("token"))
                .or_else(|| map.get("code"))
            {
                let trimmed = val.trim();
                if !trimmed.is_empty() {
                    return Some(trimmed.to_string());
                }
            }
        }
    }
    None
}

pub fn parse_devices_header(raw: &str) -> Option<(u32, u32)> {
    let (u, m) = raw.trim().split_once('/')?;
    let used = u.trim().parse::<u32>().ok()?;
    let max = m.trim().parse::<u32>().ok()?;
    Some((used, max))
}

fn is_valid_mirror_host(host: &str) -> bool {
    let h = host.trim().to_ascii_lowercase();
    if h.len() < 4 || h.len() > 253 || !h.contains('.') {
        return false;
    }
    if h.starts_with('.') || h.ends_with('.') || h.contains("..") {
        return false;
    }
    h.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
}

pub fn parse_mirrors_list(items: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for item in items {
        let clean = item
            .trim()
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .split('/')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        if is_valid_mirror_host(&clean) && !out.contains(&clean) {
            out.push(clean);
            if out.len() >= 10 {
                break;
            }
        }
    }
    out
}

pub fn parse_mirrors_str(raw: &str) -> Vec<String> {
    let parts: Vec<String> = raw
        .split(|c: char| c == ',' || c == ';' || c.is_whitespace())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    parse_mirrors_list(&parts)
}

pub fn parse_aether_headers(headers: &HashMap<String, String>, info: &mut SubInfo) {
    for (k, v) in headers {
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim();
        match key.as_str() {
            "x-aether-speedlimit" => {
                if let Some(n) = val.parse::<u64>().ok().or_else(|| {
                    val.parse::<f64>()
                        .ok()
                        .filter(|f| f.is_finite() && *f >= 0.0)
                        .map(|f| f.round() as u64)
                }) {
                    info.speed_limit_mbps = n;
                }
            }
            "x-aether-warp" => {
                let m = val.to_ascii_lowercase();
                if matches!(m.as_str(), "off" | "domains" | "all" | "cloudflare") {
                    info.warp_mode = m;
                }
            }
            "x-aether-warp-server" => {
                let m = val.to_ascii_lowercase();
                if matches!(m.as_str(), "off" | "domains" | "all" | "cloudflare") {
                    info.server_warp_mode = m;
                }
            }
            "x-aether-warp-user" => {
                let m = val.to_ascii_lowercase();
                if m == "off" || m == "false" || m == "0" {
                    info.warp_enabled = false;
                } else if m == "on" || m == "true" || m == "1" {
                    info.warp_enabled = true;
                }
            }
            "x-aether-user" => {
                if val.is_empty() {
                    info.user_name.clear();
                } else if let Ok(dec) = decode_base64_flexible(val) {
                    info.user_name = dec.trim().to_string();
                }
            }
            "x-aether-notice" => {
                if val.is_empty() {
                    info.notice.clear();
                } else if let Ok(dec) = decode_base64_flexible(val) {
                    info.notice = dec.trim().to_string();
                }
            }
            "x-aether-plan" => {
                if val.is_empty() {
                    info.plan.clear();
                } else if let Ok(dec) = decode_base64_flexible(val) {
                    info.plan = dec.trim().to_string();
                }
            }
            "x-aether-devices" => {
                if let Some((used, max)) = parse_devices_header(val) {
                    info.devices_used = used;
                    info.max_devices = max;
                }
            }
            "x-aether-mirrors" => {
                info.mirrors = parse_mirrors_str(val);
            }
            "x-aether-status" => {
                let s = val.to_ascii_lowercase();
                if matches!(
                    s.as_str(),
                    "active" | "akk" | "quota" | "expired" | "suspended" | "device_limit"
                ) {
                    info.status = s;
                }
            }
            "x-aether-quota-reset" | "x-aether-quotareset" => {
                let r = val.to_ascii_lowercase();
                if matches!(r.as_str(), "none" | "daily" | "monthly") {
                    info.quota_reset = r;
                }
            }
            _ => {}
        }
    }
}

pub fn parse_subscription_meta(body: &str) -> Option<SubInfo> {
    let trimmed = body.trim_start_matches('\u{FEFF}').trim();
    if !trimmed.starts_with('{') {
        return None;
    }
    let j: Value = serde_json::from_str(trimmed).ok()?;
    let has_usage = j.get("quotaGb").is_some()
        || j.get("usedBytes").is_some()
        || j.get("expiry").is_some();
    let has_aether = j.get("speedLimitMbps").is_some()
        || j.get("warpMode").is_some()
        || j.get("notice").is_some()
        || j.get("user").is_some()
        || j.get("status").is_some()
        || j.get("quotaReset").is_some()
        || j.get("plan").is_some()
        || j.get("devicesUsed").is_some()
        || j.get("maxDevices").is_some()
        || j.get("mirrors").is_some();
    if !has_usage && !has_aether {
        return None;
    }

    let mut info = SubInfo::default();
    if has_usage {
        info.download = j.get("usedBytes").and_then(|v| v.as_u64()).unwrap_or(0);
        let quota_gb = j.get("quotaGb").and_then(|v| v.as_f64()).unwrap_or(0.0);
        info.total = (quota_gb.max(0.0) * 1024.0 * 1024.0 * 1024.0) as u64;
        info.expire = j
            .get("expiry")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .and_then(|d| {
                chrono::DateTime::parse_from_rfc3339(d)
                    .or_else(|_| {
                        chrono::DateTime::parse_from_rfc3339(&format!("{d}T23:59:59+03:00"))
                    })
                    .ok()
                    .map(|dt| dt.timestamp().max(0) as u64)
            })
            .unwrap_or(0);
    }
    if let Some(sp) = j.get("speedLimitMbps").and_then(|v| {
        v.as_u64().or_else(|| {
            v.as_f64()
                .filter(|f| f.is_finite() && *f >= 0.0)
                .map(|f| f.round() as u64)
        })
    }) {
        info.speed_limit_mbps = sp;
    }
    if let Some(w) = j.get("warpMode").and_then(|v| v.as_str()) {
        let m = w.trim().to_ascii_lowercase();
        if matches!(m.as_str(), "off" | "domains" | "all" | "cloudflare") {
            info.warp_mode = m;
        }
    }
    if let Some(n) = j.get("notice").and_then(|v| v.as_str()) {
        info.notice = n.trim().to_string();
    }
    if let Some(u) = j.get("user").and_then(|v| v.as_str()) {
        info.user_name = u.trim().to_string();
    }
    if let Some(p) = j.get("plan").and_then(|v| v.as_str()) {
        info.plan = p.trim().to_string();
    }
    if let Some(du) = j.get("devicesUsed").and_then(|v| v.as_u64()) {
        info.devices_used = du.min(u32::MAX as u64) as u32;
    }
    if let Some(md) = j.get("maxDevices").and_then(|v| v.as_u64()) {
        info.max_devices = md.min(u32::MAX as u64) as u32;
    }
    if let Some(arr) = j.get("mirrors").and_then(|v| v.as_array()) {
        let raw_list: Vec<String> = arr
            .iter()
            .filter_map(|v| v.as_str().map(|s| s.to_string()))
            .collect();
        info.mirrors = parse_mirrors_list(&raw_list);
    }
    if let Some(st) = j.get("status").and_then(|v| v.as_str()) {
        let s = st.trim().to_ascii_lowercase();
        if matches!(
            s.as_str(),
            "active" | "akk" | "quota" | "expired" | "suspended" | "device_limit"
        ) {
            info.status = s;
        }
    }
    if let Some(qr) = j.get("quotaReset").and_then(|v| v.as_str()) {
        let r = qr.trim().to_ascii_lowercase();
        if matches!(r.as_str(), "none" | "daily" | "monthly") {
            info.quota_reset = r;
        }
    }
    Some(info)
}

fn extract_node_link(n: &Value) -> Option<&str> {
    n.get("uri")
        .or_else(|| n.get("link"))
        .or_else(|| n.get("vless"))
        .or_else(|| n.get("trojan"))
        .or_else(|| n.get("vmess"))
        .or_else(|| n.get("ss"))
        .or_else(|| n.get("shadowsocks"))
        .or_else(|| n.get("hy2"))
        .or_else(|| n.get("hysteria2"))
        .or_else(|| n.get("tuic"))
        .or_else(|| n.get("wg"))
        .or_else(|| n.get("wireguard"))
        .and_then(|v| v.as_str())
}

pub fn parse_subscription(text: &str) -> Result<Vec<Profile>, String> {
    let mut t = text.trim_start_matches('\u{FEFF}').trim().to_string();
    if t.is_empty() {
        return Err("abonelik bos".into());
    }
    if !t.starts_with('{') && !t.starts_with('[') && !t.contains("://") {
        if let Ok(dec) = decode_base64_flexible(&t) {
            if dec.contains("://") {
                t = dec.trim_start_matches('\u{FEFF}').trim().to_string();
            }
        }
    }
    let links: Vec<String> = if t.starts_with('{') || t.starts_with('[') {
        let j: Value = serde_json::from_str(&t).map_err(|e| format!("abonelik json: {e}"))?;
        if let Some(arr) = j.get("links").and_then(|v| v.as_array()) {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        } else if let Some(arr) = j.get("nodes").and_then(|v| v.as_array()) {
            arr.iter()
                .filter_map(|n| extract_node_link(n).map(|s| s.to_string()))
                .collect()
        } else if let Some(arr) = j.as_array() {
            arr.iter()
                .filter_map(|n| {
                    n.as_str()
                        .or_else(|| extract_node_link(n))
                        .map(|s| s.to_string())
                })
                .collect()
        } else {
            return Err("abonelik bicimi taninmadi".into());
        }
    } else {
        t.lines().map(|s| s.to_string()).collect()
    };

    let mut profiles = Vec::new();
    let mut seen = HashSet::new();
    for l in links {
        let s = l.trim();
        if !has_link_scheme(s) {
            continue;
        }
        if let Ok((name, ob)) = parse_link(s) {
            let mut p = make_profile(ob, name, "remote", None);
            p.raw_uri = s.to_string();
            if seen.insert(p.id.clone()) {
                profiles.push(p);
            }
        }
    }
    if profiles.is_empty() {
        return Err("abonelikte desteklenen hat yok".into());
    }
    Ok(profiles)
}

pub fn pick_profile<'a>(
    store: &'a Store,
    id: &str,
    transport: &str,
    prefer_encrypted: bool,
) -> Result<&'a Profile, String> {
    let base = store
        .profiles
        .iter()
        .find(|p| p.id == id)
        .ok_or_else(|| "Düğüm yok".to_string())?;
    let want = match transport {
        "xh" => Some("xhttp"),
        "direct" => Some("reality"),
        "upg" => Some("httpupgrade"),
        "ws" => Some("ws"),
        "grpc" => Some("grpc"),
        _ => None,
    };
    let Some(want) = want else {
        return Ok(base);
    };
    if base.meta.net == want {
        return Ok(base);
    }
    if want == "reality" {
        return store
            .profiles
            .iter()
            .find(|p| p.meta.net == "reality" && p.meta.cred == base.meta.cred)
            .or_else(|| store.profiles.iter().find(|p| p.meta.net == "reality"))
            .ok_or_else(|| {
                "Abonelikte Direkt IP (Reality) hattı yok; panelden sunucu IP'sini girin.".into()
            });
    }
    if want == "xhttp" {
        return store
            .profiles
            .iter()
            .find(|p| p.meta.net == "xhttp" && p.meta.cred == base.meta.cred)
            .or_else(|| store.profiles.iter().find(|p| p.meta.net == "xhttp"))
            .ok_or_else(|| "Bu düğüm için XHTTP hattı yok; listeden başka bir hat seçin.".into());
    }
    let same: Vec<&Profile> = store
        .profiles
        .iter()
        .filter(|p| p.meta.cred == base.meta.cred && p.meta.net == want)
        .collect();
    if prefer_encrypted {
        if let Some(enc) = same.iter().find(|p| p.meta.encrypted) {
            return Ok(*enc);
        }
    }
    if let Some(exact) = same
        .iter()
        .find(|p| p.meta.proto == base.meta.proto && p.meta.server == base.meta.server)
    {
        return Ok(*exact);
    }
    if base.meta.net == "reality" {
        if let Some(p) = same.iter().find(|p| p.meta.encrypted).or_else(|| same.first()) {
            return Ok(*p);
        }
    }
    Err(format!(
        "Bu düğüm için {} hattı yok; listeden başka bir hat seçin.",
        transport.to_uppercase()
    ))
}

#[allow(dead_code)]
pub fn fallback_candidates(store: &Store, base_id: &str, mitm: bool) -> Vec<Profile> {
    let Some(base) = store.profiles.iter().find(|p| p.id == base_id) else {
        return Vec::new();
    };
    let score = |p: &Profile| -> u8 {
        let enc: u8 = if p.meta.encrypted { 0 } else { 10 };
        if mitm {
            match p.meta.net.as_str() {
                "xhttp" => 1 + enc,
                "httpupgrade" => 2 + enc,
                "ws" => 3 + enc,
                "grpc" => 4 + enc,
                _ => 99,
            }
        } else {
            match p.meta.net.as_str() {
                "reality" => 1,
                "xhttp" => 2 + enc,
                "httpupgrade" => 3 + enc,
                "ws" => 4 + enc,
                "grpc" => 5 + enc,
                _ => 50,
            }
        }
    };
    let mut rest: Vec<Profile> = store
        .profiles
        .iter()
        .filter(|p| p.meta.cred == base.meta.cred && p.id != base.id)
        .cloned()
        .collect();
    rest.sort_by_key(|p| score(p));
    let mut out = vec![base.clone()];
    out.extend(rest);
    out
}

/// Smart automatic route ranking across all profiles (used when "Automatic / Best Route" is active).
/// Prioritizes inner-encrypted XHTTP on MITM networks, or Reality/fast protocols on normal networks.
/// If `preferred_id` (e.g., fastest pinged profile) is present, it is promoted to the top when safe.
pub fn smart_auto_candidates(store: &Store, preferred_id: Option<&str>, mitm: bool) -> Vec<Profile> {
    if store.profiles.is_empty() {
        return Vec::new();
    }
    let score = |p: &Profile| -> u8 {
        let enc: u8 = if p.meta.encrypted { 0 } else { 10 };
        if mitm {
            match p.meta.net.as_str() {
                "xhttp" => 1 + enc,
                "httpupgrade" => 2 + enc,
                "ws" => 3 + enc,
                "grpc" => 4 + enc,
                _ => 99,
            }
        } else {
            match p.meta.net.as_str() {
                "reality" => 1,
                "xhttp" => 2 + enc,
                "httpupgrade" => 3 + enc,
                "quic" | "wg" => 4,
                "ws" => 5 + enc,
                "grpc" => 6 + enc,
                _ => 40,
            }
        }
    };
    let mut ranked: Vec<Profile> = store.profiles.clone();
    ranked.sort_by_key(|p| {
        let is_pref = preferred_id.map(|id| id == p.id).unwrap_or(false) && (!mitm || p.meta.encrypted);
        let pref_rank = if is_pref { 0u8 } else { 1u8 };
        (pref_rank, score(p))
    });
    ranked
}

pub fn parse_bypass_apps(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for token in raw.split(|c: char| c == ',' || c == ';' || c == '\n' || c == '\r') {
        let cleaned = token.trim().trim_matches('"').trim_matches('\'').trim();
        if cleaned.is_empty() {
            continue;
        }
        let key = cleaned.to_ascii_lowercase();
        if seen.insert(key) {
            out.push(cleaned.to_string());
        }
    }
    out
}

pub fn format_bypass_cidrs(ips: &[String], ipv6: bool) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for raw in ips {
        let Ok(ip) = raw.trim().parse::<IpAddr>() else {
            continue;
        };
        let cidr = match ip {
            IpAddr::V4(v4) => {
                if v4.is_loopback() || v4.is_unspecified() {
                    continue;
                }
                format!("{v4}/32")
            }
            IpAddr::V6(v6) => {
                if !ipv6 || v6.is_loopback() || v6.is_unspecified() {
                    continue;
                }
                format!("{v6}/128")
            }
        };
        if seen.insert(cidr.clone()) {
            out.push(cidr);
        }
    }
    out
}

pub fn parse_bypass_entries(raw: &str) -> (Vec<String>, Vec<String>) {
    let mut domains = Vec::new();
    let mut cidrs = Vec::new();
    let mut seen_d = HashSet::new();
    let mut seen_c = HashSet::new();

    for token in raw.split(|c: char| c == ',' || c == ';' || c.is_whitespace()) {
        let mut s = token.trim().to_ascii_lowercase();
        if s.is_empty() {
            continue;
        }
        if let Some(rest) = s.strip_prefix("https://").or_else(|| s.strip_prefix("http://")) {
            s = rest.to_string();
        }
        if let Some((ip_part, prefix_part)) = s.split_once('/') {
            if let (Ok(ip), Ok(prefix)) = (ip_part.parse::<IpAddr>(), prefix_part.parse::<u8>()) {
                let valid = match ip {
                    IpAddr::V4(_) => prefix <= 32,
                    IpAddr::V6(_) => prefix <= 128,
                };
                if valid {
                    let cidr = format!("{ip}/{prefix}");
                    if seen_c.insert(cidr.clone()) {
                        cidrs.push(cidr);
                    }
                    continue;
                }
            }
            // Strip URL path if it wasn't a CIDR
            s = ip_part.to_string();
        }
        if let Ok(ip) = s.parse::<IpAddr>() {
            let cidr = match ip {
                IpAddr::V4(v4) => format!("{v4}/32"),
                IpAddr::V6(v6) => format!("{v6}/128"),
            };
            if seen_c.insert(cidr.clone()) {
                cidrs.push(cidr);
            }
            continue;
        }
        let cleaned = s.trim_start_matches("*.").trim_start_matches('.').trim();
        if !cleaned.is_empty()
            && cleaned
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
        {
            if seen_d.insert(cleaned.to_string()) {
                domains.push(cleaned.to_string());
            }
        }
    }
    (domains, cidrs)
}

fn build_remote_dns_server(settings: &VpnSettings) -> Option<Value> {
    match settings.dns_preset.as_str() {
        "google" => Some(json!({ "type": "https", "tag": "remote", "server": "8.8.8.8", "detour": "proxy" })),
        "quad9" => Some(json!({ "type": "https", "tag": "remote", "server": "9.9.9.9", "detour": "proxy" })),
        "system" => None,
        "custom" => {
            let raw = settings.custom_dns.trim();
            if raw.to_ascii_lowercase().starts_with("https://") {
                if let Ok(u) = Url::parse(raw) {
                    if let Some(host) = u.host_str().filter(|h| !h.is_empty()) {
                        let mut m = Map::new();
                        m.insert("type".into(), json!("https"));
                        m.insert("tag".into(), json!("remote"));
                        m.insert("server".into(), json!(host));
                        if let Some(p) = u.port() {
                            m.insert("server_port".into(), json!(p));
                        }
                        let path = u.path();
                        if !path.is_empty() && path != "/" && path != "/dns-query" {
                            m.insert("path".into(), json!(path));
                        }
                        m.insert("detour".into(), json!("proxy"));
                        return Some(Value::Object(m));
                    }
                }
            } else if !raw.is_empty() {
                if let Ok((host, port)) = split_host_port(raw, 53) {
                    if host.parse::<IpAddr>().is_ok() {
                        let mut m = Map::new();
                        m.insert("type".into(), json!("udp"));
                        m.insert("tag".into(), json!("remote"));
                        m.insert("server".into(), json!(host));
                        if port != 53 {
                            m.insert("server_port".into(), json!(port));
                        }
                        m.insert("detour".into(), json!("proxy"));
                        return Some(Value::Object(m));
                    }
                }
            }
            Some(json!({ "type": "https", "tag": "remote", "server": "1.1.1.1", "detour": "proxy" }))
        }
        _ => Some(json!({ "type": "https", "tag": "remote", "server": "1.1.1.1", "detour": "proxy" })),
    }
}

pub struct CoreConfigOpts<'a> {
    pub tun: bool,
    pub insecure: bool,
    pub uplink: Option<&'a UplinkProxy>,
    pub local_port: u16,
    pub xray_port: u16,
    pub xray_process: &'a str,
    pub xray_path: &'a str,
    pub ipv6: bool,
    pub bypass_ips: &'a [String],
    pub api_port: u16,
    pub api_secret: &'a str,
    pub settings: VpnSettings,
}

pub fn build_core_config(outbound: &Value, opts: &CoreConfigOpts) -> Value {
    let via_xray = needs_xray(outbound);
    let ob = if via_xray {
        json!({
            "type": "socks",
            "tag": "proxy",
            "server": "127.0.0.1",
            "server_port": opts.xray_port,
            "version": "5",
            "udp_fragment": true
        })
    } else {
        let mut copy = outbound.clone();
        if let Some(m) = copy.as_object_mut() {
            m.insert("tag".into(), json!("proxy"));
            if !is_reality(&Value::Object(m.clone())) {
                if let Some(tls) = m.get_mut("tls").and_then(|v| v.as_object_mut()) {
                    let prev_insecure = tls.get("insecure").and_then(|v| v.as_bool()).unwrap_or(false);
                    tls.insert("insecure".into(), json!(opts.insecure || prev_insecure));
                }
            }
            if opts.uplink.is_some() {
                m.insert("detour".into(), json!("uplink"));
            }
        }
        copy
    };

    let mut outbounds = vec![ob, json!({ "type": "direct", "tag": "direct" })];
    if let (Some(up), false) = (opts.uplink, via_xray) {
        outbounds.push(json!({
            "type": "http",
            "tag": "uplink",
            "server": up.server,
            "server_port": up.server_port
        }));
    }

    let (custom_domains, custom_cidrs) = parse_bypass_entries(&opts.settings.bypass_domains);
    let custom_apps = parse_bypass_apps(&opts.settings.bypass_apps);
    let mode = opts.settings.routing_mode.as_str();
    let mut direct_suffixes: Vec<String> = match mode {
        "smart_tr" => SMART_TR_DOMAINS.iter().map(|s| (*s).to_string()).collect(),
        "bypass" => DIRECT_DOMAINS.iter().map(|s| (*s).to_string()).collect(),
        _ => vec!["msftconnecttest.com".to_string(), "msftncsi.com".to_string()],
    };
    let apply_custom_bypass = mode == "smart_tr" || mode == "bypass";
    if apply_custom_bypass {
        for d in custom_domains {
            if !direct_suffixes.iter().any(|existing| existing == &d) {
                direct_suffixes.push(d);
            }
        }
    }

    let ipv6_traffic_enabled = opts.settings.ipv6_enabled;
    let dns_strategy = if ipv6_traffic_enabled {
        "prefer_ipv4"
    } else {
        "ipv4_only"
    };

    let mut rules = vec![
        json!({ "action": "sniff" }),
        json!({ "ip_is_private": true, "outbound": "direct" }),
        json!({ "domain_suffix": direct_suffixes, "outbound": "direct" }),
    ];
    if apply_custom_bypass && !custom_cidrs.is_empty() {
        rules.push(json!({ "ip_cidr": custom_cidrs, "outbound": "direct" }));
    }
    let mut find_process = false;
    if !custom_apps.is_empty() {
        find_process = true;
        rules.push(json!({ "process_name": custom_apps, "outbound": "direct" }));
    }
    if opts.settings.block_ads {
        rules.push(json!({ "domain_suffix": AD_BLOCK_DOMAINS, "action": "reject" }));
    }

    let is_xhttp = outbound.pointer("/transport/type").and_then(|v| v.as_str()) == Some("xhttp");
    let is_udp_tunnel = matches!(
        outbound.get("type").and_then(|v| v.as_str()),
        Some("hysteria2" | "tuic" | "wireguard")
    );
    if (opts.tun && !is_udp_tunnel) || is_xhttp {
        rules.push(json!({ "network": "udp", "port": 443, "action": "reject" }));
    }

    let listen_addr = if opts.settings.allow_lan {
        "0.0.0.0"
    } else {
        "127.0.0.1"
    };
    let mut inbounds = vec![json!({
        "type": "mixed",
        "tag": "mixed-in",
        "listen": listen_addr,
        "listen_port": opts.local_port
    })];

    let mut direct_hosts = Vec::new();
    if let Some(srv) = outbound.get("server").and_then(|v| v.as_str()) {
        if !srv.is_empty() && srv.parse::<IpAddr>().is_err() {
            direct_hosts.push(srv.to_string());
        }
    }
    if let Some(up) = opts.uplink {
        if !up.server.is_empty()
            && up.server.parse::<IpAddr>().is_err()
            && !direct_hosts.contains(&up.server)
        {
            direct_hosts.push(up.server.clone());
        }
    }

    let mut dns = if opts.tun {
        Value::Null
    } else {
        let mut proxy_dns_rules = vec![
            json!({ "domain_suffix": direct_suffixes, "server": "local" }),
        ];
        if !direct_hosts.is_empty() {
            proxy_dns_rules.insert(0, json!({ "domain": direct_hosts, "server": "local" }));
        }
        if opts.settings.block_ads {
            proxy_dns_rules.push(json!({
                "domain_suffix": AD_BLOCK_DOMAINS,
                "action": "predefined",
                "rcode": "NXDOMAIN"
            }));
        }
        if !ipv6_traffic_enabled {
            proxy_dns_rules.push(json!({ "query_type": "AAAA", "action": "predefined", "rcode": "NOERROR" }));
        }
        let mut proxy_dns_servers = Vec::new();
        let proxy_final_dns = if let Some(remote_srv) = build_remote_dns_server(&opts.settings) {
            proxy_dns_servers.push(remote_srv);
            "remote"
        } else {
            "local"
        };
        proxy_dns_servers.push(json!({ "type": "local", "tag": "local", "prefer_go": true }));

        json!({
            "servers": proxy_dns_servers,
            "rules": proxy_dns_rules,
            "final": proxy_final_dns,
            "strategy": dns_strategy
        })
    };

    if opts.tun {
        let tun_address = if opts.ipv6 {
            json!(["172.19.0.1/30", "fdfe:dcba:9876::1/126"])
        } else {
            json!(["172.19.0.1/30"])
        };
        let mut all_bypass: Vec<String> = opts.bypass_ips.to_vec();
        if let Some(up) = opts.uplink {
            if up.server.parse::<IpAddr>().is_ok() {
                all_bypass.push(up.server.clone());
            }
        } else if let Some(srv) = outbound.get("server").and_then(|v| v.as_str()) {
            if srv.parse::<IpAddr>().is_ok() {
                all_bypass.push(srv.to_string());
            }
        }
        let bypass_cidrs = format_bypass_cidrs(&all_bypass, opts.ipv6);

        let tun_iface = if cfg!(target_os = "windows") {
            "Aether VPN"
        } else {
            "aether-tun"
        };
        let mtu = opts.settings.tun_mtu.clamp(1280, 1500);
        let mut tun_ib = Map::new();
        tun_ib.insert("type".into(), json!("tun"));
        tun_ib.insert("tag".into(), json!("tun-in"));
        tun_ib.insert("interface_name".into(), json!(tun_iface));
        tun_ib.insert("address".into(), tun_address);
        tun_ib.insert("mtu".into(), json!(mtu));
        tun_ib.insert("auto_route".into(), json!(true));
        tun_ib.insert("strict_route".into(), json!(true));
        // Always use `gvisor` stack: `mixed`/`system` injects TUN TCP into kernel INPUT chain,
        // which UFW / firewalld (Linux) and Windows Firewall silently drop by default.
        tun_ib.insert("stack".into(), json!("gvisor"));
        if !bypass_cidrs.is_empty() {
            tun_ib.insert("route_exclude_address".into(), json!(bypass_cidrs));
        }
        inbounds.insert(0, Value::Object(tun_ib));

        let mut direct_hosts = Vec::new();
        if let Some(srv) = outbound.get("server").and_then(|v| v.as_str()) {
            if !srv.is_empty() && srv.parse::<IpAddr>().is_err() {
                direct_hosts.push(srv.to_string());
            }
        }
        if let Some(up) = opts.uplink {
            if !up.server.is_empty()
                && up.server.parse::<IpAddr>().is_err()
                && !direct_hosts.contains(&up.server)
            {
                direct_hosts.push(up.server.clone());
            }
        }
        let mut dns_rules = vec![
            json!({ "domain_suffix": direct_suffixes, "server": "local" }),
            json!({ "domain_suffix": NCSI_DOMAINS, "server": "local" }),
        ];
        if opts.settings.block_ads {
            dns_rules.push(json!({
                "domain_suffix": AD_BLOCK_DOMAINS,
                "action": "predefined",
                "rcode": "NXDOMAIN"
            }));
        }
        if !ipv6_traffic_enabled {
            dns_rules.push(json!({ "query_type": "AAAA", "action": "predefined", "rcode": "NOERROR" }));
        }
        if !direct_hosts.is_empty() {
            dns_rules.insert(0, json!({ "domain": direct_hosts, "server": "local" }));
        }

        let mut dns_servers = Vec::new();
        let final_dns = if let Some(remote_srv) = build_remote_dns_server(&opts.settings) {
            dns_servers.push(remote_srv);
            "remote"
        } else {
            "local"
        };
        dns_servers.push(json!({ "type": "local", "tag": "local", "prefer_go": true }));

        dns = json!({
            "servers": dns_servers,
            "rules": dns_rules,
            "final": final_dns,
            "strategy": dns_strategy
        });

        rules.insert(1, json!({ "protocol": "dns", "action": "hijack-dns" }));
        let mut bypass_rules = vec![json!({ "domain_suffix": NCSI_DOMAINS, "outbound": "direct" })];
        if !bypass_cidrs.is_empty() {
            bypass_rules.push(json!({ "ip_cidr": bypass_cidrs, "outbound": "direct" }));
        }
        if via_xray {
            find_process = true;
            if !opts.xray_path.is_empty() {
                bypass_rules.push(json!({ "process_path": [opts.xray_path], "outbound": "direct" }));
            }
            if !opts.xray_process.is_empty() {
                bypass_rules.push(json!({ "process_name": [opts.xray_process], "outbound": "direct" }));
            }
        }
        for (offset, rule) in bypass_rules.into_iter().enumerate() {
            rules.insert(2 + offset, rule);
        }
        if !ipv6_traffic_enabled {
            rules.push(json!({ "ip_version": 6, "action": "reject" }));
        }
    }

    let mut route = Map::new();
    route.insert("rules".into(), Value::Array(rules));
    route.insert("final".into(), json!("proxy"));
    route.insert("auto_detect_interface".into(), json!(true));
    route.insert("default_domain_resolver".into(), json!("local"));
    if find_process {
        route.insert("find_process".into(), json!(true));
    }

    let mut cfg = Map::new();
    cfg.insert("log".into(), json!({ "level": "warn", "timestamp": true }));
    cfg.insert("dns".into(), dns);
    cfg.insert("inbounds".into(), Value::Array(inbounds));
    cfg.insert("outbounds".into(), Value::Array(outbounds));
    cfg.insert("route".into(), Value::Object(route));
    if opts.api_port > 0 {
        let mut clash = Map::new();
        clash.insert(
            "external_controller".into(),
            json!(format!("127.0.0.1:{}", opts.api_port)),
        );
        if !opts.api_secret.is_empty() {
            clash.insert("secret".into(), json!(opts.api_secret));
        }
        cfg.insert("experimental".into(), json!({ "clash_api": Value::Object(clash) }));
    }
    Value::Object(cfg)
}

pub fn xray_pins(outbound: &Value, network: Option<&NetworkInfo>) -> Vec<String> {
    let link_pins: Vec<String> = outbound
        .pointer("/tls/pins")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let Some(net) = network else {
        return link_pins;
    };
    if !net.mitm {
        return Vec::new();
    }
    if !net.pins.is_empty() {
        return net.pins.clone();
    }
    if !net.leaf.is_empty() {
        return vec![net.leaf.clone()];
    }
    link_pins
}

pub fn build_xray_config(
    outbound: &Value,
    pins: &[String],
    uplink: Option<&UplinkProxy>,
    socks_port: u16,
    dial_address: &str,
) -> Value {
    let t = outbound.get("transport");
    let tls = outbound.get("tls");
    let reality = is_reality(outbound);
    let net_type = t
        .and_then(|x| x.get("type"))
        .and_then(|v| v.as_str())
        .unwrap_or("tcp");
    let orig_server = outbound.get("server").and_then(|v| v.as_str()).unwrap_or("");
    let port = outbound.get("server_port").and_then(|v| v.as_u64()).unwrap_or(443);
    let server_addr = if uplink.is_none() && dial_address.parse::<IpAddr>().is_ok() {
        dial_address
    } else {
        orig_server
    };

    let mut stream = Map::new();
    stream.insert("network".into(), json!(net_type));
    stream.insert(
        "security".into(),
        json!(if reality { "reality" } else if tls.is_some() { "tls" } else { "none" }),
    );
    match net_type {
        "xhttp" => {
            let mut xs = Map::new();
            xs.insert("path".into(), json!(t.and_then(|x| x.get("path")).and_then(|v| v.as_str()).unwrap_or("/")));
            xs.insert("host".into(), json!(t.and_then(|x| x.get("host")).and_then(|v| v.as_str()).unwrap_or(orig_server)));
            xs.insert("mode".into(), json!(t.and_then(|x| x.get("mode")).and_then(|v| v.as_str()).unwrap_or("packet-up")));
            if let Some(ex) = t.and_then(|x| x.get("extra")) {
                xs.insert("extra".into(), ex.clone());
            }
            stream.insert("xhttpSettings".into(), Value::Object(xs));
        }
        "httpupgrade" => {
            stream.insert("httpupgradeSettings".into(), json!({
                "path": t.and_then(|x| x.get("path")).and_then(|v| v.as_str()).unwrap_or("/"),
                "host": t.and_then(|x| x.get("host")).and_then(|v| v.as_str()).unwrap_or(orig_server)
            }));
        }
        "ws" => {
            let base = t.and_then(|x| x.get("path")).and_then(|v| v.as_str()).unwrap_or("/");
            let ed = t.and_then(|x| x.get("max_early_data")).and_then(|v| v.as_u64()).unwrap_or(0);
            let ws_path = if ed > 0 {
                let sep = if base.contains('?') { '&' } else { '?' };
                format!("{base}{sep}ed={ed}")
            } else {
                base.to_string()
            };
            let host = t
                .and_then(|x| x.pointer("/headers/Host"))
                .and_then(|v| v.as_str())
                .unwrap_or(orig_server);
            stream.insert("wsSettings".into(), json!({ "path": ws_path, "host": host }));
        }
        "grpc" => {
            stream.insert("grpcSettings".into(), json!({
                "serviceName": t.and_then(|x| x.get("service_name")).and_then(|v| v.as_str()).unwrap_or("")
            }));
        }
        _ => {}
    }

    if reality {
        let sni = tls.and_then(|x| x.get("server_name")).and_then(|v| v.as_str()).unwrap_or(orig_server);
        let fp = tls.and_then(|x| x.pointer("/utls/fingerprint")).and_then(|v| v.as_str()).unwrap_or("chrome");
        let pbk = tls.and_then(|x| x.pointer("/reality/public_key")).and_then(|v| v.as_str()).unwrap_or("");
        let sid = tls.and_then(|x| x.pointer("/reality/short_id")).and_then(|v| v.as_str()).unwrap_or("");
        let mut rs = Map::new();
        rs.insert("serverName".into(), json!(sni));
        rs.insert("fingerprint".into(), json!(fp));
        rs.insert("publicKey".into(), json!(pbk));
        rs.insert("shortId".into(), json!(sid));
        if let Some(spx) = tls.and_then(|x| x.pointer("/reality/spider_x")).and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
            rs.insert("spiderX".into(), json!(spx));
        }
        stream.insert("realitySettings".into(), Value::Object(rs));
    } else if let Some(tls_v) = tls {
        let sni = tls_v.get("server_name").and_then(|v| v.as_str()).unwrap_or(orig_server);
        let fp = tls_v.pointer("/utls/fingerprint").and_then(|v| v.as_str()).unwrap_or("chrome");
        let alpn = tls_v
            .get("alpn")
            .and_then(|v| v.as_array())
            .filter(|a| !a.is_empty())
            .cloned()
            .unwrap_or_else(|| {
                if net_type == "xhttp" {
                    vec![json!("h2"), json!("http/1.1")]
                } else {
                    vec![json!("http/1.1")]
                }
            });
        let mut ts = Map::new();
        ts.insert("serverName".into(), json!(sni));
        ts.insert("fingerprint".into(), json!(fp));
        ts.insert("alpn".into(), Value::Array(alpn));
        if !pins.is_empty() {
            ts.insert("pinnedPeerCertSha256".into(), json!(pins.join(",")));
        }
        stream.insert("tlsSettings".into(), Value::Object(ts));
    }

    if uplink.is_some() {
        stream.insert("sockopt".into(), json!({ "dialerProxy": "uplink" }));
    }

    let proto = outbound.get("type").and_then(|v| v.as_str()).unwrap_or("vless");
    let proxy_ob = match proto {
        "trojan" => json!({
            "tag": "proxy",
            "protocol": "trojan",
            "settings": { "servers": [{ "address": server_addr, "port": port, "password": outbound.get("password").and_then(|v| v.as_str()).unwrap_or("") }] },
            "streamSettings": Value::Object(stream)
        }),
        "vmess" => json!({
            "tag": "proxy",
            "protocol": "vmess",
            "settings": { "vnext": [{ "address": server_addr, "port": port, "users": [{ "id": outbound.get("uuid").and_then(|v| v.as_str()).unwrap_or(""), "security": outbound.get("security").and_then(|v| v.as_str()).unwrap_or("chacha20-poly1305") }] }] },
            "streamSettings": Value::Object(stream)
        }),
        _ => {
            let mut user = Map::new();
            user.insert("id".into(), json!(outbound.get("uuid").and_then(|v| v.as_str()).unwrap_or("")));
            user.insert("encryption".into(), json!(outbound.get("encryption").and_then(|v| v.as_str()).unwrap_or("none")));
            if let Some(flow) = outbound.get("flow").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                user.insert("flow".into(), json!(flow));
            }
            json!({
                "tag": "proxy",
                "protocol": "vless",
                "settings": { "vnext": [{ "address": server_addr, "port": port, "users": [Value::Object(user)] }] },
                "streamSettings": Value::Object(stream)
            })
        }
    };

    let mut outbounds = vec![proxy_ob];
    if let Some(up) = uplink {
        outbounds.push(json!({
            "tag": "uplink",
            "protocol": "http",
            "settings": { "servers": [{ "address": up.server, "port": up.server_port }] }
        }));
    }

    json!({
        "log": { "loglevel": "warning" },
        "inbounds": [{ "tag": "socks-in", "listen": "127.0.0.1", "port": socks_port, "protocol": "socks", "settings": { "auth": "noauth", "udp": true } }],
        "outbounds": outbounds
    })
}

pub fn parse_ip(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.starts_with('{') {
        if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
            if let Some(ip) = v.get("ip").and_then(|x| x.as_str()) {
                if ip.trim().parse::<IpAddr>().is_ok() {
                    return ip.trim().to_string();
                }
            }
        }
    }
    for line in trimmed.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("ip=").or_else(|| t.strip_prefix("IP=")) {
            if rest.trim().parse::<IpAddr>().is_ok() {
                return rest.trim().to_string();
            }
        }
    }
    if let Some(first) = trimmed.split_whitespace().next() {
        if first.parse::<IpAddr>().is_ok() {
            return first.to_string();
        }
    }
    String::new()
}

pub fn build_pkexec_wrapper() -> String {
    format!(
        r#"printf '%s\n' '{PKEXEC_AUTH_MARKER}' >&2
IFS= read -r _start || exit 0
RP_ALL=""
RP_DEF=""
if [ -r /proc/sys/net/ipv4/conf/all/rp_filter ]; then
  RP_ALL=$(cat /proc/sys/net/ipv4/conf/all/rp_filter 2>/dev/null || true)
  RP_DEF=$(cat /proc/sys/net/ipv4/conf/default/rp_filter 2>/dev/null || true)
  if [ "$RP_ALL" = "1" ] || [ "$RP_DEF" = "1" ]; then
    echo 2 > /proc/sys/net/ipv4/conf/all/rp_filter 2>/dev/null || true
    echo 2 > /proc/sys/net/ipv4/conf/default/rp_filter 2>/dev/null || true
  fi
fi
restore_rp() {{
  [ "$RP_ALL" = "1" ] && echo 1 > /proc/sys/net/ipv4/conf/all/rp_filter 2>/dev/null || true
  [ "$RP_DEF" = "1" ] && echo 1 > /proc/sys/net/ipv4/conf/default/rp_filter 2>/dev/null || true
}}
exec 3<&0
"$1" run -c "$2" </dev/null 3<&- &
PID=$!
(
  while IFS= read -r _ <&3; do :; done
  kill -TERM "$PID" 2>/dev/null || true
  sleep 2
  kill -KILL "$PID" 2>/dev/null || true
) &
WPID=$!
exec 3<&-
wait "$PID"
RC=$?
kill "$WPID" 2>/dev/null || true
restore_rp
exit "$RC""#
    )
}

#[allow(dead_code)]
pub fn build_tun_install_script(target_path: &str) -> String {
    let dir = target_path
        .rsplit_once('/')
        .map(|(d, _)| d)
        .unwrap_or("/usr/local/lib/aether");
    format!(
        r#"set -eu
SETCAP="$(command -v setcap 2>/dev/null || true)"
for p in /usr/sbin/setcap /sbin/setcap /usr/bin/setcap; do
  [ -z "$SETCAP" ] && [ -x "$p" ] && SETCAP="$p"
done
if [ -z "$SETCAP" ]; then
  echo "SETCAP_MISSING" >&2
  exit 41
fi
install -d -m 755 '{dir}'
install -m 755 "$1" '{target_path}.tmp'
"$SETCAP" 'cap_net_admin,cap_net_bind_service+ep' '{target_path}.tmp'
mv -f '{target_path}.tmp' '{target_path}'
if [ -d /etc/sysctl.d ]; then
  printf 'net.ipv4.conf.all.rp_filter = 2\nnet.ipv4.conf.default.rp_filter = 2\n' > /etc/sysctl.d/99-aether-vpn.conf
fi
for f in /proc/sys/net/ipv4/conf/*/rp_filter; do
  echo 2 > "$f" 2>/dev/null || true
done
if [ -d /etc/polkit-1/rules.d ]; then
  CALLER_USER=""
  if [ -n "${{PKEXEC_UID:-}}" ]; then
    CALLER_USER="$(id -nu "$PKEXEC_UID" 2>/dev/null || true)"
  elif [ -n "${{SUDO_USER:-}}" ]; then
    CALLER_USER="$SUDO_USER"
  fi
  USER_COND=""
  if [ -n "$CALLER_USER" ]; then
    SAFE_USER="$(printf '%s' "$CALLER_USER" | tr -cd 'a-zA-Z0-9._-')"
    [ -n "$SAFE_USER" ] && USER_COND="subject.user == \"$SAFE_USER\" || "
  fi
  cat > /etc/polkit-1/rules.d/49-aether-resolved.rules <<POLKIT_EOF
// Aether VPN: allow passwordless per-link DNS configuration via systemd-resolved
polkit.addRule(function(action, subject) {{
    if ((action.id == "org.freedesktop.resolve1.set-dns-servers" ||
         action.id == "org.freedesktop.resolve1.set-domains" ||
         action.id == "org.freedesktop.resolve1.set-default-route" ||
         action.id == "org.freedesktop.resolve1.revert") &&
        subject.local && subject.active &&
        (${{USER_COND}}subject.isInGroup("wheel") || subject.isInGroup("sudo"))) {{
        return polkit.Result.YES;
    }}
}});
POLKIT_EOF
  chmod 644 /etc/polkit-1/rules.d/49-aether-resolved.rules
  printf 'ok\n' > '{dir}/resolved-polkit.ok'
  chmod 644 '{dir}/resolved-polkit.ok'
fi"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const UUID: &str = "56c95c41-4193-46ad-9f33-494cbd6a688e";
    const D: &str = "vpn.example.com";

    #[test]
    fn parses_vless_xhttp_reality_vmess_and_sub_userinfo() {
        let links = vec![
            format!("vless://{UUID}@{D}:443?encryption=mlkem768x25519plus.native.0rtt.KEY&type=xhttp&host={D}&path=%2Fp-xh&mode=packet-up&security=tls&sni={D}&fp=chrome&alpn=h2%2Chttp%2F1.1#XHTTP"),
            format!("vless://{UUID}@203.0.113.10:8443?encryption=none&flow=xtls-rprx-vision&security=reality&sni=www.microsoft.com&fp=chrome&pbk=PBK123&sid=01ab&type=tcp#Reality"),
            format!("vless://{UUID}@{D}:443?encryption=none&type=ws&host={D}&path=%2Fp%3Fed%3D2048&security=tls&sni={D}#WS"),
            "ss://ignored@h:443#skip".into(),
        ];
        let b64 = STANDARD.encode(links.join("\n"));
        let profiles = parse_subscription(&b64).expect("parse ok");
        assert_eq!(profiles.len(), 3);
        assert!(needs_xray(&profiles[0].outbound));
        assert!(is_reality(&profiles[1].outbound));
        assert_eq!(profiles[2].outbound.pointer("/transport/max_early_data").and_then(|v| v.as_u64()), Some(2048));

        let info = parse_sub_userinfo("upload=100; download=200; total=5000; expire=1800000000").unwrap();
        assert_eq!(info, SubInfo { upload: 100, download: 200, total: 5000, expire: 1800000000, ..SubInfo::default() });
        assert!(parse_sub_userinfo("").is_none());
    }

    #[test]
    fn parses_aether_headers_json_meta_and_preserves_raw_uri() {
        let mut headers = HashMap::new();
        headers.insert("X-Aether-SpeedLimit".into(), "25".into());
        headers.insert("X-Aether-Warp".into(), "domains".into());
        headers.insert("X-Aether-User".into(), STANDARD.encode("Ahmet Yılmaz"));
        headers.insert("X-Aether-Notice".into(), STANDARD.encode("Bakım bu gece 03:00'te"));
        headers.insert("X-Aether-Plan".into(), STANDARD.encode("Pro Paket"));
        headers.insert("X-Aether-Devices".into(), "2/3".into());
        headers.insert("X-Aether-Mirrors".into(), "m1.example.com, m2.example.com, invalid".into());
        headers.insert("X-Aether-Status".into(), "device_limit".into());

        let mut info = SubInfo::default();
        parse_aether_headers(&headers, &mut info);
        assert_eq!(info.speed_limit_mbps, 25);
        assert_eq!(info.warp_mode, "domains");
        assert_eq!(info.user_name, "Ahmet Yılmaz");
        assert_eq!(info.notice, "Bakım bu gece 03:00'te");
        assert_eq!(info.plan, "Pro Paket");
        assert_eq!(info.devices_used, 2);
        assert_eq!(info.max_devices, 3);
        assert_eq!(info.mirrors, vec!["m1.example.com", "m2.example.com"]);
        assert_eq!(info.status, "device_limit");

        assert!(is_coupon_code("AETH-9K2M-7P4Q"));
        assert!(is_coupon_code("aeth-1234-abcd"));
        assert!(!is_coupon_code("AETH-123-ABCD"));
        assert!(!is_coupon_code("https://example.com/sub/abcdef12"));
        assert_eq!(
            parse_deep_link("aether://sub/myToken_123456"),
            Some("myToken_123456".to_string())
        );
        assert_eq!(
            parse_deep_link("aether://import?url=https%3A%2F%2Fvpn.example.com%2Fsub%2Fabc12345"),
            Some("https://vpn.example.com/sub/abc12345".to_string())
        );
        assert_eq!(parse_deep_link("https://example.com/sub/abc12345"), None);

        // JSON subscription meta + raw_uri preservation (links & nodes.uri)
        let uri1 = format!("vless://{UUID}@{D}:443?encryption=none&type=ws&host={D}&path=%2Fp&security=tls&sni={D}#WS1");
        let uri2 = format!("trojan://pass123@{D}:443?security=tls&sni={D}#TR1");
        let json_sub = serde_json::json!({
            "user": "Ayşe",
            "quotaGb": 50,
            "usedBytes": 123456,
            "expiry": "2027-01-15",
            "speedLimitMbps": 15,
            "warpMode": "all",
            "notice": "Hoş geldiniz",
            "plan": "Standart",
            "devicesUsed": 1,
            "maxDevices": 3,
            "mirrors": ["mirror1.example.com", "bad"],
            "links": [uri1, uri2]
        })
        .to_string();
        let meta = parse_subscription_meta(&json_sub).expect("meta ok");
        assert_eq!(meta.user_name, "Ayşe");
        assert_eq!(meta.download, 123456);
        assert_eq!(meta.total, 50 * 1024 * 1024 * 1024);
        assert!(meta.expire > 0);
        assert_eq!(meta.speed_limit_mbps, 15);
        assert_eq!(meta.warp_mode, "all");
        assert_eq!(meta.notice, "Hoş geldiniz");
        assert_eq!(meta.plan, "Standart");
        assert_eq!(meta.devices_used, 1);
        assert_eq!(meta.max_devices, 3);
        assert_eq!(meta.mirrors, vec!["mirror1.example.com"]);

        let profs = parse_subscription(&json_sub).expect("parse ok");
        assert_eq!(profs.len(), 2);
        assert_eq!(profs[0].raw_uri, uri1);
        assert_eq!(profs[1].raw_uri, uri2);

        // Also test JSON nodes with `uri` field
        let json_nodes = serde_json::json!({
            "nodes": [{ "name": "Node 1", "uri": uri1 }]
        })
        .to_string();
        let node_profs = parse_subscription(&json_nodes).expect("nodes uri parse ok");
        assert_eq!(node_profs.len(), 1);
        assert_eq!(node_profs[0].raw_uri, uri1);
    }

    #[test]
    fn parses_ss_hysteria2_tuic_and_wireguard_links() {
        // Shadowsocks SIP002
        let sip002_ui = STANDARD_NO_PAD.encode("aes-256-gcm:mySecretPass");
        let ss_sip002 = format!("ss://{sip002_ui}@ss.example.com:8388#SS%20SIP002");
        assert!(has_link_scheme(&ss_sip002));
        let (name, ob) = parse_link(&ss_sip002).unwrap();
        assert_eq!(name, "SS SIP002");
        assert_eq!(ob["type"], "shadowsocks");
        assert_eq!(ob["method"], "aes-256-gcm");
        assert_eq!(ob["password"], "mySecretPass");
        assert_eq!(ob["server"], "ss.example.com");
        assert_eq!(ob["server_port"], 8388);

        // Shadowsocks Legacy
        let legacy_b64 = STANDARD.encode("chacha20-ietf-poly1305:legacyPass@198.51.100.7:9443");
        let ss_legacy = format!("ss://{legacy_b64}#SS-Legacy");
        let (lname, lob) = parse_link(&ss_legacy).unwrap();
        assert_eq!(lname, "SS-Legacy");
        assert_eq!(lob["method"], "chacha20-ietf-poly1305");
        assert_eq!(lob["password"], "legacyPass");
        assert_eq!(lob["server"], "198.51.100.7");
        assert_eq!(lob["server_port"], 9443);

        // Hysteria2
        let hy2 = "hy2://topsecret@hy2.example.com:8443?sni=cdn.example.com&obfs=salamander&obfs-password=obfspw&insecure=1#HY2%20DE";
        assert!(has_link_scheme(hy2));
        let (hname, hob) = parse_link(hy2).unwrap();
        assert_eq!(hname, "HY2 DE");
        assert_eq!(hob["type"], "hysteria2");
        assert_eq!(hob["password"], "topsecret");
        assert_eq!(hob["server_port"], 8443);
        assert_eq!(hob["tls"]["server_name"], "cdn.example.com");
        assert_eq!(hob["tls"]["insecure"], true);
        assert_eq!(hob["obfs"]["type"], "salamander");
        assert_eq!(hob["obfs"]["password"], "obfspw");

        // TUIC v5
        let tuic = format!("tuic://{UUID}:tuicpw@tuic.example.com:4433?sni=tuic.example.com&congestion_control=cubic&alpn=h3&udp_relay_mode=quic#TUIC%20NL");
        assert!(has_link_scheme(&tuic));
        let (tname, tob) = parse_link(&tuic).unwrap();
        assert_eq!(tname, "TUIC NL");
        assert_eq!(tob["type"], "tuic");
        assert_eq!(tob["uuid"], UUID);
        assert_eq!(tob["password"], "tuicpw");
        assert_eq!(tob["congestion_control"], "cubic");
        assert_eq!(tob["udp_relay_mode"], "quic");
        assert_eq!(tob["tls"]["alpn"][0], "h3");

        // WireGuard
        let wg = "wg://cHJpdmF0ZWtleQ%3D%3D@wg.example.com:51820?publickey=cHVibGlja2V5&address=10.66.0.2/32,fd42::2/128&reserved=1,2,3&mtu=1280#WG%20FI";
        assert!(has_link_scheme(wg));
        let (wname, wob) = parse_link(wg).unwrap();
        assert_eq!(wname, "WG FI");
        assert_eq!(wob["type"], "wireguard");
        assert_eq!(wob["private_key"], "cHJpdmF0ZWtleQ==");
        assert_eq!(wob["peer_public_key"], "cHVibGlja2V5");
        assert_eq!(wob["local_address"][0], "10.66.0.2/32");
        assert_eq!(wob["local_address"][1], "fd42::2/128");
        assert_eq!(wob["reserved"], json!([1, 2, 3]));
        assert_eq!(wob["mtu"], 1280);

        let prof = make_profile(wob, wname, "local", None);
        assert_eq!(prof.meta.proto, "wireguard");
        assert_eq!(prof.meta.net, "wg");
        assert!(prof.meta.encrypted);
    }

    #[test]
    fn builds_singbox_114_config_with_tun_mtu_quic_and_clash_api() {
        let link = format!("vless://{UUID}@{D}:443?encryption=none&type=xhttp&host={D}&path=%2Fp-xh&security=tls&sni={D}#XH");
        let (_, ob) = parse_link(&link).unwrap();
        let cfg = build_core_config(&ob, &CoreConfigOpts {
            tun: true,
            insecure: false,
            uplink: None,
            local_port: 17890,
            xray_port: 17891,
            xray_process: "aether-xray",
            xray_path: "/usr/bin/aether-xray",
            ipv6: true,
            bypass_ips: &["104.21.10.10".into()],
            api_port: 17895,
            api_secret: "secret123",
            settings: VpnSettings::default(),
        });
        assert_eq!(cfg.pointer("/inbounds/0/mtu").and_then(|v| v.as_u64()), Some(1400));
        assert_eq!(cfg.pointer("/inbounds/0/address/0").and_then(|v| v.as_str()), Some("172.19.0.1/30"));
        assert_eq!(cfg.pointer("/outbounds/0/udp_fragment").and_then(|v| v.as_bool()), Some(true));
        assert_eq!(
            cfg.pointer("/experimental/clash_api/external_controller").and_then(|v| v.as_str()),
            Some("127.0.0.1:17895")
        );
        let rules = cfg.pointer("/route/rules").and_then(|v| v.as_array()).unwrap();
        assert!(rules.iter().any(|r| r.get("network").and_then(|v| v.as_str()) == Some("udp") && r.get("port").and_then(|v| v.as_u64()) == Some(443)));
        assert!(rules.iter().any(|r| {
            r.get("outbound").and_then(|v| v.as_str()) == Some("direct")
                && r.get("domain_suffix")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().any(|x| x.as_str() == Some("msftconnecttest.com")))
                    .unwrap_or(false)
        }));
    }

    #[test]
    fn applies_routing_dns_adblock_ipv6_and_mtu_settings() {
        let link = format!("vless://{UUID}@{D}:443?encryption=none&type=ws&host={D}&path=%2Fp&security=tls&sni={D}#WS");
        let (_, ob) = parse_link(&link).unwrap();
        let settings = VpnSettings {
            routing_mode: "smart_tr".into(),
            dns_preset: "custom".into(),
            custom_dns: "https://dns.adguard-dns.com/dns-query".into(),
            bypass_domains: "mybank.example.com, 198.51.100.0/24\n203.0.113.5".into(),
            block_ads: true,
            ipv6_enabled: true,
            tun_mtu: 1360,
            ..VpnSettings::default()
        };
        let cfg = build_core_config(&ob, &CoreConfigOpts {
            tun: true,
            insecure: false,
            uplink: None,
            local_port: 17890,
            xray_port: 0,
            xray_process: "",
            xray_path: "",
            ipv6: true,
            bypass_ips: &[],
            api_port: 0,
            api_secret: "",
            settings,
        });
        assert_eq!(cfg.pointer("/inbounds/0/mtu").and_then(|v| v.as_u64()), Some(1360));
        assert_eq!(cfg.pointer("/dns/strategy").and_then(|v| v.as_str()), Some("prefer_ipv4"));
        assert_eq!(cfg.pointer("/dns/servers/0/server").and_then(|v| v.as_str()), Some("dns.adguard-dns.com"));
        let dns_rules = cfg.pointer("/dns/rules").and_then(|v| v.as_array()).unwrap();
        assert!(dns_rules.iter().any(|r| r.get("rcode").and_then(|v| v.as_str()) == Some("NXDOMAIN")));
        assert!(!dns_rules.iter().any(|r| r.get("query_type").and_then(|v| v.as_str()) == Some("AAAA")));
        let route_rules = cfg.pointer("/route/rules").and_then(|v| v.as_array()).unwrap();
        assert!(!route_rules.iter().any(|r| r.get("ip_version").and_then(|v| v.as_u64()) == Some(6)));
        assert!(route_rules.iter().any(|r| {
            r.get("domain_suffix")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().any(|x| x.as_str() == Some("ziraatbank.com.tr"))
                    && a.iter().any(|x| x.as_str() == Some("mybank.example.com")))
                .unwrap_or(false)
        }));
        assert!(route_rules.iter().any(|r| {
            r.get("ip_cidr")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().any(|x| x.as_str() == Some("198.51.100.0/24"))
                    && a.iter().any(|x| x.as_str() == Some("203.0.113.5/32")))
                .unwrap_or(false)
        }));
    }

    #[test]
    fn normalizes_and_migrates_subscriptions() {
        assert_eq!(
            normalize_subscription("sub/1_Du84Bvh5-TaW_UmlCzeg", D).unwrap(),
            format!("https://{D}/sub/1_Du84Bvh5-TaW_UmlCzeg")
        );
        assert!(normalize_subscription("short", D).is_err());
        assert_eq!(
            migrate_subscription_url("https://vpn.geldesat.com/sub/abcdefgh", "12bmuminleri.geldesat.com", &["vpn.geldesat.com"]),
            "https://12bmuminleri.geldesat.com/sub/abcdefgh"
        );
        assert_eq!(
            normalize_subscription("/valid_token_1234", D).unwrap(),
            format!("https://{D}/sub/valid_token_1234")
        );
    }

    #[test]
    fn parses_plus_in_query_colon_in_trojan_bom_and_reality_spx() {
        let vless = format!("vless://{UUID}@{D}:443?encryption=mlkem+key+1&security=reality&pbk=PBK+1&sid=01ab&spx=%2Ftest&type=tcp#Real");
        let (_, ob) = parse_link(&vless).unwrap();
        assert_eq!(ob.get("encryption").and_then(|v| v.as_str()), Some("mlkem+key+1"));
        assert_eq!(ob.pointer("/tls/reality/public_key").and_then(|v| v.as_str()), Some("PBK+1"));
        assert_eq!(ob.pointer("/tls/reality/spider_x").and_then(|v| v.as_str()), Some("/test"));
        let xcfg = build_xray_config(&ob, &[], None, 17891, "");
        assert_eq!(xcfg.pointer("/outbounds/0/streamSettings/realitySettings/spiderX").and_then(|v| v.as_str()), Some("/test"));

        let trojan = format!("trojan://user:secret_pass@{D}:443?security=tls&sni={D}#Tr");
        let (_, tob) = parse_link(&trojan).unwrap();
        assert_eq!(tob.get("password").and_then(|v| v.as_str()), Some("user:secret_pass"));

        let with_bom = format!("\u{FEFF}{trojan}");
        let profs = parse_subscription(&with_bom).unwrap();
        assert_eq!(profs.len(), 1);

        let install_sh = build_tun_install_script("/usr/local/lib/aether/aether-core");
        assert!(install_sh.contains("49-aether-resolved.rules"));
        assert!(install_sh.contains("org.freedesktop.resolve1.set-dns-servers"));
        assert!(install_sh.contains("resolved-polkit.ok"));
    }

    #[test]
    fn builds_xray_config_with_pins_uplink_and_reality() {
        let xh_link = format!("vless://{UUID}@{D}:443?encryption=mlkem768x25519plus.native.0rtt.KEY&type=xhttp&host={D}&path=%2Fp-xh&mode=packet-up&security=tls&sni={D}#XH");
        let (_, xh_ob) = parse_link(&xh_link).unwrap();
        let xcfg = build_xray_config(
            &xh_ob,
            &["1dfc1605fbad358d8bc844f76d15203fac9ca5c1a79fd4857ffaf2864fbebf96".into()],
            Some(&UplinkProxy { server: "10.0.0.1".into(), server_port: 8080 }),
            17891,
            "104.21.10.10",
        );
        assert_eq!(xcfg.pointer("/outbounds/0/settings/vnext/0/address").and_then(|v| v.as_str()), Some(D));
        assert_eq!(
            xcfg.pointer("/outbounds/0/streamSettings/tlsSettings/pinnedPeerCertSha256").and_then(|v| v.as_str()),
            Some("1dfc1605fbad358d8bc844f76d15203fac9ca5c1a79fd4857ffaf2864fbebf96")
        );
        assert_eq!(xcfg.pointer("/outbounds/1/tag").and_then(|v| v.as_str()), Some("uplink"));

        let xcfg_direct = build_xray_config(&xh_ob, &[], None, 17891, "104.21.10.10");
        assert_eq!(
            xcfg_direct.pointer("/outbounds/0/settings/vnext/0/address").and_then(|v| v.as_str()),
            Some("104.21.10.10")
        );

        let real_link = format!("vless://{UUID}@203.0.113.10:8443?encryption=none&flow=xtls-rprx-vision&security=reality&sni=www.microsoft.com&fp=chrome&pbk=PBK123&sid=01ab&type=tcp#Real");
        let (_, real_ob) = parse_link(&real_link).unwrap();
        let rcfg = build_xray_config(&real_ob, &[], None, 17891, "");
        assert_eq!(rcfg.pointer("/outbounds/0/streamSettings/security").and_then(|v| v.as_str()), Some("reality"));
        assert_eq!(rcfg.pointer("/outbounds/0/streamSettings/realitySettings/publicKey").and_then(|v| v.as_str()), Some("PBK123"));
    }

    #[test]
    fn picks_profiles_and_parses_vmess_and_ip() {
        let vmess_json = serde_json::json!({
            "v": "2", "ps": "VM", "add": D, "port": "443", "id": UUID,
            "aid": "0", "scy": "chacha20-poly1305", "net": "ws", "path": "/v",
            "host": D, "tls": "tls", "sni": D
        });
        let vmess_link = format!("vmess://{}", STANDARD.encode(vmess_json.to_string()));
        let (name, ob) = parse_link(&vmess_link).unwrap();
        assert_eq!(name, "VM");
        assert_eq!(ob.get("security").and_then(|v| v.as_str()), Some("chacha20-poly1305"));

        let links = vec![
            format!("vless://{UUID}@203.0.113.10:8443?encryption=none&flow=xtls-rprx-vision&security=reality&sni=www.microsoft.com&fp=chrome&pbk=PBK123&sid=01ab&type=tcp#Real"),
            format!("vless://{UUID}@{D}:443?encryption=mlkem768x25519plus.native.0rtt.KEY&type=xhttp&host={D}&path=%2Fp-xh&security=tls&sni={D}#XH"),
            format!("vless://{UUID}@{D}:443?encryption=none&type=httpupgrade&host={D}&path=%2Fp-upg&security=tls&sni={D}#UPG"),
        ];
        let profiles = parse_subscription(&links.join("\n")).unwrap();
        let mut st = Store::default();
        st.profiles = profiles;
        let picked_xh = pick_profile(&st, &st.profiles[0].id, "xh", true).unwrap();
        assert!(needs_xray(&picked_xh.outbound));
        let picked_upg = pick_profile(&st, &st.profiles[0].id, "upg", false).unwrap();
        assert_eq!(picked_upg.meta.net, "httpupgrade");

        let cands_mitm = fallback_candidates(&st, &st.profiles[0].id, true);
        assert_eq!(cands_mitm.len(), 3);
        assert_eq!(cands_mitm[0].meta.net, "reality");
        assert_eq!(cands_mitm[1].meta.net, "xhttp");
        assert_eq!(cands_mitm[2].meta.net, "httpupgrade");

        let cands_normal = fallback_candidates(&st, &st.profiles[2].id, false);
        assert_eq!(cands_normal[0].meta.net, "httpupgrade");
        assert_eq!(cands_normal[1].meta.net, "reality");
        assert_eq!(cands_normal[2].meta.net, "xhttp");

        assert_eq!(parse_ip("ip=1.2.3.4\nloc=DE\n"), "1.2.3.4");
        assert_eq!(parse_ip("{\"ip\":\"2001:db8::1\"}"), "2001:db8::1");
    }

    #[test]
    fn new_features_split_apps_lan_proxy_dns_and_smart_auto() {
        assert_eq!(
            parse_bypass_apps("steam, \"discord.exe\"; obs\nsteam"),
            vec!["steam", "discord.exe", "obs"]
        );

        let links = vec![
            format!("vless://{UUID}@203.0.113.10:8443?encryption=none&flow=xtls-rprx-vision&security=reality&sni=www.microsoft.com&fp=chrome&pbk=PBK123&sid=01ab&type=tcp#Real"),
            format!("vless://{UUID}@{D}:443?encryption=mlkem768x25519plus.native.0rtt.KEY&type=xhttp&host={D}&path=%2Fp-xh&security=tls&sni={D}#XH"),
            format!("vless://{UUID}@{D}:443?encryption=none&type=ws&host={D}&path=%2Fp-ws&security=tls&sni={D}#WS"),
        ];
        let mut st = Store::default();
        st.profiles = parse_subscription(&links.join("\n")).unwrap();

        let mitm_ranked = smart_auto_candidates(&st, None, true);
        assert_eq!(mitm_ranked[0].meta.net, "xhttp");
        let normal_ranked = smart_auto_candidates(&st, None, false);
        assert_eq!(normal_ranked[0].meta.net, "reality");

        let mut settings = VpnSettings::default();
        settings.dns_preset = "quad9".into();
        settings.allow_lan = true;
        settings.bypass_apps = "steam, discord".into();

        let cfg = build_core_config(
            &st.profiles[2].outbound,
            &CoreConfigOpts {
                tun: false,
                insecure: false,
                uplink: None,
                local_port: 17890,
                xray_port: 0,
                xray_process: "",
                xray_path: "",
                ipv6: false,
                bypass_ips: &[],
                api_port: 0,
                api_secret: "",
                settings,
            },
        );
        // Proxy mode respects Allow LAN, Custom DNS (Quad9), and Per-App Split Tunneling
        assert_eq!(cfg.pointer("/inbounds/0/listen").and_then(|v| v.as_str()), Some("0.0.0.0"));
        assert_eq!(cfg.pointer("/dns/servers/0/server").and_then(|v| v.as_str()), Some("9.9.9.9"));
        assert_eq!(cfg.pointer("/dns/final").and_then(|v| v.as_str()), Some("remote"));
        assert_eq!(cfg.pointer("/route/find_process").and_then(|v| v.as_bool()), Some(true));
        let rules = cfg.pointer("/route/rules").and_then(|v| v.as_array()).unwrap();
        assert!(rules.iter().any(|r| r.get("process_name").is_some()));
    }

    #[test]
    fn subscription_meta_parses_speed_status_and_reset() {
        let mut hdrs = std::collections::HashMap::new();
        hdrs.insert("x-aether-speedlimit".into(), "25".into());
        hdrs.insert("x-aether-status".into(), "akk".into());
        hdrs.insert("x-aether-quota-reset".into(), "monthly".into());
        hdrs.insert("x-aether-warp".into(), "domains".into());
        let mut info = parse_sub_userinfo("upload=0; download=5368709120; total=53687091200; expire=1900000000")
            .expect("userinfo");
        parse_aether_headers(&hdrs, &mut info);
        assert_eq!(info.speed_limit_mbps, 25);
        assert_eq!(info.status, "akk");
        assert_eq!(info.quota_reset, "monthly");
        assert_eq!(info.warp_mode, "domains");

        let json_body = r#"{"quotaGb":100,"usedBytes":1024,"speedLimitMbps":50,"status":"active","quotaReset":"daily","user":"Ali","notice":"Bakim var"}"#;
        let info2 = parse_subscription_meta(json_body).expect("json meta");
        assert_eq!(info2.speed_limit_mbps, 50);
        assert_eq!(info2.status, "active");
        assert_eq!(info2.quota_reset, "daily");
        assert_eq!(info2.user_name, "Ali");
        assert_eq!(info2.notice, "Bakim var");
    }
}
