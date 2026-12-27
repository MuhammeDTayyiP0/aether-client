// node test/links.test.js — link ayristirma, sing-box config ve TUN/yetki yardimcilari testleri
const assert = require("assert");
const { spawn } = require("child_process");
const fs = require("fs");
const os = require("os");
const path = require("path");
const L = require("../src/links");

const UUID = "56c95c41-4193-46ad-9f33-494cbd6a688e";
const D = "vpn.example.com";
const vmess = (o) => `vmess://${Buffer.from(JSON.stringify(o)).toString("base64")}`;
const LINKS = [
  `vless://${UUID}@${D}:443?encryption=none&type=httpupgrade&host=${D}&path=%2Fp-upg&security=tls&sni=${D}&fp=chrome&alpn=http%2F1.1#A%20%C2%B7%20VLESS%20UPG`,
  `vless://${UUID}@${D}:443?encryption=none&type=ws&host=${D}&path=%2Fp&security=tls&sni=${D}&fp=chrome&alpn=http%2F1.1#VLESS%20WS`,
  `trojan://${UUID}@${D}:443?type=ws&host=${D}&path=%2Fp-trws&security=tls&sni=${D}&fp=chrome&alpn=http%2F1.1#Trojan%20WS`,
  `trojan://${UUID}@${D}:443?type=grpc&serviceName=svc-trpc&mode=gun&security=tls&sni=${D}&alpn=h2&pcs=ab#Trojan%20gRPC`,
  vmess({ v: "2", ps: "VMess UPG", add: D, port: "443", id: UUID, aid: "0", scy: "auto", net: "httpupgrade", type: "none", host: D, path: "/p-vmup", tls: "tls", sni: D, alpn: "http/1.1", fp: "chrome" }),
  vmess({ v: "2", ps: "VMess gRPC", add: D, port: "443", id: UUID, aid: "0", scy: "chacha20-poly1305", net: "grpc", type: "gun", host: D, path: "svc-vmpc", tls: "tls", sni: D }),
  `vless://${UUID}@${D}:443?encryption=none&type=xhttp&host=${D}&path=%2Fp-xh&mode=packet-up&security=tls&sni=${D}&fp=chrome&alpn=h2%2Chttp%2F1.1&pcs=ab#VLESS%20XHTTP`,
  "ss://YWVzLTEyOC1nY206eA@h:443#atlanmali",
];

let failed = 0;
function test(name, fn) {
  try {
    fn();
    console.log(`ok   ${name}`);
  } catch (e) {
    failed += 1;
    console.log(`FAIL ${name}\n     ${e.message}`);
  }
}

const b64 = Buffer.from(LINKS.join("\n")).toString("base64");
const profiles = L.parseSubscription(b64);

test("base64 abonelik: desteklenmeyen link atlanir", () => assert.strictEqual(profiles.length, 7));
test("json abonelik (links) ayni sonucu verir", () => {
  const j = L.parseSubscription(JSON.stringify({ links: LINKS }));
  assert.deepStrictEqual(j.map((p) => p.id), profiles.map((p) => p.id));
});
test("uzak tam sing-box config'i kabul edilmez", () => {
  const evil = { nodes: [{ config: { inbounds: [{ type: "mixed", listen: "0.0.0.0" }], outbounds: [{ type: "direct" }] } }] };
  assert.throws(() => L.parseSubscription(JSON.stringify(evil)));
});
test("yol yuzde kodlamasi bir kez cozulur", () => {
  const [p] = L.parseSubscription(`vless://${UUID}@h.com:443?type=ws&security=tls&path=%2Fa%25b#n`);
  assert.strictEqual(p.outbound.transport.path, "/a%b");
});
test("vmess auto/aes -> chacha20-poly1305 (sing-box AES Xray 26 ile uyumsuz)", () => {
  const vm = profiles.filter((p) => p.meta.proto === "vmess");
  assert.ok(vm.every((p) => p.outbound.security === "chacha20-poly1305"));
});
test("alpn: ws/upg http/1.1, grpc h2", () => {
  const byNet = Object.fromEntries(profiles.map((p) => [`${p.meta.proto}/${p.meta.net}`, p.outbound.tls.alpn.join()]));
  assert.strictEqual(byNet["vless/httpupgrade"], "http/1.1");
  assert.strictEqual(byNet["trojan/grpc"], "h2");
  assert.strictEqual(byNet["vmess/grpc"], "h2");
});
test("kardes hat secimi (UPG -> WS / gRPC)", () => {
  const store = { profiles };
  const upg = profiles.find((p) => p.meta.proto === "vless" && p.meta.net === "httpupgrade");
  assert.strictEqual(L.pickProfile(store, upg.id, "ws").outbound.transport.path, "/p");
  assert.strictEqual(L.pickProfile(store, upg.id, "auto").id, upg.id);
  assert.throws(() => L.pickProfile(store, upg.id, "grpc"), /gRPC|GRPC/);
});
test("abonelik kodu normallestirme", () => {
  assert.strictEqual(L.normalizeSubscription("sub/1_Du84Bvh5-TaW_UmlCzeg", D), `https://${D}/sub/1_Du84Bvh5-TaW_UmlCzeg`);
  assert.strictEqual(L.normalizeSubscription(`http://${D}/sub/abcdefgh?format=json#x`, "x"), `https://${D}/sub/abcdefgh`);
  assert.strictEqual(L.normalizeSubscription(`http://${D}/api?token=abc123&format=json`, "x"), `https://${D}/api?token=abc123`);
  assert.throws(() => L.normalizeSubscription("admin", D));
});
test("eski alan adi gecisi (vpn.geldesat.com -> 12bmuminleri.geldesat.com)", () => {
  const next = "12bmuminleri.geldesat.com";
  const legacy = ["vpn.geldesat.com"];
  assert.strictEqual(
    L.migrateSubscriptionUrl("https://vpn.geldesat.com/sub/1_Du84Bvh5-TaW_UmlCzeg", next, legacy),
    "https://12bmuminleri.geldesat.com/sub/1_Du84Bvh5-TaW_UmlCzeg",
  );
  assert.strictEqual(
    L.migrateSubscriptionUrl("https://VPN.GELDESAT.COM/sub/abcdefgh", next, legacy),
    "https://12bmuminleri.geldesat.com/sub/abcdefgh",
  );
  assert.strictEqual(
    L.migrateSubscriptionUrl("https://other.example.com/sub/abcdefgh", next, legacy),
    "https://other.example.com/sub/abcdefgh",
  );
  assert.strictEqual(L.migrateSubscriptionUrl("", next, legacy), "");
  assert.strictEqual(L.migrateSubscriptionUrl("not-a-url", next, legacy), "not-a-url");
});
test("ip ayristirma (cloudflare trace / duz metin / IPv6)", () => {
  assert.strictEqual(L.parseIp("fl=1\nh=x\nip=88.1.2.3\nts=1"), "88.1.2.3");
  assert.strictEqual(L.parseIp("188.119.8.194\n"), "188.119.8.194");
  assert.strictEqual(L.parseIp("2a02:ff0::1"), "2a02:ff0::1");
  assert.strictEqual(L.parseIp("<html>"), "");
});
test("config: proxy modu, dogrulama acik", () => {
  const cfg = L.buildCoreConfig(profiles[0].outbound, { tun: false, insecure: false, uplink: null, localPort: 17890 });
  assert.strictEqual(cfg.outbounds[0].tls.insecure, false);
  assert.strictEqual(cfg.inbounds.length, 1);
  assert.strictEqual(cfg.inbounds[0].listen, "127.0.0.1");
  assert.ok(cfg.route.auto_detect_interface);
  assert.ok(!JSON.stringify(cfg).includes("\"sniff\":true"), "eski inbound sniff alani olmamali");
});
test("config: TUN + ag denetimi + kurum proxy'si", () => {
  const up = { server: "10.0.0.1", server_port: 8080 };
  const cfg = L.buildCoreConfig(profiles[2].outbound, { tun: true, insecure: true, uplink: up, localPort: 17890 });
  assert.strictEqual(cfg.inbounds[0].type, "tun");
  assert.strictEqual(cfg.outbounds[0].tls.insecure, true);
  assert.strictEqual(cfg.outbounds[0].detour, "uplink");
  assert.ok(cfg.route.rules.some((r) => r.action === "hijack-dns"));
  assert.ok(!cfg.dns.servers.some((s) => s.detour === "direct"), "bos direct detour sing-box'ta hata verir");
});

const xh = profiles.find((p) => p.meta.net === "xhttp");
test("xhttp linki Xray gerektirir", () => {
  assert.ok(L.needsXray(xh.outbound));
  assert.ok(!L.needsXray(profiles[0].outbound));
  assert.deepStrictEqual(xh.outbound.tls.alpn, ["h2", "http/1.1"]);
  assert.strictEqual(xh.outbound.transport.mode, "packet-up");
});
test("xray config: okul agi pinleri ve kurum proxy'si", () => {
  const x = L.buildXrayConfig(xh.outbound, { pins: ["aa", "bb"], uplink: { server: "10.0.0.1", server_port: 8080 }, socksPort: 17891 });
  const st = x.outbounds[0].streamSettings;
  assert.strictEqual(st.network, "xhttp");
  assert.strictEqual(st.xhttpSettings.path, "/p-xh");
  assert.strictEqual(st.tlsSettings.pinnedPeerCertSha256, "aa,bb");
  assert.ok(!("allowInsecure" in st.tlsSettings), "Xray 26 allowInsecure'u reddeder");
  assert.strictEqual(st.sockopt.dialerProxy, "uplink");
  assert.strictEqual(x.inbounds[0].port, 17891);
});
test("xray config: normal agda pin yok (tam dogrulama)", () => {
  const x = L.buildXrayConfig(xh.outbound, { pins: [], uplink: null, socksPort: 17891 });
  assert.ok(!("pinnedPeerCertSha256" in x.outbounds[0].streamSettings.tlsSettings));
});
test("sing-box: xhttp hattinda socks -> Xray, TUN'da hijack-dns Xray kuralindan once + directHosts", () => {
  const cfg = L.buildCoreConfig(xh.outbound, {
    tun: true, insecure: true, uplink: { server: "proxy.school.local", server_port: 8080 },
    localPort: 17890, xrayPort: 17891, xrayProcess: "aether-xray.exe", xrayPath: "C:\\aether\\aether-xray.exe", platform: "win32",
  });
  assert.deepStrictEqual(cfg.outbounds[0], { type: "socks", tag: "proxy", server: "127.0.0.1", server_port: 17891, version: "5", udp_fragment: true });
  assert.ok(!cfg.outbounds.some((o) => o.tag === "uplink"), "kurum proxy'si Xray tarafinda");
  assert.strictEqual(cfg.inbounds[0].stack, "gvisor", "Windows TUN gvisor stack kullanmali");
  assert.strictEqual(cfg.inbounds[0].mtu, 1400, "TUN MTU 1400 olmali (PPPoE/LTE/WARP PMTUD uyumu)");
  assert.deepStrictEqual(cfg.inbounds[0].address, ["198.18.0.1/30", "fdfe:dcba:9876::1/126"]);
  assert.strictEqual(cfg.route.find_process, true);
  const iDns = cfg.route.rules.findIndex((r) => r.action === "hijack-dns");
  const iProc = cfg.route.rules.findIndex((r) => r.process_path || r.process_name);
  assert.ok(iDns > 0 && iDns < iProc, "hijack-dns Xray bypass kuralindan once gelmeli (TUN DNS karadeligini onler)");
  assert.ok(cfg.dns.rules[0].domain.includes(D) && cfg.dns.rules[0].domain.includes("proxy.school.local"), "upstream alan adlari local DNS ile cozulmeli");
  assert.ok(cfg.dns.rules.some((r) => r.query_type === "AAAA" && r.rcode === "NOERROR"), "AAAA sizintisi engellenmeli");
  assert.ok(cfg.route.rules.some((r) => r.ip_version === 6 && r.action === "reject"), "IPv6 sizintisi engellenmeli");
});
test("QUIC (udp/443) TUN modunda ve XHTTP'de reddedilir, proxy+WS'de dokunulmaz", () => {
  const quic = (r) => r.network === "udp" && r.port === 443 && r.action === "reject";
  const x = L.buildCoreConfig(xh.outbound, { tun: true, insecure: false, uplink: null, localPort: 17890, xrayPort: 17891, xrayProcess: "aether-xray.exe" });
  assert.ok(x.route.rules.some(quic));
  const iProc = x.route.rules.findIndex((r) => r.process_path || r.process_name);
  assert.ok(iProc < x.route.rules.findIndex(quic), "Xray sureci QUIC kuralindan once dogrudan cikmali");
  const wsTun = L.buildCoreConfig(profiles[1].outbound, { tun: true, insecure: false, uplink: null, localPort: 17890 });
  assert.ok(wsTun.route.rules.some(quic), "TUN modunda WS uzerinde de QUIC reddedilmeli");
  const wsProxy = L.buildCoreConfig(profiles[1].outbound, { tun: false, insecure: false, uplink: null, localPort: 17890 });
  assert.ok(!wsProxy.route.rules.some(quic), "Proxy modunda WS uzerinde QUIC kuralina gerek yok");
});
test("Subscription-Userinfo basligi ayristirilir", () => {
  assert.deepStrictEqual(
    L.parseSubUserinfo("upload=1024; download=2048; total=53687091200; expire=1800000000"),
    { upload: 1024, download: 2048, total: 53687091200, expire: 1800000000 },
  );
  assert.strictEqual(L.parseSubUserinfo(""), null);
  assert.strictEqual(L.parseSubUserinfo("invalid-header"), null);
});
test("buildCoreConfig: apiPort verildiginde clash_api eklenir, verilmezse eklenmez", () => {
  const plain = L.buildCoreConfig(profiles[0].outbound, { tun: false, insecure: false, uplink: null, localPort: 17890 });
  assert.ok(!("experimental" in plain));
  const withApi = L.buildCoreConfig(profiles[0].outbound, { tun: false, insecure: false, uplink: null, localPort: 17890, apiPort: 17895, apiSecret: "sec123" });
  assert.deepStrictEqual(withApi.experimental, { clash_api: { external_controller: "127.0.0.1:17895", secret: "sec123" } });
});
const PIN_A = "a".repeat(64);
const PIN_B = "B".repeat(64);
const [xhPinned] = L.parseSubscription(
  `vless://${UUID}@${D}:443?type=xhttp&path=%2Fp-xh&security=tls&sni=${D}&pcs=${PIN_A}%2C${PIN_B}%2Czz#XH`,
);
test("xhttp: linkteki pcs gecerli pinlere ayrilir, sing-box hatlarina eklenmez", () => {
  assert.deepStrictEqual(xhPinned.outbound.tls.pins, [PIN_A, PIN_B.toLowerCase()]);
  assert.ok(!("pins" in xh.outbound.tls), "gecersiz pcs (ab) yok sayilir");
  const [grpc] = L.parseSubscription(`trojan://${UUID}@${D}:443?type=grpc&security=tls&pcs=${PIN_A}#G`);
  assert.ok(!("pins" in grpc.outbound.tls));
});
test("xray pin secimi: ag CA'lari > yaprak > abonelik pini; normal agda tam dogrulama", () => {
  const o = xhPinned.outbound;
  assert.deepStrictEqual(L.xrayPins(o, { mitm: true, pins: ["ca"], leaf: "lf" }), ["ca"]);
  assert.deepStrictEqual(L.xrayPins(o, { mitm: true, pins: [], leaf: "lf" }), ["lf"]);
  assert.deepStrictEqual(L.xrayPins(o, { mitm: true, pins: [], leaf: "" }), o.tls.pins);
  assert.deepStrictEqual(L.xrayPins(o, { mitm: false, pins: [], leaf: "" }), []);
  assert.deepStrictEqual(L.xrayPins(o, null), o.tls.pins, "yoklama basarisiz: abonelik pini");
  assert.deepStrictEqual(L.xrayPins(xh.outbound, null), [], "pin yoksa tam dogrulama");
});
test("kardes hat secimi: XH", () => {
  const upg = profiles.find((p) => p.meta.proto === "vless" && p.meta.net === "httpupgrade");
  assert.strictEqual(L.pickProfile({ profiles }, upg.id, "xh").meta.net, "xhttp");
});

const VLESS_ENC = "mlkem768x25519plus.native.0rtt.TEST_PUB_KEY_123";
const EXTRA_OBJ = { xPaddingBytes: "100-500", xmux: { maxConcurrency: "16-32", hKeepAlivePeriod: 30 } };
const [xhEnc] = L.parseSubscription(
  `vless://${UUID}@104.16.132.229:443?encryption=${encodeURIComponent(VLESS_ENC)}&type=xhttp&host=${D}&path=%2Fp-xh&mode=packet-up&extra=${encodeURIComponent(JSON.stringify(EXTRA_OBJ))}&security=tls&sni=${D}&fp=chrome&alpn=h2%2Chttp%2F1.1#XH%20Enc`,
);
test("vless encryption + xhttp extra + clean IP ayristirma ve xray config", () => {
  assert.strictEqual(xhEnc.outbound.server, "104.16.132.229");
  assert.strictEqual(xhEnc.outbound.tls.server_name, D);
  assert.strictEqual(xhEnc.outbound.encryption, VLESS_ENC);
  assert.strictEqual(xhEnc.meta.encrypted, true);
  assert.ok(L.needsXray(xhEnc.outbound));
  const x = L.buildXrayConfig(xhEnc.outbound, { pins: [], uplink: null, socksPort: 17891 });
  assert.strictEqual(x.outbounds[0].settings.vnext[0].users[0].encryption, VLESS_ENC);
  assert.strictEqual(x.outbounds[0].settings.vnext[0].address, "104.16.132.229");
  assert.strictEqual(x.outbounds[0].streamSettings.tlsSettings.serverName, D);
  assert.deepStrictEqual(x.outbounds[0].streamSettings.xhttpSettings.extra, EXTRA_OBJ);
});

const [realityNode] = L.parseSubscription(
  `vless://${UUID}@203.0.113.10:8443?encryption=none&flow=xtls-rprx-vision&security=reality&sni=www.microsoft.com&fp=chrome&pbk=TEST_PBK_KEY&sid=0123456789abcdef&type=tcp#Direkt%20IP`,
);
test("direkt IP reality ayristirma ve xray config (X25519MLKEM768 uyumu)", () => {
  assert.ok(L.isReality(realityNode.outbound));
  assert.ok(L.needsXray(realityNode.outbound), "Reality Xray 26.9.9 cekirdegiyle calismali");
  assert.strictEqual(realityNode.meta.net, "reality");
  assert.strictEqual(realityNode.meta.encrypted, true);
  assert.strictEqual(realityNode.outbound.server, "203.0.113.10");
  assert.strictEqual(realityNode.outbound.server_port, 8443);
  assert.strictEqual(realityNode.outbound.flow, "xtls-rprx-vision");
  const x = L.buildXrayConfig(realityNode.outbound, { pins: [], uplink: null, socksPort: 17891 });
  assert.strictEqual(x.outbounds[0].settings.vnext[0].users[0].flow, "xtls-rprx-vision");
  assert.strictEqual(x.outbounds[0].streamSettings.network, "tcp");
  assert.strictEqual(x.outbounds[0].streamSettings.security, "reality");
  assert.strictEqual(x.outbounds[0].streamSettings.realitySettings.publicKey, "TEST_PBK_KEY");
  assert.strictEqual(x.outbounds[0].streamSettings.realitySettings.shortId, "0123456789abcdef");
  assert.strictEqual(x.outbounds[0].streamSettings.realitySettings.serverName, "www.microsoft.com");
  const cfg = L.buildCoreConfig(realityNode.outbound, { tun: true, insecure: true, uplink: null, localPort: 17890, xrayPort: 17891, xrayProcess: "aether-xray.exe" });
  assert.deepStrictEqual(cfg.outbounds[0], { type: "socks", tag: "proxy", server: "127.0.0.1", server_port: 17891, version: "5", udp_fragment: true });
  assert.ok(cfg.route.rules.some((r) => r.network === "udp" && r.port === 443 && r.action === "reject"), "TUN modunda Reality de TCP uzerinden ciktigi icin QUIC reddedilmeli");
});

test("kardes hat secimi: Cloudflare <-> Direkt IP (Reality)", () => {
  const all = [xhEnc, realityNode, ...profiles];
  const upg = profiles.find((p) => p.meta.proto === "vless" && p.meta.net === "httpupgrade");
  assert.strictEqual(L.pickProfile({ profiles: all }, upg.id, "direct").meta.net, "reality");
  assert.strictEqual(L.pickProfile({ profiles: all }, realityNode.id, "xh").meta.net, "xhttp");
});

test("websocket ?ed=2048 sing-box early data alanlarina ayrilir", () => {
  const [wsEd] = L.parseSubscription(`vless://${UUID}@${D}:443?type=ws&host=${D}&path=%2Fp%3Fed%3D2048&security=tls&sni=${D}#WS-ED`);
  assert.strictEqual(wsEd.outbound.transport.path, "/p");
  assert.strictEqual(wsEd.outbound.transport.max_early_data, 2048);
  assert.strictEqual(wsEd.outbound.transport.early_data_header_name, "Sec-WebSocket-Protocol");
});

test("kardes hat secimi: VMess'ten XH gecisi ve MITM'de sifreli onceligi", () => {
  const vmUpg = profiles.find((p) => p.meta.proto === "vmess" && p.meta.net === "httpupgrade");
  const vlUpg = profiles.find((p) => p.meta.proto === "vless" && p.meta.net === "httpupgrade");
  assert.strictEqual(L.pickProfile({ profiles }, vmUpg.id, "xh").meta.net, "xhttp");
  assert.strictEqual(L.pickProfile({ profiles }, vlUpg.id, "upg", { preferEncrypted: true }).id, vlUpg.id);
  const vlWs = profiles.find((p) => p.meta.proto === "vless" && p.meta.net === "ws");
  assert.strictEqual(L.pickProfile({ profiles }, vlWs.id, "upg", { preferEncrypted: true }).meta.proto, "vmess");
});

test("akilli otomatik yedekleme sirasi (MITM vs Normal)", () => {
  const all = [xhEnc, realityNode, ...profiles];
  const vlWs = profiles.find((p) => p.meta.proto === "vless" && p.meta.net === "ws");
  const mitmOrder = L.fallbackCandidates({ profiles: all }, vlWs.id, { mitm: true });
  assert.strictEqual(mitmOrder[0].id, vlWs.id);
  assert.strictEqual(mitmOrder[1].meta.net, "xhttp");
  const normalOrder = L.fallbackCandidates({ profiles: all }, vlWs.id, { mitm: false });
  assert.strictEqual(normalOrder[1].meta.net, "reality");
});

test("profileId farkli port/SNI/sifreleme icin cakismaz ve % karakteri linki bozmaz", () => {
  const [a, b] = L.parseSubscription([
    `VLESS://${UUID}@104.16.1.1:443?type=ws&sni=a.example.com&path=%2Fa#100% Fast`,
    `vless://${UUID}@104.16.1.1:443?type=ws&sni=b.example.com&path=%2Fb#Node B`,
  ].join("\n"));
  assert.notStrictEqual(a.id, b.id);
  assert.strictEqual(a.name, "100% Fast");
});

test("buildXrayConfig: non-xhttp TCP VLESS Encryption agi tcp kalir", () => {
  const [tcpEnc] = L.parseSubscription(`vless://${UUID}@${D}:443?encryption=${encodeURIComponent(VLESS_ENC)}&security=tls&sni=${D}#TCP-Enc`);
  assert.ok(L.needsXray(tcpEnc.outbound));
  const x = L.buildXrayConfig(tcpEnc.outbound, { pins: [], uplink: null, socksPort: 17891 });
  assert.strictEqual(x.outbounds[0].streamSettings.network, "tcp");
  assert.strictEqual(x.outbounds[0].settings.vnext[0].users[0].encryption, VLESS_ENC);
});

test("buildCoreConfig: ipv6=false yalnizca IPv4 TUN adresi uretir (disable_ipv6 uyumu)", () => {
  const cfgV4 = L.buildCoreConfig(xh.outbound, {
    tun: true, insecure: false, uplink: null, localPort: 17890,
    xrayPort: 17891, xrayProcess: "aether-xray", xrayPath: "/opt/Aether/resources/bin/aether-xray",
    platform: "linux", ipv6: false,
  });
  assert.deepStrictEqual(cfgV4.inbounds[0].address, ["198.18.0.1/30"]);
  assert.strictEqual(cfgV4.inbounds[0].stack, "gvisor");
  assert.ok(L.buildPkexecWrapper().includes("rp_filter"), "Linux pkexec wrapper siki rp_filter'i gevsetip geri yuklemeli");
  const iDns = cfgV4.route.rules.findIndex((r) => r.action === "hijack-dns");
  const iPath = cfgV4.route.rules.findIndex((r) => Array.isArray(r.process_path));
  const iName = cfgV4.route.rules.findIndex((r) => Array.isArray(r.process_name));
  assert.ok(iPath === iDns + 1 && iName === iPath + 1, "process_path ve process_name ayri OR kurallari olmali");
  assert.deepStrictEqual(cfgV4.route.rules[iPath], { process_path: ["/opt/Aether/resources/bin/aether-xray"], outbound: "direct" });
  assert.deepStrictEqual(cfgV4.route.rules[iName], { process_name: ["aether-xray"], outbound: "direct" });
});

test("TUN bypass: route_exclude_address ve xray dialAddress SNI/Host koruyarak donguyu engeller", () => {
  const cfgReal = L.buildCoreConfig(realityNode.outbound, {
    tun: true, insecure: false, uplink: null, localPort: 17890,
    xrayPort: 17891, xrayProcess: "aether-xray", xrayPath: "/opt/aether-xray",
    platform: "linux", ipv6: true,
  });
  assert.deepStrictEqual(cfgReal.inbounds[0].route_exclude_address, ["203.0.113.10/32"]);
  assert.ok(cfgReal.route.rules.some((r) => Array.isArray(r.ip_cidr) && r.ip_cidr.includes("203.0.113.10/32") && r.outbound === "direct"));

  const cfgXh = L.buildCoreConfig(xh.outbound, {
    tun: true, insecure: false, uplink: null, localPort: 17890,
    xrayPort: 17891, xrayProcess: "aether-xray", xrayPath: "/opt/aether-xray",
    platform: "linux", ipv6: false, bypassIps: ["104.21.10.10", "127.0.0.1", "2606:4700::1", "104.21.10.10"],
  });
  assert.deepStrictEqual(cfgXh.inbounds[0].route_exclude_address, ["104.21.10.10/32"]);

  const xDial = L.buildXrayConfig(xh.outbound, { pins: [], uplink: null, socksPort: 17891, dialAddress: "104.21.10.10" });
  assert.strictEqual(xDial.outbounds[0].settings.vnext[0].address, "104.21.10.10");
  assert.strictEqual(xDial.outbounds[0].streamSettings.tlsSettings.serverName, D);
  assert.strictEqual(xDial.outbounds[0].streamSettings.xhttpSettings.host, D);

  // Okul/kurum proxy'si (uplink) varsa CONNECT icin alan adi korunmali
  const xUplink = L.buildXrayConfig(xh.outbound, { pins: [], uplink: { server: "10.0.0.1", server_port: 8080 }, socksPort: 17891, dialAddress: "104.21.10.10" });
  assert.strictEqual(xUplink.outbounds[0].settings.vnext[0].address, D);
});

test("Linux mount & AppImage FUSE root erisim tespiti", () => {
  const sample = [
    "/dev/nvme0n1p2 / ext4 rw,relatime 0 0",
    "tmpfs /tmp tmpfs rw,nosuid,nodev,noexec 0 0",
    "aether.AppImage /tmp/.mount_aether123 fuse.aether ro,nosuid,nodev,user_id=1000 0 0",
    "shared /mnt/shared fuse.sshfs rw,allow_other 0 0",
    "/dev/sda1 /mnt/win fuseblk rw,relatime 0 0",
    "vault /home/ali ecryptfs rw,relatime 0 0",
  ].join("\n");
  const mounts = L.parseProcMounts(sample);
  assert.strictEqual(L.needsRootStaging("/tmp/.mount_aether123/usr/lib/aether/resources/bin/aether-core", mounts), true);
  assert.strictEqual(L.needsRootStaging("/opt/Aether/resources/bin/aether-core", mounts), false);
  assert.strictEqual(L.needsRootStaging("/mnt/shared/aether-core", mounts), false);
  assert.strictEqual(L.needsRootStaging("/mnt/win/aether-core", mounts), false);
  assert.strictEqual(L.needsRootStaging("/home/ali/.config/aether/active.json", mounts), true);
  assert.strictEqual(L.isMountNoExec("/tmp/aether-tun-1000", mounts), true);
  assert.strictEqual(L.isMountNoExec("/var/tmp/aether-tun-1000", mounts), false);
});

test("Linux sifresiz TUN kurulum betigi setcap ve rp_filter=2 icerir", () => {
  const script = L.buildTunInstallScript("/usr/local/lib/aether/aether-core");
  assert.ok(script.includes("cap_net_admin,cap_net_bind_service+ep"));
  assert.ok(script.includes("/usr/local/lib/aether/aether-core"));
  assert.ok(script.includes("99-aether-vpn.conf"));
  assert.ok(script.includes("net.ipv4.conf.all.rp_filter = 2"));
});

test("pkexec cikis kodlari siniflandirmasi (126 iptal, 127 polkit)", () => {
  const c126 = L.classifyPkexecExit(126, "Error executing command as another user: Request dismissed", false);
  assert.strictEqual(c126.code, "AUTH_CANCELLED");
  assert.strictEqual(c126.fatal, true);
  const cAgent = L.classifyPkexecExit(127, "No authentication agent found.", false);
  assert.strictEqual(cAgent.code, "NO_POLKIT_AGENT");
  assert.strictEqual(cAgent.fatal, true);
  const c127 = L.classifyPkexecExit(127, "Error executing command as another user: Not authorized", false);
  assert.strictEqual(c127.code, "AUTH_FAILED");
  assert.strictEqual(L.classifyPkexecExit(1, "boom", true), null);
});

test("Windows PowerShell RunAs arguman kacisi (bosluk ve tirnak)", () => {
  const args = [
    "--aether-data-dir=C:\\Users\\Ali O'Neil\\AppData\\Roaming\\aether-client",
    "--aether-auto-connect",
  ];
  const formatted = L.formatPowerShellArgList(args);
  assert.strictEqual(
    formatted,
    '\'"--aether-data-dir=C:\\Users\\Ali O\'\'Neil\\AppData\\Roaming\\aether-client"\',\'--aether-auto-connect\'',
  );
  assert.strictEqual(L.quoteWinArg("C:\\Users\\Ali Veli\\"), '"C:\\Users\\Ali Veli\\\\"');
});

const asyncTests = [];
function testAsync(name, fn) {
  asyncTests.push({ name, fn });
}

if (process.platform === "linux") {
  function runPkexecWrapperMock(mockScript, onAuth) {
    const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "aether-wrap-test-"));
    const fakeBin = path.join(tmpDir, "fake-core");
    fs.writeFileSync(fakeBin, `#!/bin/sh\n${mockScript}\n`, { mode: 0o755 });
    return new Promise((resolve, reject) => {
      const proc = spawn("sh", ["-c", L.buildPkexecWrapper(), "_", fakeBin, "dummy.json"], {
        stdio: ["pipe", "pipe", "pipe"],
      });
      if (proc.stdin) proc.stdin.on("error", () => {});
      let err = "";
      let handledAuth = false;
      const timer = setTimeout(() => {
        try { proc.kill("SIGKILL"); } catch { /* yok */ }
        reject(new Error(`wrapper zaman asimi; stderr=${err}`));
      }, 6000);
      proc.stderr.on("data", (d) => {
        err += d.toString();
        if (!handledAuth && err.includes(L.PKEXEC_AUTH_MARKER)) {
          handledAuth = true;
          onAuth(proc);
        }
      });
      proc.on("close", (code) => {
        clearTimeout(timer);
        fs.rmSync(tmpDir, { recursive: true, force: true });
        resolve({ code, err, handledAuth });
      });
    });
  }

  testAsync("pkexec wrapper: erken coken cekirdekte asili kalmaz, gercek cikis kodunu doner", async () => {
    const r = await runPkexecWrapperMock('echo "fatal: tun failed" >&2; exit 42', (p) => {
      p.stdin.write("START\n");
    });
    assert.strictEqual(r.handledAuth, true);
    assert.strictEqual(r.code, 42);
    assert.ok(r.err.includes("fatal: tun failed"));
  });

  testAsync("pkexec wrapper: iptal sonrasi stdin kapaliysa cekirdegi hic baslatmadan cikar", async () => {
    const r = await runPkexecWrapperMock('echo "SHOULD_NOT_RUN" >&2; exit 99', (p) => {
      p.stdin.end();
    });
    assert.strictEqual(r.handledAuth, true);
    assert.strictEqual(r.code, 0);
    assert.ok(!r.err.includes("SHOULD_NOT_RUN"));
  });

  testAsync("pkexec wrapper: stdin kapaninca calisan cekirdege SIGTERM gonderir", async () => {
    const script = `exec "${process.execPath}" -e 'process.on("SIGTERM", () => { console.error("CLEAN_TERM"); process.exit(0); }); setInterval(() => {}, 1000);'`;
    const r = await runPkexecWrapperMock(script, (p) => {
      p.stdin.write("START\n");
      setTimeout(() => p.stdin.end(), 250);
    });
    assert.strictEqual(r.handledAuth, true);
    assert.strictEqual(r.code, 0);
    assert.ok(r.err.includes("CLEAN_TERM"));
  });
}

test("kupon kodu, aether:// deep link, cihaz ve ayna baslik ayristirma", () => {
  assert.strictEqual(L.isCouponCode("AETH-ABCD-2345"), true);
  assert.strictEqual(L.isCouponCode("aeth-abcd-2345"), true);
  assert.strictEqual(L.isCouponCode("BAD-1234"), false);

  assert.strictEqual(L.parseDeepLink("aether://sub/tok12345678"), "tok12345678");
  assert.strictEqual(
    L.parseDeepLink("aether://sub/https%3A%2F%2Fvpn.example.com%2Fsub%2Ftok12345678"),
    "https://vpn.example.com/sub/tok12345678",
  );
  assert.strictEqual(L.parseDeepLink("https://vpn.example.com/sub/tok12345678"), null);

  assert.deepStrictEqual(L.parseDevicesHeader("2/5"), { devicesUsed: 2, maxDevices: 5 });
  assert.strictEqual(L.parseDevicesHeader("invalid"), null);

  assert.deepStrictEqual(
    L.parseMirrorsHeader("vlist.example.com, https://b.example.org/path, invalid"),
    ["vlist.example.com", "b.example.org"],
  );
});

(async () => {
  for (const t of asyncTests) {
    try {
      await t.fn();
      console.log(`ok   ${t.name}`);
    } catch (e) {
      failed += 1;
      console.log(`FAIL ${t.name}\n     ${e.message}`);
    }
  }
  if (failed) {
    console.log(`\n${failed} test basarisiz`);
    process.exit(1);
  }
  console.log("\ntum testler gecti");
})();
