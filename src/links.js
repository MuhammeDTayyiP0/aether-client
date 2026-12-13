"use strict";
// Saf yardimcilar: link ayristirma, abonelik, sing-box (1.12+) ve Xray (XHTTP) yapilandirmasi.
// Electron'a bagli degil; node ile test edilebilir.
const crypto = require("crypto");
const net = require("net");

const LINK_SCHEMES = ["vless://", "trojan://", "vmess://"];

// ---------------------------------------------------------------------------
// Link -> sing-box outbound
// ---------------------------------------------------------------------------

function tlsBlock(sni, net, alpnRaw, fp, enabled) {
  if (!enabled) return undefined;
  const alpn = alpnRaw ? String(alpnRaw).split(",").map((s) => s.trim()).filter(Boolean) : [];
  return {
    enabled: true,
    server_name: sni,
    insecure: false,
    alpn: alpn.length ? alpn : net === "grpc" ? ["h2"] : net === "xhttp" ? ["h2", "http/1.1"] : ["http/1.1"],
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

function transportBlock(net, host, pathValue, serviceName, mode, extra) {
  // xhttp sing-box'ta yok; bu hatlar Xray cekirdegiyle calisir (buildXrayConfig).
  if (net === "xhttp") {
    const t = { type: "xhttp", host, path: pathValue || "/", mode: mode || "packet-up" };
    if (extra) t.extra = extra;
    return t;
  }
  if (net === "grpc") return { type: "grpc", service_name: serviceName || "aether-grpc" };
  if (net === "httpupgrade") return { type: "httpupgrade", host, path: pathValue || "/" };
  if (net === "ws") {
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

function parseUrlLink(link) {
  const u = new URL(link.trim());
  const proto = u.protocol.replace(":", "");
  const cred = decodeURIComponent(u.username);
  const server = u.hostname.replace(/^\[|\]$/g, "");
  const port = Number(u.port || 443);
  const q = u.searchParams;
  const net = (q.get("type") || "tcp").toLowerCase();
  const host = q.get("host") || server;
  const sni = q.get("sni") || q.get("peer") || host;
  const name = decodeURIComponent(u.hash.replace(/^#/, "")) || `${server} (${proto})`;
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
    ob.tls = tlsBlock(sni, net, q.get("alpn"), q.get("fp"), security === "tls");
  }
  ob.transport = transportBlock(net, host, q.get("path"), q.get("serviceName"), q.get("mode"), parseExtra(q.get("extra")));
  // Panelin okul pini (pcs) yalnizca Xray'e giden hatlarda tutulur; sing-box bu alani tanimaz.
  const pins = parsePins(q.get("pcs"));
  if (needsXray(ob) && ob.tls && !isReality(ob) && pins.length) ob.tls.pins = pins;
  const metaNet = security === "reality" ? "reality" : net;
  const encrypted = Boolean((proto === "vless" && ob.encryption) || security === "reality");
  return { name, ob, meta: { proto, net: metaNet, server, cred, encrypted } };
}

function parsePins(raw) {
  const out = [];
  for (const s of String(raw || "").split(/[\s,;]+/)) {
    const pin = s.trim().toLowerCase().replace(/:/g, "");
    if (/^[0-9a-f]{64}$/.test(pin) && !out.includes(pin)) out.push(pin);
  }
  return out;
}

// sing-box'in VMess AES-128-GCM uygulamasi Xray 26 sunucusuyla uyumsuz ("unknown security type"),
// auto da AES donanimi olan cihazlarda AES'e duser. Sunucu istemcinin sectigini kabul ettigi icin chacha kullan.
function vmessSecurity(scy) {
  const s = String(scy || "auto").toLowerCase();
  return s === "auto" || s === "aes-128-gcm" ? "chacha20-poly1305" : s;
}

function parseVmess(link) {
  const raw = link.trim().replace(/^vmess:\/\//i, "");
  const d = JSON.parse(Buffer.from(raw, "base64").toString("utf8"));
  const server = d.add;
  const net = String(d.net || "tcp").toLowerCase();
  const host = d.host || server;
  const sni = d.sni || host;
  const ob = {
    type: "vmess", tag: "proxy", server, server_port: Number(d.port || 443),
    uuid: d.id, security: vmessSecurity(d.scy), alter_id: Number(d.aid || 0),
  };
  ob.tls = tlsBlock(sni, net, d.alpn, d.fp, d.tls === "tls");
  ob.transport = transportBlock(net, host, d.path, d.path);
  return { name: d.ps || `${server} (vmess)`, ob, meta: { proto: "vmess", net, server, cred: d.id } };
}

function parseLink(link) {
  const s = String(link || "").trim();
  if (s.startsWith("vmess://")) return parseVmess(s);
  if (s.startsWith("vless://") || s.startsWith("trojan://")) return parseUrlLink(s);
  throw new Error("desteklenmeyen link");
}

function profileId(meta) {
  return `p-${crypto.createHash("sha1").update(`${meta.proto}|${meta.net}|${meta.server}|${meta.cred}`).digest("hex").slice(0, 12)}`;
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
  return { id: id || profileId(meta), name: name || ob.server, domain: ob.server, outbound: ob, meta, source };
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
    u.search = "";
    u.hash = "";
    u.protocol = "https:";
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

function parseSubscription(text) {
  let t = String(text || "").trim();
  if (!t) throw new Error("abonelik bos");
  if (!t.startsWith("{") && !t.startsWith("[") && !t.includes("://")) {
    const decoded = Buffer.from(t, "base64").toString("utf8");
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
    if (!LINK_SCHEMES.some((p) => s.startsWith(p))) continue;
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
// sing-box yapilandirmasi (1.12+ bicimi)
// ---------------------------------------------------------------------------

const TRANSPORT_FOR = { xh: "xhttp", direct: "reality", upg: "httpupgrade", ws: "ws", grpc: "grpc" };

function needsXray(outbound) {
  if (!outbound) return false;
  if (isReality(outbound)) return true;
  if (outbound.transport && outbound.transport.type === "xhttp") return true;
  if (outbound.type === "vless" && outbound.encryption && outbound.encryption !== "none") return true;
  return false;
}

// Protokol secimi: ayni abonelikteki (ayni sunucu + anahtar) istenen tasiyicili kardes hat.
// Direkt IP (Reality) farkli sunucu adresi tasidigindan ayni anahtarla eslesir.
function pickProfile(store, id, transport) {
  const base = store.profiles.find((p) => p.id === id);
  if (!base) throw new Error("Düğüm yok");
  const want = TRANSPORT_FOR[transport];
  if (!want || base.meta.net === want) return base;
  if (want === "reality") {
    const direct = store.profiles.find((p) => p.meta.net === "reality" && p.meta.cred === base.meta.cred)
      || store.profiles.find((p) => p.meta.net === "reality");
    if (!direct) throw new Error("Abonelikte Direkt IP (Reality) hattı yok; panelden sunucu IP'sini girin.");
    return direct;
  }
  const sibling = store.profiles.find((p) => p.meta.proto === base.meta.proto && p.meta.server === base.meta.server
    && p.meta.cred === base.meta.cred && p.meta.net === want)
    || (base.meta.net === "reality" && store.profiles.find((p) => p.meta.cred === base.meta.cred && p.meta.net === want));
  if (!sibling) throw new Error(`Bu düğüm için ${transport.toUpperCase()} hattı yok; listeden başka bir hat seçin.`);
  return sibling;
}

// sing-box her zaman on yuzdedir (proxy/TUN, DNS, yonlendirme). XHTTP ve VLESS Encryption
// hatlarinda trafik yerel SOCKS ile Xray'e verilir; sunucuya Xray baglanir.
function buildCoreConfig(outbound, { tun, insecure, uplink, localPort, xrayPort, xrayProcess }) {
  const viaXray = needsXray(outbound);
  let ob;
  if (viaXray) {
    ob = { type: "socks", tag: "proxy", server: "127.0.0.1", server_port: xrayPort, version: "5" };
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
      servers: [{ type: "local", tag: "local" }],
      strategy: "ipv4_only",
    },
    inbounds: [{ type: "mixed", tag: "mixed-in", listen: "127.0.0.1", listen_port: localPort }],
    outbounds,
    route: {
      rules: [
        { action: "sniff" },
        { ip_is_private: true, outbound: "direct" },
        { domain_suffix: ["gov.tr", "edu.tr"], outbound: "direct" },
      ],
      final: "proxy",
      auto_detect_interface: true,
      default_domain_resolver: "local",
    },
  };
  // QUIC (udp/443) XHTTP'nin kucuk POST'larina bolunurse tarayici takilir; reddedilince aninda TCP'ye duser.
  if (outbound && outbound.transport && outbound.transport.type === "xhttp") {
    cfg.route.rules.push({ network: "udp", port: 443, action: "reject" });
  }
  if (tun) {
    cfg.inbounds.unshift({
      type: "tun", tag: "tun-in", interface_name: "aether-tun",
      address: ["172.19.0.1/30"], auto_route: true, strict_route: true, stack: "mixed",
    });
    cfg.dns = {
      servers: [
        { type: "https", tag: "remote", server: "1.1.1.1", detour: "proxy" },
        { type: "local", tag: "local" },
      ],
      rules: [{ domain_suffix: ["gov.tr", "edu.tr"], server: "local" }],
      final: "remote",
      strategy: "ipv4_only",
    };
    cfg.route.rules.splice(1, 0, { protocol: "dns", action: "hijack-dns" });
    // Xray'in kendi baglantilari (ve DNS sorgusu) TUN'a geri girerse dongu olur: dogrudan cikar.
    if (viaXray) cfg.route.rules.splice(1, 0, { process_name: [xrayProcess], outbound: "direct" });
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
function buildXrayConfig(outbound, { pins, uplink, socksPort }) {
  const t = outbound.transport || {};
  const tls = outbound.tls;
  const reality = isReality(outbound);
  const netType = reality ? (t.type || "tcp") : (t.type || "xhttp");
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
    const wsPath = t.max_early_data ? `${t.path || "/"}?ed=${t.max_early_data}` : (t.path || "/");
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
  const user = { id: outbound.uuid, encryption: outbound.encryption || "none" };
  if (outbound.flow) user.flow = outbound.flow;
  const outbounds = [{
    tag: "proxy",
    protocol: "vless",
    settings: { vnext: [{ address: outbound.server, port: outbound.server_port, users: [user] }] },
    streamSettings: stream,
  }];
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

module.exports = {
  LINK_SCHEMES,
  buildCoreConfig,
  buildXrayConfig,
  isReality,
  makeProfile,
  migrateSubscriptionUrl,
  needsXray,
  normalizeSubscription,
  parseIp,
  parseLink,
  parseSubscription,
  pickProfile,
  proxyOutboundFromConfig,
  xrayPins,
};
