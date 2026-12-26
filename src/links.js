"use strict";
// Saf yardimcilar: link ayristirma, abonelik, sing-box (1.12+) ve Xray (XHTTP / Reality / VLESS Enc) yapilandirmasi.
// Electron'a bagli degil; node ile test edilebilir.
const crypto = require("crypto");
const net = require("net");
const path = require("path");

const LINK_SCHEMES = ["vless://", "trojan://", "vmess://"];
const DIRECT_DOMAINS = ["gov.tr", "edu.tr", "k12.tr"];

function safeDecode(s) {
  const str = String(s || "");
  try {
    return decodeURIComponent(str);
  } catch {
    return str.replace(/(%[0-9a-fA-F]{2})+/g, (m) => {
      try { return decodeURIComponent(m); } catch { return m; }
    });
  }
}

// ---------------------------------------------------------------------------
// Link -> sing-box / Xray outbound
// ---------------------------------------------------------------------------

function tlsBlock(sni, netType, alpnRaw, fp, enabled) {
  if (!enabled) return undefined;
  const alpn = alpnRaw ? String(alpnRaw).split(",").map((s) => s.trim()).filter(Boolean) : [];
  return {
    enabled: true,
    server_name: sni,
    insecure: false,
    alpn: alpn.length ? alpn : netType === "grpc" ? ["h2"] : netType === "xhttp" ? ["h2", "http/1.1"] : ["http/1.1"],
    utls: { enabled: true, fingerprint: fp || "chrome" },
  };
}

function realityTlsBlock(sni, fp, pbk, sid) {
  return {
    enabled: true,
    server_name: sni,
    utls: { enabled: true, fingerprint: fp || "chrome" },
    reality: {
      enabled: true,
      public_key: pbk,
      short_id: sid || "",
    },
  };
}

function isReality(outbound) {
  return Boolean(outbound && outbound.tls && outbound.tls.reality && outbound.tls.reality.enabled);
}

function parseExtra(raw) {
  if (!raw) return undefined;
  try {
    const o = JSON.parse(raw);
    return o && typeof o === "object" && !Array.isArray(o) ? o : undefined;
  } catch {
    return undefined;
  }
}

function splitWsEarlyData(rawPath) {
  const p = rawPath || "/";
  const idx = p.indexOf("?");
  if (idx < 0) return { path: p, ed: 0 };
  const base = p.slice(0, idx) || "/";
  const params = new URLSearchParams(p.slice(idx + 1));
  const edRaw = params.get("ed");
  if (!edRaw) return { path: p, ed: 0 };
  const ed = Number(edRaw);
  if (!Number.isFinite(ed) || ed <= 0) return { path: p, ed: 0 };
  params.delete("ed");
  const rest = params.toString();
  return { path: rest ? `${base}?${rest}` : base, ed: Math.min(65536, Math.floor(ed)) };
}

function transportBlock(netType, host, pathValue, serviceName, mode, extra) {
  // xhttp sing-box'ta yok; bu hatlar Xray cekirdegiyle calisir (buildXrayConfig).
  if (netType === "xhttp") {
    const t = { type: "xhttp", host, path: pathValue || "/", mode: mode || "packet-up" };
    if (extra) t.extra = extra;
    return t;
  }
  if (netType === "grpc") return { type: "grpc", service_name: serviceName || "aether-grpc" };
  if (netType === "httpupgrade") return { type: "httpupgrade", host, path: pathValue || "/" };
  if (netType === "ws") {
    const { path, ed } = splitWsEarlyData(pathValue || "/");
    const t = { type: "ws", path, headers: { Host: host } };
    if (ed > 0) {
      t.max_early_data = ed;
      t.early_data_header_name = "Sec-WebSocket-Protocol";
    }
    return t;
  }
  return undefined;
}

function parsePins(raw) {
  const out = [];
  for (const s of String(raw || "").split(/[\s,;]+/)) {
    const pin = s.trim().toLowerCase().replace(/:/g, "");
    if (/^[0-9a-f]{64}$/.test(pin) && !out.includes(pin)) out.push(pin);
  }
  return out;
}

function parseUrlLink(link) {
  const u = new URL(link.trim());
  const proto = u.protocol.replace(":", "").toLowerCase();
  const cred = safeDecode(u.username);
  const server = u.hostname.replace(/^\[|\]$/g, "");
  const port = Number(u.port || 443);
  if (!server || !cred) throw new Error("sunucu veya kimlik eksik");
  const q = u.searchParams;
  const netType = (q.get("type") || "tcp").toLowerCase();
  const host = q.get("host") || server;
  const sni = q.get("sni") || q.get("peer") || host;
  const name = safeDecode(u.hash.replace(/^#/, "")) || `${server} (${proto})`;
  const ob = { type: proto, tag: "proxy", server, server_port: port };
  if (proto === "vless") {
    ob.uuid = cred;
    ob.packet_encoding = "xudp";
    if (q.get("flow")) ob.flow = q.get("flow");
    const enc = (q.get("encryption") || "").trim();
    if (enc && enc !== "none") ob.encryption = enc;
  } else {
    ob.password = cred;
  }
  const security = (q.get("security") || (proto === "trojan" ? "tls" : "none")).toLowerCase();
  if (security === "reality") {
    const pbk = (q.get("pbk") || "").trim();
    if (!pbk) throw new Error("Reality linkinde pbk eksik");
    ob.tls = realityTlsBlock(sni, q.get("fp"), pbk, (q.get("sid") || "").trim());
  } else {
    ob.tls = tlsBlock(sni, netType, q.get("alpn"), q.get("fp"), security === "tls");
  }
  ob.transport = transportBlock(netType, host, q.get("path"), q.get("serviceName"), q.get("mode"), parseExtra(q.get("extra")));
  // Panelin okul pini (pcs) yalnizca Xray'e giden hatlarda tutulur; sing-box bu alani tanimaz.
  const pins = parsePins(q.get("pcs"));
  if (needsXray(ob) && ob.tls && !isReality(ob) && pins.length) ob.tls.pins = pins;
  const metaNet = security === "reality" ? "reality" : netType;
  const encrypted = Boolean((proto === "vless" && ob.encryption) || security === "reality");
  return { name, ob, meta: { proto, net: metaNet, server, cred, encrypted } };
}

// sing-box'in VMess AES-128-GCM uygulamasi Xray 26 sunucusuyla uyumsuz ("unknown security type"),
// auto da AES donanimi olan cihazlarda AES'e duser. Sunucu istemcinin sectigini kabul ettigi icin chacha kullan.
function vmessSecurity(scy) {
  const s = String(scy || "auto").toLowerCase();
  return s === "auto" || s === "aes-128-gcm" ? "chacha20-poly1305" : s;
}

function decodeBase64Flexible(raw) {
  const norm = String(raw || "").trim().replace(/-/g, "+").replace(/_/g, "/");
  const pad = norm.length % 4 ? "=".repeat(4 - (norm.length % 4)) : "";
  return Buffer.from(norm + pad, "base64").toString("utf8");
}

function parseVmess(link) {
  const raw = link.trim().replace(/^vmess:\/\//i, "");
  const d = JSON.parse(decodeBase64Flexible(raw));
  const server = String(d.add || "").trim();
  const id = String(d.id || "").trim();
  if (!server || !id) throw new Error("vmess sunucu veya id eksik");
  const netType = String(d.net || "tcp").toLowerCase();
  const host = d.host || server;
  const sni = d.sni || host;
  const ob = {
    type: "vmess", tag: "proxy", server, server_port: Number(d.port || 443),
    uuid: id, security: vmessSecurity(d.scy), alter_id: Number(d.aid || 0),
  };
  ob.tls = tlsBlock(sni, netType, d.alpn, d.fp, d.tls === "tls");
  ob.transport = transportBlock(netType, host, d.path, d.path);
  return { name: d.ps || `${server} (vmess)`, ob, meta: { proto: "vmess", net: netType, server, cred: id, encrypted: true } };
}

function hasLinkScheme(text) {
  const low = String(text || "").trim().toLowerCase();
  return LINK_SCHEMES.some((p) => low.startsWith(p));
}

function parseLink(link) {
  const s = String(link || "").trim();
  const low = s.toLowerCase();
  if (low.startsWith("vmess://")) return parseVmess(s);
  if (low.startsWith("vless://") || low.startsWith("trojan://")) return parseUrlLink(s);
  throw new Error("desteklenmeyen link");
}

function profileId(meta, ob) {
  const t = (ob && ob.transport) || {};
  const tls = (ob && ob.tls) || {};
  const parts = [
    meta.proto,
    meta.net,
    meta.server,
    ob && ob.server_port ? String(ob.server_port) : "443",
    tls.server_name || "",
    t.host || (t.headers && t.headers.Host) || "",
    t.path || t.service_name || "",
    (ob && ob.encryption) || "",
    meta.cred,
  ];
  return `p-${crypto.createHash("sha1").update(parts.join("|")).digest("hex").slice(0, 12)}`;
}

function makeProfile(ob, name, source, id) {
  const netType = isReality(ob) ? "reality" : ((ob.transport && ob.transport.type) || "tcp");
  const encrypted = Boolean(
    ob.type === "vmess"
    || (ob.type === "vless" && ob.encryption && ob.encryption !== "none")
    || netType === "reality",
  );
  const meta = {
    proto: ob.type,
    net: netType,
    server: ob.server,
    cred: ob.uuid || ob.password || "",
    encrypted,
  };
  return { id: id || profileId(meta, ob), name: name || ob.server, domain: ob.server, outbound: ob, meta, source };
}

const PROXY_TYPES = ["vless", "vmess", "trojan", "shadowsocks", "hysteria2", "tuic"];

function proxyOutboundFromConfig(cfg) {
  const ob = (cfg && Array.isArray(cfg.outbounds) ? cfg.outbounds : []).find((o) => o && PROXY_TYPES.includes(o.type) && o.server);
  if (!ob) return null;
  const copy = JSON.parse(JSON.stringify(ob));
  copy.tag = "proxy";
  delete copy.detour;
  return copy;
}

function normalizeSubscription(input, defaultServer) {
  const t = String(input || "").trim();
  if (/^https?:\/\//i.test(t)) {
    const u = new URL(t);
    u.hash = "";
    u.protocol = "https:";
    // Eski ?format=... varsa koruma, diger query parametrelerini (or. ?token=...) koru.
    u.searchParams.delete("format");
    return u.href;
  }
  const token = t.replace(/^\/?sub\//, "").trim();
  if (!/^[A-Za-z0-9_-]{8,64}$/.test(token)) throw new Error("Geçersiz abonelik kodu");
  return `https://${defaultServer}/sub/${token}`;
}

function migrateSubscriptionUrl(url, defaultServer, legacyServers = []) {
  if (!url || !defaultServer) return url;
  try {
    const u = new URL(url);
    const legacy = legacyServers.map((s) => String(s || "").toLowerCase());
    if (legacy.includes(u.hostname.toLowerCase())) {
      u.hostname = defaultServer;
      return u.href;
    }
    return url;
  } catch {
    return url;
  }
}

function parseSubUserinfo(header) {
  const raw = String(header || "").trim();
  if (!raw) return null;
  const out = {};
  for (const part of raw.split(/[;,]+/)) {
    const m = /^\s*(upload|download|total|expire)\s*=\s*(\d+)\s*$/i.exec(part);
    if (!m) continue;
    out[m[1].toLowerCase()] = Number(m[2]);
  }
  if (out.upload === undefined && out.download === undefined && out.total === undefined && out.expire === undefined) {
    return null;
  }
  return {
    upload: Math.max(0, out.upload || 0),
    download: Math.max(0, out.download || 0),
    total: Math.max(0, out.total || 0),
    expire: Math.max(0, out.expire || 0),
  };
}

function parseSubscription(text) {
  let t = String(text || "").trim();
  if (!t) throw new Error("abonelik bos");
  if (!t.startsWith("{") && !t.startsWith("[") && !t.includes("://")) {
    const decoded = decodeBase64Flexible(t);
    if (decoded.includes("://")) t = decoded.trim();
  }
  let links;
  if (t.startsWith("{") || t.startsWith("[")) {
    const j = JSON.parse(t);
    if (Array.isArray(j.links)) links = j.links;
    else if (Array.isArray(j.nodes)) links = j.nodes.map((n) => n.vless || n.trojan || n.vmess || "");
    else if (Array.isArray(j)) links = j.map((n) => (typeof n === "string" ? n : n.vless || n.trojan || n.vmess || ""));
    else throw new Error("abonelik bicimi taninmadi");
  } else {
    links = t.split(/\r?\n/);
  }
  // Uzak listeden yalnizca link kabul edilir; tam sing-box config'i (inbound vb.) kabul edilmez.
  const profiles = [];
  for (const l of links) {
    const s = String(l || "").trim();
    if (!hasLinkScheme(s)) continue;
    try {
      const { name, ob } = parseLink(s);
      const p = makeProfile(ob, name, "remote");
      if (!profiles.some((x) => x.id === p.id)) profiles.push(p);
    } catch (e) {
      console.warn("link atlandi:", e.message);
    }
  }
  if (!profiles.length) throw new Error("abonelikte desteklenen hat yok");
  return profiles;
}

// ---------------------------------------------------------------------------
// sing-box yapilandirmasi (1.12+ / 1.14.2 bicimi)
// ---------------------------------------------------------------------------

const TRANSPORT_FOR = { xh: "xhttp", direct: "reality", upg: "httpupgrade", ws: "ws", grpc: "grpc" };

function needsXray(outbound) {
  if (!outbound) return false;
  if (isReality(outbound)) return true;
  if (outbound.transport && outbound.transport.type === "xhttp") return true;
  if (outbound.type === "vless" && outbound.encryption && outbound.encryption !== "none") return true;
  return false;
}

// Protokol secimi: ayni abonelikteki istenen tasiyicili kardes hat.
// Direkt IP (Reality) ve XHTTP protokol/sunucu farkindan bagimsiz olarak ayni anahtarla eslesir.
function pickProfile(store, id, transport, opts = {}) {
  const list = (store && store.profiles) || [];
  const base = list.find((p) => p.id === id);
  if (!base) throw new Error("Düğüm yok");
  const want = TRANSPORT_FOR[transport];
  if (!want || base.meta.net === want) return base;
  if (want === "reality") {
    const direct = list.find((p) => p.meta.net === "reality" && p.meta.cred === base.meta.cred)
      || list.find((p) => p.meta.net === "reality");
    if (!direct) throw new Error("Abonelikte Direkt IP (Reality) hattı yok; panelden sunucu IP'sini girin.");
    return direct;
  }
  if (want === "xhttp") {
    const xh = list.find((p) => p.meta.net === "xhttp" && p.meta.cred === base.meta.cred)
      || list.find((p) => p.meta.net === "xhttp");
    if (!xh) throw new Error("Bu düğüm için XHTTP hattı yok; listeden başka bir hat seçin.");
    return xh;
  }
  // MITM aginda (veya Reality'den geciste) sifreli kardes hatlari (or. VMess AEAD) one al.
  const sameCredNet = list.filter((p) => p.meta.cred === base.meta.cred && p.meta.net === want);
  const exact = sameCredNet.find((p) => p.meta.proto === base.meta.proto && p.meta.server === base.meta.server);
  if (opts.preferEncrypted) {
    const enc = sameCredNet.find((p) => p.meta.encrypted);
    if (enc) return enc;
  }
  const sibling = exact
    || (base.meta.net === "reality" && (sameCredNet.find((p) => p.meta.encrypted) || sameCredNet[0]));
  if (!sibling) throw new Error(`Bu düğüm için ${transport.toUpperCase()} hattı yok; listeden başka bir hat seçin.`);
  return sibling;
}

// Akilli otomatik yedekleme sirasi: secili hattan baslar, baglanamazsa ayni kullanicinin
// ag kosuluna en uygun diger hatlarini (MEB'de sifreli hatlar once) dener.
function fallbackCandidates(store, baseId, { mitm = false } = {}) {
  const list = (store && store.profiles) || [];
  const base = list.find((p) => p.id === baseId);
  if (!base) return [];
  const siblings = list.filter((p) => p.meta && p.meta.cred === base.meta.cred);
  const score = (p) => {
    const n = p.meta.net;
    const enc = p.meta.encrypted ? 0 : 10;
    if (mitm) {
      // Okul aginda: XHTTP(sifreli) > VMess UPG > VMess WS > VLESS UPG > WS > gRPC; Reality en son
      if (n === "xhttp") return 1 + enc;
      if (n === "httpupgrade") return 2 + enc;
      if (n === "ws") return 3 + enc;
      if (n === "grpc") return 4 + enc;
      return 99;
    }
    // Normal agda: Reality > XHTTP(sifreli) > HTTPUpgrade > WS > gRPC
    if (n === "reality") return 1;
    if (n === "xhttp") return 2 + enc;
    if (n === "httpupgrade") return 3 + enc;
    if (n === "ws") return 4 + enc;
    if (n === "grpc") return 5 + enc;
    return 50;
  };
  const rest = siblings.filter((p) => p.id !== base.id).sort((a, b) => score(a) - score(b));
  return [base, ...rest];
}

function formatBypassCidrs(ips, { ipv6 = true } = {}) {
  const out = [];
  const seen = new Set();
  for (const raw of Array.isArray(ips) ? ips : []) {
    const ip = String(raw || "").trim();
    const ver = net.isIP(ip);
    if (!ver) continue;
    if (ver === 4) {
      if (ip.startsWith("127.") || ip === "0.0.0.0") continue;
      const cidr = `${ip}/32`;
      if (!seen.has(cidr)) { seen.add(cidr); out.push(cidr); }
    } else if (ver === 6 && ipv6 !== false) {
      const low = ip.toLowerCase();
      if (low === "::1" || low === "::") continue;
      const cidr = `${ip}/128`;
      if (!seen.has(cidr)) { seen.add(cidr); out.push(cidr); }
    }
  }
  return out;
}

// sing-box her zaman on yuzdedir (proxy/TUN, DNS, yonlendirme). XHTTP, Reality ve VLESS Encryption
// hatlarinda trafik yerel SOCKS ile Xray'e verilir; sunucuya Xray baglanir.
function buildCoreConfig(outbound, { tun, insecure, uplink, localPort, xrayPort, xrayProcess, xrayPath, platform, ipv6 = true, bypassIps = [], apiPort = 0, apiSecret = "" }) {
  const viaXray = needsXray(outbound);
  let ob;
  if (viaXray) {
    ob = { type: "socks", tag: "proxy", server: "127.0.0.1", server_port: xrayPort, version: "5", udp_fragment: true };
  } else {
    ob = JSON.parse(JSON.stringify(outbound));
    ob.tag = "proxy";
    if (ob.tls && !isReality(ob)) ob.tls.insecure = Boolean(insecure);
    if (uplink) ob.detour = "uplink";
  }
  const outbounds = [ob, { type: "direct", tag: "direct" }];
  if (uplink && !viaXray) outbounds.push({ type: "http", tag: "uplink", server: uplink.server, server_port: uplink.server_port });

  const cfg = {
    log: { level: "warn", timestamp: true },
    dns: {
      servers: [{ type: "local", tag: "local", prefer_go: true }],
      strategy: "ipv4_only",
    },
    inbounds: [{ type: "mixed", tag: "mixed-in", listen: "127.0.0.1", listen_port: localPort }],
    outbounds,
    route: {
      rules: [
        { action: "sniff" },
        { ip_is_private: true, outbound: "direct" },
        { domain_suffix: DIRECT_DOMAINS, outbound: "direct" },
      ],
      final: "proxy",
      auto_detect_interface: true,
      default_domain_resolver: "local",
    },
  };
  // QUIC (udp/443) TCP tabanli tunellerde (ozellikle TUN ve XHTTP'de) cift-tikaniklik/takilma yapar;
  // reddedilince tarayicilar aninda HTTP/2 TCP'ye duser ve sayfalar/videolar hizli acilir.
  if (tun || (outbound && outbound.transport && outbound.transport.type === "xhttp")) {
    cfg.route.rules.push({ network: "udp", port: 443, action: "reject" });
  }
  if (tun) {
    // 198.18.0.1/30 (RFC 2544) Docker/MEB 172.16-31 aglariyla cakismaz; IPv6 aciksa IPv6 CIDR eklenerek
    // dual-stack aglarda IPv6 trafik/DNS sizintisi TUN icinde yakalanip kapatilir.
    // Cekirdekte IPv6 kapaliysa (Linux disable_ipv6=1) yalnizca IPv4 verilir, aksi halde tun-in acilmaz.
    // gvisor stack TCP+UDP'yi tamamen userspace'te isler: hem Windows Public Wi-Fi guvenlik duvarinin
    // hem Linux UFW/firewalld (INPUT DROP) ve rp_filter'in kernel TCP paketlerini dusurmesini onler.
    const stack = "gvisor";
    const tunAddress = ipv6 === false
      ? ["198.18.0.1/30"]
      : ["198.18.0.1/30", "fdfe:dcba:9876::1/126"];
    // VPN sunucusu (veya kurum proxy'si) IP'lerini kernel yonlendirme tablosunda TUN disinda tut:
    // boylece ayri surec olan aether-xray'in sunucu paketleri hic TUN'a girmeden fiziksel NIC'ten cikar
    // (find_process/FUSE veya strict_route dongusu olusmaz).
    const autoBypass = [];
    if (uplink && uplink.server && net.isIP(uplink.server)) autoBypass.push(uplink.server);
    else if (!uplink && outbound && outbound.server && net.isIP(outbound.server)) autoBypass.push(outbound.server);
    const bypassCidrs = formatBypassCidrs([...bypassIps, ...autoBypass], { ipv6 });
    const tunInbound = {
      type: "tun", tag: "tun-in", interface_name: "aether-tun",
      address: tunAddress,
      mtu: 1400,
      auto_route: true, strict_route: true, stack,
    };
    if (bypassCidrs.length) tunInbound.route_exclude_address = bypassCidrs;
    cfg.inbounds.unshift(tunInbound);
    const directHosts = [outbound && outbound.server, uplink && uplink.server]
      .filter((h) => h && !net.isIP(h));
    const dnsRules = [
      { domain_suffix: DIRECT_DOMAINS, server: "local" },
      { query_type: "AAAA", action: "predefined", rcode: "NOERROR" },
    ];
    if (directHosts.length) {
      dnsRules.unshift({ domain: Array.from(new Set(directHosts)), server: "local" });
    }
    cfg.dns = {
      servers: [
        { type: "https", tag: "remote", server: "1.1.1.1", detour: "proxy" },
        { type: "local", tag: "local", prefer_go: true },
      ],
      rules: dnsRules,
      final: "remote",
      strategy: "ipv4_only",
    };
    // hijack-dns, Xray bypass kuralindan ONCE gelir: boylece Xray'in sanal TUN DNS'ine (198.18.0.2:53)
    // yaptigi sorgular fiziksel NIC'e dusup kaybolmaz, directHosts kuraliyla local DNS'ten cevaplanir.
    cfg.route.rules.splice(1, 0, { protocol: "dns", action: "hijack-dns" });
    const bypassRules = [];
    if (bypassCidrs.length) bypassRules.push({ ip_cidr: bypassCidrs, outbound: "direct" });
    if (viaXray) {
      cfg.route.find_process = true;
      if (xrayPath) bypassRules.push({ process_path: [xrayPath], outbound: "direct" });
      if (xrayProcess) bypassRules.push({ process_name: [xrayProcess], outbound: "direct" });
    }
    if (bypassRules.length) cfg.route.rules.splice(2, 0, ...bypassRules);
    cfg.route.rules.push({ ip_version: 6, action: "reject" });
  }
  if (apiPort && Number.isInteger(apiPort) && apiPort > 0) {
    cfg.experimental = {
      clash_api: {
        external_controller: `127.0.0.1:${apiPort}`,
        ...(apiSecret ? { secret: String(apiSecret) } : {}),
      },
    };
  }
  return cfg;
}

// Xray 26'da allowInsecure yok: ya tam dogrulama ya pin. Sira: SSL denetimi varsa agin CA'lari,
// zincir gelmediyse sunucu sertifikasi, o da yoksa abonelikteki okul pini. Yoklama basarisizsa
// yalnizca abonelik pini (panel gercek Cloudflare zincirini de ekler); o da yoksa tam dogrulama.
function xrayPins(outbound, network) {
  const linkPins = (outbound.tls && outbound.tls.pins) || [];
  if (!network) return linkPins;
  if (!network.mitm) return [];
  if (network.pins && network.pins.length) return network.pins;
  if (network.leaf) return [network.leaf];
  return linkPins;
}

// Xray: 127.0.0.1:socksPort SOCKS -> VLESS XHTTP / VLESS Encryption / VLESS Reality.
// Reality Xray 26.9.8+ ile X25519MLKEM768 ister (sing-box 1.14.2 uyumsuz); bu yuzden
// Reality hatlari da gomulu Xray 26.9.9 cekirdegiyle calisir.
function buildXrayConfig(outbound, { pins, uplink, socksPort, dialAddress }) {
  const t = outbound.transport || {};
  const tls = outbound.tls;
  const reality = isReality(outbound);
  const netType = t.type || "tcp";
  // TUN acikken (kurum proxy'si yoksa) onceden cozulen IP ile dogrudan baglan;
  // TLS SNI ve HTTP Host yine alan adi olarak kalir, Xray icerde DNS dongusune girmez.
  const serverAddr = (!uplink && dialAddress && net.isIP(dialAddress)) ? dialAddress : outbound.server;
  const stream = {
    network: netType,
    security: reality ? "reality" : (tls ? "tls" : "none"),
  };
  if (netType === "xhttp") {
    stream.xhttpSettings = { path: t.path || "/", host: t.host || outbound.server, mode: t.mode || "packet-up" };
    if (t.extra) stream.xhttpSettings.extra = t.extra;
  } else if (netType === "httpupgrade") {
    stream.httpupgradeSettings = { path: t.path || "/", host: t.host || outbound.server };
  } else if (netType === "ws") {
    const base = t.path || "/";
    const sep = base.includes("?") ? "&" : "?";
    const wsPath = t.max_early_data ? `${base}${sep}ed=${t.max_early_data}` : base;
    stream.wsSettings = { path: wsPath, host: (t.headers && t.headers.Host) || outbound.server };
  } else if (netType === "grpc") {
    stream.grpcSettings = { serviceName: t.service_name || "" };
  }
  if (reality) {
    stream.realitySettings = {
      serverName: tls.server_name || outbound.server,
      fingerprint: (tls.utls && tls.utls.fingerprint) || "chrome",
      publicKey: tls.reality.public_key,
      shortId: tls.reality.short_id || "",
    };
  } else if (tls) {
    stream.tlsSettings = {
      serverName: tls.server_name || outbound.server,
      fingerprint: (tls.utls && tls.utls.fingerprint) || "chrome",
      alpn: tls.alpn && tls.alpn.length ? tls.alpn : (netType === "xhttp" ? ["h2", "http/1.1"] : ["http/1.1"]),
    };
    if (pins && pins.length) stream.tlsSettings.pinnedPeerCertSha256 = pins.join(",");
  }
  if (uplink) stream.sockopt = { dialerProxy: "uplink" };

  let proxyOutbound;
  if (outbound.type === "trojan") {
    proxyOutbound = {
      tag: "proxy",
      protocol: "trojan",
      settings: { servers: [{ address: serverAddr, port: outbound.server_port, password: outbound.password }] },
      streamSettings: stream,
    };
  } else if (outbound.type === "vmess") {
    proxyOutbound = {
      tag: "proxy",
      protocol: "vmess",
      settings: { vnext: [{ address: serverAddr, port: outbound.server_port, users: [{ id: outbound.uuid, security: outbound.security || "chacha20-poly1305" }] }] },
      streamSettings: stream,
    };
  } else {
    const user = { id: outbound.uuid, encryption: outbound.encryption || "none" };
    if (outbound.flow) user.flow = outbound.flow;
    proxyOutbound = {
      tag: "proxy",
      protocol: "vless",
      settings: { vnext: [{ address: serverAddr, port: outbound.server_port, users: [user] }] },
      streamSettings: stream,
    };
  }

  const outbounds = [proxyOutbound];
  if (uplink) outbounds.push({ tag: "uplink", protocol: "http", settings: { servers: [{ address: uplink.server, port: uplink.server_port }] } });
  return {
    log: { loglevel: "warning" },
    inbounds: [{ tag: "socks-in", listen: "127.0.0.1", port: socksPort, protocol: "socks", settings: { auth: "noauth", udp: true } }],
    outbounds,
  };
}

function parseIp(text) {
  const t = String(text || "");
  const m = t.match(/^ip=([0-9a-f.:]+)$/im);
  const candidate = m ? m[1] : t.trim().split(/\s+/)[0];
  return net.isIP(candidate) ? candidate : "";
}

// ---------------------------------------------------------------------------
// TUN yetki yukseltme yardimcilari (Linux pkexec / FUSE + Windows UAC)
// ---------------------------------------------------------------------------

const PKEXEC_AUTH_MARKER = "__AETHER_AUTH_OK__";

// POSIX sh (dash + bash) uyumlu pkexec koruyucu kabugu:
// 1) Yetki alindigi anda stderr'e PKEXEC_AUTH_MARKER yazar (Electron sifre bekleme zaman asimini durdurur).
// 2) Electron iptal etmediyse stdin'den "START" bekler; iptal edildiyse aether-core'u hic baslatmadan cikar.
// 3) Root calisiyorsa ve Linux cekirdeginde siki rp_filter=1 aciksa (CachyOS/Arch/Fedora/Ubuntu vb.)
//    TUN politika yonlendirmesinin paket dusurmemesi icin gecici olarak gevsek moda (2) alir, cikista geri yukler.
// 4) Ana kabuk dogrudan aether-core'u (wait "$P") bekler: cekirdek hata verip erken kapanirsa
//    kabuk ASLA stdin'de asili kalmaz, gercek cikis koduyla aninda cikar.
// 5) Arka plan gozcu (builtin read <&3) Electron stdin'i kapattiginda veya coktugunde SIGTERM -> SIGKILL gonderir.
function buildPkexecWrapper() {
  return [
    "exec 3<&0",
    `printf '${PKEXEC_AUTH_MARKER}\\n' >&2`,
    "IFS= read -r CMD <&3 || exit 0",
    '[ "$CMD" = "START" ] || exit 0',
    'RP_ALL=""',
    'RP_DEF=""',
    'if [ "$(id -u 2>/dev/null)" = "0" ]; then',
    '  [ -w /proc/sys/net/ipv4/conf/all/rp_filter ] && RP_ALL=$(cat /proc/sys/net/ipv4/conf/all/rp_filter 2>/dev/null || true)',
    '  [ -w /proc/sys/net/ipv4/conf/default/rp_filter ] && RP_DEF=$(cat /proc/sys/net/ipv4/conf/default/rp_filter 2>/dev/null || true)',
    '  [ "$RP_ALL" = "1" ] && { printf "2" > /proc/sys/net/ipv4/conf/all/rp_filter 2>/dev/null || true; }',
    '  [ "$RP_DEF" = "1" ] && { printf "2" > /proc/sys/net/ipv4/conf/default/rp_filter 2>/dev/null || true; }',
    "fi",
    "restore_rp() {",
    '  [ "$RP_ALL" = "1" ] && { printf "1" > /proc/sys/net/ipv4/conf/all/rp_filter 2>/dev/null || true; }',
    '  [ "$RP_DEF" = "1" ] && { printf "1" > /proc/sys/net/ipv4/conf/default/rp_filter 2>/dev/null || true; }',
    "}",
    '"$1" run -c "$2" </dev/null 3<&- &',
    "P=$!",
    "(",
    "  exec >/dev/null 2>&1",
    "  while IFS= read -r _ <&3; do :; done",
    '  kill -TERM "$P" 2>/dev/null',
    "  sleep 2",
    '  kill -KILL "$P" 2>/dev/null',
    ") &",
    "W=$!",
    "exec 3<&-",
    'trap \'kill -TERM "$P" 2>/dev/null\' TERM INT HUP',
    'wait "$P"',
    "RC=$?",
    'kill "$W" 2>/dev/null || true',
    "restore_rp",
    'exit "$RC"',
  ].join("\n");
}

// Linux AppImage/tar.gz icin tek seferlik sifresiz TUN kurulum betigi (pkexec ile 1 kez calisir).
// Cekirdegi root sahipligindeki sabit bir yola kurar, yalnizca cap_net_admin + cap_net_bind_service verir,
// siki rp_filter=1 olan dagitimlarda TUN yonlendirmesi icin gevsek moda (2) alir ve systemd-resolved icin
// tek seferlik polkit kurali (49-aether-resolved.rules) yukler.
function buildTunInstallScript(destPath = "/usr/local/lib/aether/aether-core") {
  const dir = path.posix.dirname(destPath);
  return [
    "set -eu",
    'SETCAP=$(command -v setcap 2>/dev/null || true)',
    'for p in /usr/sbin/setcap /sbin/setcap /usr/bin/setcap; do',
    '  [ -z "$SETCAP" ] && [ -x "$p" ] && SETCAP="$p"',
    "done",
    'if [ -z "$SETCAP" ]; then echo "SETCAP_MISSING" >&2; exit 41; fi',
    `install -d -m 0755 -o root -g root "${dir}"`,
    `install -m 0755 -o root -g root "$1" "${destPath}.new"`,
    `"$SETCAP" cap_net_admin,cap_net_bind_service+ep "${destPath}.new"`,
    `mv -f "${destPath}.new" "${destPath}"`,
    "if [ -d /etc/sysctl.d ]; then",
    '  printf "# Aether VPN TUN policy routing (RFC 3704 loose rp_filter)\\nnet.ipv4.conf.all.rp_filter = 2\\nnet.ipv4.conf.default.rp_filter = 2\\n" > /etc/sysctl.d/99-aether-vpn.conf',
    "  chmod 0644 /etc/sysctl.d/99-aether-vpn.conf",
    "fi",
    "for f in /proc/sys/net/ipv4/conf/*/rp_filter; do",
    '  printf "2" > "$f" 2>/dev/null || true',
    "done",
    "if [ -d /etc/polkit-1/rules.d ]; then",
    '  CALLER_USER=""',
    '  if [ -n "${PKEXEC_UID:-}" ]; then',
    '    CALLER_USER="$(id -nu "$PKEXEC_UID" 2>/dev/null || true)"',
    '  elif [ -n "${SUDO_USER:-}" ]; then',
    '    CALLER_USER="$SUDO_USER"',
    "  fi",
    '  USER_COND=""',
    '  if [ -n "$CALLER_USER" ]; then',
    `    SAFE_USER="$(printf '%s' "$CALLER_USER" | tr -cd 'a-zA-Z0-9._-')"`,
    '    [ -n "$SAFE_USER" ] && USER_COND="subject.user == \\"$SAFE_USER\\" || "',
    "  fi",
    "  cat > /etc/polkit-1/rules.d/49-aether-resolved.rules <<POLKIT_EOF",
    "// Aether VPN: allow passwordless per-link DNS configuration via systemd-resolved",
    "polkit.addRule(function(action, subject) {",
    '    if ((action.id == "org.freedesktop.resolve1.set-dns-servers" ||',
    '         action.id == "org.freedesktop.resolve1.set-domains" ||',
    '         action.id == "org.freedesktop.resolve1.set-default-route" ||',
    '         action.id == "org.freedesktop.resolve1.revert") &&',
    "        subject.local && subject.active &&",
    '        (${USER_COND}subject.isInGroup("wheel") || subject.isInGroup("sudo"))) {',
    "        return polkit.Result.YES;",
    "    }",
    "});",
    "POLKIT_EOF",
    "  chmod 0644 /etc/polkit-1/rules.d/49-aether-resolved.rules",
    `  printf 'ok\\n' > "${dir}/resolved-polkit.ok"`,
    `  chmod 0644 "${dir}/resolved-polkit.ok"`,
    "fi",
  ].join("\n");
}

function classifyPkexecExit(code, stderr, authConfirmed) {
  if (authConfirmed) return null;
  const low = String(stderr || "").toLowerCase();
  if (code === 126 || low.includes("dismissed") || low.includes("request dismissed")) {
    return { fatal: true, code: "AUTH_CANCELLED", message: "Yönetici şifresi iptal edildi." };
  }
  if (low.includes("no authentication agent")) {
    return {
      fatal: true,
      code: "NO_POLKIT_AGENT",
      message: "Polkit yetki aracı bulunamadı. Masaüstü yetki servisini etkinleştirin veya terminalden setcap uygulayın.",
    };
  }
  if (code === 127 || low.includes("not authorized") || low.includes("error executing command")) {
    return {
      fatal: true,
      code: "AUTH_FAILED",
      message: "Yönetici yetkilendirmesi başarısız oldu. Şifreyi kontrol edin veya terminalden setcap uygulayın.",
    };
  }
  return {
    fatal: true,
    code: "AUTH_FAILED",
    message: `Yetkilendirme başlatılamadı (pkexec çıkış kodu ${code ?? "?"}).`,
  };
}

function unescapeMountPath(raw) {
  return String(raw || "").replace(/\\([0-7]{3})/g, (_m, oct) => String.fromCharCode(parseInt(oct, 8)));
}

function parseProcMounts(text) {
  const out = [];
  for (const line of String(text || "").split(/\r?\n/)) {
    const trimmed = line.trim();
    if (!trimmed || trimmed.startsWith("#")) continue;
    const parts = trimmed.split(/\s+/);
    if (parts.length < 4) continue;
    out.push({
      mountpoint: unescapeMountPath(parts[1]),
      fstype: parts[2].toLowerCase(),
      options: parts[3].split(","),
    });
  }
  return out;
}

function mountForPath(targetPath, mounts) {
  const p = String(targetPath || "");
  if (!p || !Array.isArray(mounts)) return null;
  let best = null;
  for (const m of mounts) {
    const mp = m.mountpoint;
    const matches = mp === "/"
      ? p.startsWith("/")
      : p === mp || p.startsWith(`${mp}/`);
    if (matches && (!best || mp.length > best.mountpoint.length)) best = m;
  }
  return best;
}

// AppImage FUSE baglantisi (/tmp/.mount_*) veya kullaniciya ozel FUSE/ecryptfs/NFS baglantilari
// Linux'ta root (pkexec) tarafindan okunup calistirilamaz (EACCES).
function needsRootStaging(targetPath, mounts) {
  const p = String(targetPath || "");
  if (!p) return false;
  if (p.includes("/.mount_")) return true;
  const m = mountForPath(p, mounts);
  if (!m) return false;
  if (m.fstype === "fuseblk") return false;
  if (m.fstype === "fuse" || m.fstype.startsWith("fuse.")) {
    return !m.options.includes("allow_other") && !m.options.includes("allow_root");
  }
  return ["ecryptfs", "nfs", "nfs4", "cifs", "smb3"].includes(m.fstype);
}

function isMountNoExec(targetPath, mounts) {
  const m = mountForPath(targetPath, mounts);
  return Boolean(m && m.options.includes("noexec"));
}

function quoteWinArg(arg) {
  const s = String(arg || "");
  if (!s) return '""';
  if (!/[\s"]/.test(s)) return s;
  return `"${s.replace(/(\\*)"/g, '$1$1\\"').replace(/(\\+)$/, "$1$1")}"`;
}

function formatPowerShellArgList(args) {
  return (Array.isArray(args) ? args : [])
    .map((a) => `'${quoteWinArg(a).replace(/'/g, "''")}'`)
    .join(",");
}

module.exports = {
  DIRECT_DOMAINS,
  LINK_SCHEMES,
  PKEXEC_AUTH_MARKER,
  buildCoreConfig,
  buildPkexecWrapper,
  buildTunInstallScript,
  buildXrayConfig,
  classifyPkexecExit,
  fallbackCandidates,
  formatBypassCidrs,
  formatPowerShellArgList,
  hasLinkScheme,
  isMountNoExec,
  isReality,
  makeProfile,
  migrateSubscriptionUrl,
  mountForPath,
  needsRootStaging,
  needsXray,
  normalizeSubscription,
  parseIp,
  parseLink,
  parseProcMounts,
  parseSubUserinfo,
  parseSubscription,
  pickProfile,
  proxyOutboundFromConfig,
  quoteWinArg,
  xrayPins,
};
