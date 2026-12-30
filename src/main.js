const {
  app,
  BrowserWindow,
  ipcMain,
  Tray,
  Menu,
  nativeImage,
  powerMonitor,
  clipboard,
  session,
} = require("electron");
const path = require("path");
const fs = require("fs");
const os = require("os");
const http = require("http");
const net = require("net");
const dns = require("dns");
const tls = require("tls");
const crypto = require("crypto");
const { spawn, execFile, execFileSync } = require("child_process");
const {
  PKEXEC_AUTH_MARKER,
  buildCoreConfig,
  buildPkexecWrapper,
  buildTunInstallScript,
  buildXrayConfig,
  classifyPkexecExit,
  fallbackCandidates,
  formatPowerShellArgList,
  hasLinkScheme,
  isCouponCode,
  isMountNoExec,
  isReality,
  makeProfile,
  migrateSubscriptionUrl,
  needsRootStaging,
  needsXray,
  normalizeSubscription,
  parseDeepLink,
  parseDevicesHeader,
  parseIp,
  parseLink,
  parseMirrorsHeader,
  parseProcMounts,
  parseSubUserinfo,
  parseSubscription,
  pickProfile,
  proxyOutboundFromConfig,
  smartAutoCandidates,
  xrayPins,
} = require("./links");

// Windows UAC ile farkli bir yonetici hesabina yukselindiginde orijinal kullanicinin userData klasorunu koru.
const dataDirArg = process.argv.find((a) => a.startsWith("--aether-data-dir="));
if (dataDirArg) {
  const customDir = dataDirArg.slice("--aether-data-dir=".length).trim();
  if (customDir) {
    try { app.setPath("userData", customDir); } catch { /* yoksay */ }
  }
}
const autoConnectOnLaunch = process.argv.includes("--aether-auto-connect");

// Tek ornek kilidi: ikinci ornek HICBIR hook (before-quit, whenReady) kaydedilmeden cikmali;
// aksi halde birinci ornegin aktif VPN'ini ve proxy-prev.json'unu siler.
const gotLock = app.requestSingleInstanceLock();
if (!gotLock) {
  app.quit();
  process.exit(0);
}

const LOCAL_PORT = 17890;
const PKEXEC_AUTH_TIMEOUT_MS = 90000;
const CORE_PORT_TIMEOUT_MS = 10000;
const DEFAULT_SERVER = "12bmuminleri.geldesat.com";
const LEGACY_SERVERS = ["vpn.geldesat.com"];
// Ana alan adi engellenirse yalnizca kendi sunucumuz icin bu aynadan abonelik denenir.
const SUB_MIRRORS = ["vlist.geldesat.com"];
const MAX_LOGS = 200;

let win = null;
let tray = null;
let child = null;
let childViaPkexec = false;
let xrayChild = null;
let activeId = null;
let lastExitIp = "";
let lastLatencyMs = 0;
let connectedAt = 0;
let sessionUpBytes = 0;
let sessionDownBytes = 0;
let trafficReq = null;
let trafficFallbackTimer = null;
let trafficRetryTimer = null;
let proxyArmed = false;
let proxyNote = "";
let tunActive = false;
let killSwitchActive = false;
let lastConnectArgs = null;
let reconnectTimer = null;
let subRefreshTimer = null;
let metaRefreshTimer = null;
let pendingDeepLink = process.argv.find((a) => /^aether:\/\//i.test(String(a || "").trim())) || null;
let storeCache = null;
let opQueue = Promise.resolve();
const netProbeCache = new Map();
let winProxyPolicyCache = { at: 0, value: "" };
let quitting = false;
let connectSeq = 0;
let stopPromise = null;
let startupVlistErr = null;
const logRing = [];

function runSerialized(fn) {
  const next = opQueue.then(fn, fn);
  opQueue = next.catch(() => {});
  return next;
}

function effectiveLocalPort() {
  const s = loadStore();
  const lp = Number(s && s.settings && s.settings.localPort);
  return Number.isInteger(lp) && lp >= 1024 && lp <= 65535 ? lp : LOCAL_PORT;
}

function pushLog(tag, msg) {
  const line = `${new Date().toISOString().slice(11, 19)} [${tag}] ${String(msg || "").replace(/\s+/g, " ").trim()}`;
  if (!line) return;
  logRing.push(line);
  if (logRing.length > MAX_LOGS) logRing.shift();
}

// ---------------------------------------------------------------------------
// Depolama
// ---------------------------------------------------------------------------

function dataPath(name) {
  return path.join(app.getPath("userData"), name);
}
const storePath = () => dataPath("profiles.json");
const pidPath = () => dataPath("core.pid");
const xrayPidPath = () => dataPath("xray.pid");
const proxyPrevPath = () => dataPath("proxy-prev.json");

function iconFile() {
  const local = path.join(__dirname, "icon.png");
  if (fs.existsSync(local)) return local;
  const packed = path.join(process.resourcesPath || "", "icon.png");
  if (packed && fs.existsSync(packed)) return packed;
  return local;
}

function writeAtomic(file, text, mode = 0o600) {
  fs.mkdirSync(path.dirname(file), { recursive: true, mode: 0o700 });
  const tmp = `${file}.${process.pid}.tmp`;
  fs.writeFileSync(tmp, text, { mode });
  fs.renameSync(tmp, file);
}

function loadStore() {
  if (storeCache) return JSON.parse(JSON.stringify(storeCache));
  const p = storePath();
  let s;
  try {
    s = JSON.parse(fs.readFileSync(p, "utf8"));
  } catch (e) {
    // Bozuk dosyayi sifirlamadan once yedekle
    try {
      if (fs.existsSync(p) && fs.statSync(p).size > 0) {
        fs.copyFileSync(p, `${p}.corrupt.${Date.now()}`);
      }
    } catch { /* yoksay */ }
    s = {};
  }
  storeCache = migrateStore(s);
  return JSON.parse(JSON.stringify(storeCache));
}

function saveStore(data) {
  const clean = migrateStore(data);
  storeCache = JSON.parse(JSON.stringify(clean));
  writeAtomic(storePath(), JSON.stringify(clean, null, 2), 0o600);
}

const DEFAULT_SETTINGS = {
  routingMode: "global",
  dnsPreset: "cloudflare",
  customDns: "",
  bypassDomains: "",
  bypassApps: "",
  blockAds: false,
  ipv6Enabled: false,
  tunMtu: 1400,
  autostart: false,
  autoConnect: false,
  autoReconnect: true,
  killSwitch: false,
  allowLan: false,
  localPort: LOCAL_PORT,
  ambientBg: false,
  subRefreshHours: 12,
};

function normalizeSettings(raw) {
  const s = raw && typeof raw === "object" ? raw : {};
  const routingMode = ["global", "smart_tr", "bypass"].includes(s.routingMode) ? s.routingMode : "global";
  const dnsPreset = ["cloudflare", "google", "quad9", "system", "custom"].includes(s.dnsPreset) ? s.dnsPreset : "cloudflare";
  const mtu = Math.min(1500, Math.max(1280, Number(s.tunMtu) || 1400));
  const lp = Number(s.localPort);
  const localPort = Number.isInteger(lp) && lp >= 1024 && lp <= 65535 ? lp : LOCAL_PORT;
  const subRefreshHours = [0, 6, 12, 24].includes(Number(s.subRefreshHours)) ? Number(s.subRefreshHours) : 12;
  return {
    routingMode,
    dnsPreset,
    customDns: String(s.customDns || "").trim(),
    bypassDomains: String(s.bypassDomains || ""),
    bypassApps: String(s.bypassApps || ""),
    blockAds: Boolean(s.blockAds),
    ipv6Enabled: Boolean(s.ipv6Enabled),
    tunMtu: mtu,
    autostart: Boolean(s.autostart),
    autoConnect: Boolean(s.autoConnect),
    autoReconnect: s.autoReconnect !== false,
    killSwitch: Boolean(s.killSwitch),
    allowLan: Boolean(s.allowLan),
    localPort,
    ambientBg: Boolean(s.ambientBg),
    subRefreshHours,
  };
}

function normalizeServerHost(raw) {
  let s = String(raw || "").trim().toLowerCase();
  s = s.replace(/^https?:\/\//, "").replace(/\/.*$/, "").trim();
  if (!s || LEGACY_SERVERS.some((l) => l.toLowerCase() === s)) return DEFAULT_SERVER;
  return s;
}

function publicAuth(auth) {
  if (!auth || !auth.accessToken || !auth.username) return null;
  return {
    server: normalizeServerHost(auth.server),
    username: String(auth.username || ""),
    name: String(auth.name || ""),
    email: String(auth.email || ""),
    sessionId: String(auth.sessionId || ""),
    mobileSubUrl: String(auth.mobileSubUrl || ""),
  };
}

function migrateStore(s) {
  let auth = null;
  if (s && s.auth && typeof s.auth === "object" && s.auth.accessToken && s.auth.username) {
    auth = {
      server: normalizeServerHost(s.auth.server),
      username: String(s.auth.username).trim(),
      name: String(s.auth.name || "").trim(),
      email: String(s.auth.email || "").trim(),
      accessToken: String(s.auth.accessToken).trim(),
      sessionId: String(s.auth.sessionId || "").trim(),
      mobileSubUrl: String(s.auth.mobileSubUrl || "").trim(),
    };
  }
  const store = {
    profiles: [],
    locale: s.locale === "en" ? "en" : "tr",
    theme: s.theme === "light" ? "light" : "dark",
    mood: ["sage", "apricot", "pearl", "rose"].includes(s.mood) ? s.mood : "sage",
    tunMode: Boolean(s.tunMode),
    autoNode: s.autoNode !== false,
    selectedId: typeof s.selectedId === "string" ? s.selectedId : null,
    selectedProto: ["auto", "xh", "direct", "upg", "ws", "grpc"].includes(s.selectedProto) ? s.selectedProto : "auto",
    favorites: Array.isArray(s.favorites) ? s.favorites.map(String) : [],
    subscription: s.subscription || null,
    auth,
    subInfo: s.subInfo || null,
    remoteAt: s.remoteAt || null,
    network: s.network || null,
    deviceId: typeof s.deviceId === "string" && /^[a-f0-9]{16,64}$/i.test(s.deviceId.trim())
      ? s.deviceId.trim().toLowerCase()
      : crypto.randomBytes(12).toString("hex"),
    mirrors: parseMirrorsHeader(s.mirrors),
    settings: normalizeSettings(s.settings),
  };
  if (store.subscription && store.subscription.url) {
    const migratedUrl = migrateSubscriptionUrl(store.subscription.url, DEFAULT_SERVER, LEGACY_SERVERS);
    if (migratedUrl !== store.subscription.url) {
      store.subscription = { ...store.subscription, url: migratedUrl };
    }
  }
  if (store.network && store.network.host && LEGACY_SERVERS.includes(String(store.network.host).toLowerCase())) {
    store.network = null;
  }
  for (const p of Array.isArray(s.profiles) ? s.profiles : []) {
    if (!p || typeof p !== "object") continue;
    if (p.source !== "local" && !store.subscription && !store.auth) continue;
    if (p.outbound && p.meta && p.meta.net) {
      store.profiles.push(p);
      continue;
    }
    const ob = p.outbound || (p.config && proxyOutboundFromConfig(p.config));
    if (ob) store.profiles.push(makeProfile(ob, p.name, p.source === "remote" ? "remote" : "local", p.id));
  }
  return store;
}

function binPath(base) {
  const name = process.platform === "win32" ? `${base}.exe` : base;
  if (app.isPackaged) return path.join(process.resourcesPath, "bin", name);
  const osDir = { win32: "win", darwin: "mac" }[process.platform] || "linux";
  return path.join(__dirname, "..", "resources", "bin", osDir, name);
}
const corePath = () => binPath("aether-core");
const xrayPath = () => binPath("aether-xray");

// ---------------------------------------------------------------------------
// Durum / IPC yardimcilari
// ---------------------------------------------------------------------------

function detectDesktopEnv() {
  if (process.platform !== "linux") return process.platform;
  const raw = `${process.env.XDG_CURRENT_DESKTOP || ""} ${process.env.DESKTOP_SESSION || ""}`.toLowerCase();
  if (raw.includes("gnome") || raw.includes("cinnamon") || raw.includes("budgie") || raw.includes("pantheon") || raw.includes("unity")) return "gnome";
  if (raw.includes("kde") || raw.includes("plasma")) return "kde";
  if (raw.includes("xfce")) return "xfce";
  if (raw.includes("mate")) return "mate";
  if (raw.includes("lxqt") || raw.includes("lxde")) return "lxqt";
  return raw.trim() || "linux";
}

function systemProxySupportInfo() {
  if (process.platform === "win32") {
    const policy = checkWindowsProxyPolicy();
    if (policy) return { supported: false, reason: policy, desktop: "win32" };
    return { supported: true, reason: proxyNote || "", desktop: "win32" };
  }
  if (process.platform === "darwin") return { supported: false, reason: "macOS sistem proxy desteği sınırlı; TUN modu önerilir.", desktop: "darwin" };
  const de = detectDesktopEnv();
  if (de === "gnome" || de === "kde") {
    return {
      supported: true,
      reason: proxyNote || "Linux'ta Proxy modu açık Firefox veya Flatpak/uygulamaları yönlendirmeyebilir. Tüm sistem için TUN önerilir.",
      desktop: de,
    };
  }
  return {
    supported: false,
    reason: `Bu masaüstünde (${de.toUpperCase()}) tarayıcılar sistem proxy ayarını otomatik okumaz. Tüm sistem için TUN kullanın veya İzole Tarayıcıyı açın.`,
    desktop: de,
  };
}

function send(channel, payload) {
  if (win && !win.isDestroyed()) win.webContents.send(channel, payload);
  if (channel === "status") updateTrayMenu();
}

function statusPayload(extra) {
  const store = loadStore();
  const elevated = isElevated();
  return Object.assign({
    running: Boolean(child),
    activeId,
    coreOk: fs.existsSync(corePath()),
    xrayOk: fs.existsSync(xrayPath()),
    platform: process.platform,
    desktopEnv: detectDesktopEnv(),
    systemProxy: systemProxySupportInfo(),
    version: app.getVersion(),
    exitIp: lastExitIp || "",
    latencyMs: lastLatencyMs || 0,
    connectedAt: connectedAt || 0,
    tunMode: Boolean(store.tunMode),
    tunArmed: Boolean(tunActive),
    killSwitchActive: Boolean(killSwitchActive),
    tunPasswordless: elevated,
    canInstallTunService: process.platform === "linux" && !elevated && hasPkexec(),
    subscription: store.subscription ? maskSubscription(store.subscription.url) : "",
    auth: publicAuth(store.auth),
    network: store.network || null,
  }, extra || {});
}

function maskSubscription(url) {
  try {
    const u = new URL(url);
    const parts = u.pathname.split("/");
    const token = parts.pop() || "";
    return `${u.host}${parts.join("/")}/${token.slice(0, 4)}…`;
  } catch {
    return "";
  }
}

function stripAnsi(s) {
  return String(s || "").replace(/\u001b\[[0-9;]*[A-Za-z]/g, "").replace(/\s+/g, " ").trim();
}

function extractCoreError(buf) {
  const lines = String(buf || "")
    .split(/\r?\n/)
    .map((l) => stripAnsi(l))
    .filter((l) => l && l !== PKEXEC_AUTH_MARKER);
  // Xray acilis banner'i ("Xray 26.9.9 ... started") hata degildir; gercek hata satirlarini sec.
  const errLines = lines.filter((l) => (
    /error|fatal|failed|denied|refused|reset|invalid|panic|unable|cannot|wintun|address already in use|not permitted|file exists|no such device|busy/i.test(l)
    && !/^Xray\s+\d/i.test(l)
    && !/started$/i.test(l)
  ));
  if (errLines.length) return errLines.slice(-2).join(" | ").slice(-260);
  const nonBanner = lines.filter((l) => !/^Xray\s+\d|^A unified platform/i.test(l) && !/started$/i.test(l));
  return nonBanner.slice(-2).join(" | ").slice(-220);
}

function friendlyErr(e) {
  const raw = String((e && e.message) || e || "");
  const s = raw.toLowerCase();
  if (s.includes("wintun")) {
    return "wintun.dll bulunamadı veya antivirüs tarafından engellendi. Windows Defender karantinasını kontrol edin.";
  }
  if (s.includes("certificate") || s.includes("x509") || s.includes("self-signed") || s.includes("self signed")) {
    return "Sunucu sertifikası doğrulanamadı. Ağ SSL denetimi yapıyor olabilir; Yenile'ye basıp tekrar deneyin.";
  }
  if (s.includes("yönetici şifresi iptal") || s.includes("dismissed")) {
    return "Yönetici şifresi iptal edildi.";
  }
  if (s.includes("no authentication agent") || s.includes("polkit yetki aracı")) {
    return "Polkit yetki aracı bulunamadı. Masaüstü yetki servisini etkinleştirin veya terminalden setcap uygulayın.";
  }
  if (s.includes("yönetici şifresi zaman aşım")) {
    return "Yönetici şifresi zaman aşımına uğradı.";
  }
  if (s.includes("cannot assign requested address") || s.includes("eafnosupport")) {
    return "TUN ağ adresi atanamadı (sistemde IPv6 kapalı olabilir). Log Kopyala ile ayrıntıyı kontrol edin.";
  }
  if (s.includes("file exists") && (s.includes("tun") || s.includes("aether-tun"))) {
    return "Önceki TUN arayüzü (aether-tun) hâlâ açık. Birkaç saniye bekleyip tekrar deneyin.";
  }
  if (s.includes("operation not permitted") || s.includes("access is denied") || s.includes("erişim engellendi")) {
    return "TUN modu yönetici yetkisi ister.";
  }
  if (s.includes("reality verification failed")) {
    return "Direkt IP (Reality) doğrulaması başarısız: okul ağı port 8443'ü engelliyor olabilir. XHTTP hattını deneyin.";
  }
  if (s.includes("address already in use") || s.includes("eaddrinuse")) {
    return "Yerel proxy portu (17890) başka bir uygulama tarafından kullanılıyor.";
  }
  if (s.includes("zaman asimi") || s.includes("timeout") || s.includes("tunel yok")) {
    return "Tünel zaman aşımı: bu hat ağda engelleniyor olabilir. XHTTP veya başka bir protokol deneyin.";
  }
  return raw.length > 260 ? `${raw.slice(0, 260)}…` : raw;
}

function isFatalTunError(raw) {
  const s = String(raw || "").toLowerCase();
  return /operation not permitted|permission denied|access is denied|wintun|cannot assign requested address|eafnosupport|file exists|device or resource busy|no such device|address already in use|eaddrinuse|invalid.*tun|polkit|dismissed/.test(s);
}

// ---------------------------------------------------------------------------
// Cekirdek sureci (guvenli, async durdurma ve PID dogrulama)
// ---------------------------------------------------------------------------

function tryExec(cmd, args, timeout = 2500) {
  try {
    return execFileSync(cmd, args, { timeout, windowsHide: true, stdio: ["ignore", "pipe", "pipe"] }).toString().trim();
  } catch {
    return null;
  }
}

function tryExecAsync(cmd, args, timeout = 2500) {
  return new Promise((resolve) => {
    execFile(cmd, args, { timeout, windowsHide: true }, (err, stdout) => {
      if (err) return resolve(null);
      resolve(String(stdout || "").trim());
    });
  });
}

function pidMatchesExpected(pid, expectedName) {
  if (!pid || pid === process.pid) return false;
  if (process.platform === "win32") {
    const out = tryExec("tasklist", ["/FI", `PID eq ${pid}`, "/FO", "CSV", "/NH"]);
    return Boolean(out && out.toLowerCase().includes(expectedName.toLowerCase()));
  }
  try {
    const cmdline = fs.readFileSync(`/proc/${pid}/cmdline`, "utf8").replace(/\0/g, " ");
    return cmdline.toLowerCase().includes(expectedName.toLowerCase());
  } catch {
    return false;
  }
}

function killPidForce(pid) {
  if (!pid) return;
  try {
    if (process.platform === "win32") {
      execFileSync("taskkill", ["/pid", String(pid), "/f", "/t"], { windowsHide: true, stdio: "ignore", timeout: 4000 });
    } else {
      try { process.kill(pid, "SIGTERM"); } catch { /* yok */ }
      setTimeout(() => { try { process.kill(pid, "SIGKILL"); } catch { /* yok */ } }, 600);
    }
  } catch { /* zaten kapanmis */ }
}

function terminateChild(proc, viaPkexec = false) {
  if (!proc) return Promise.resolve();
  if (proc.exitCode !== null || proc.killed) return Promise.resolve();
  return new Promise((resolve) => {
    let settled = false;
    const finish = () => {
      if (settled) return;
      settled = true;
      clearTimeout(hardTimer);
      clearTimeout(doneTimer);
      resolve();
    };
    proc.once("close", finish);
    proc.once("exit", finish);

    if (viaPkexec) {
      // pkexec watchdog: stdin kapaninca root aether-core'a SIGTERM gonderir.
      try { if (proc.stdin && !proc.stdin.destroyed) proc.stdin.end(); } catch { /* yok */ }
    } else if (process.platform === "win32") {
      // Once nazik kapatma (/t, /f olmadan); 1.2sn icinde kapanmazsa /f.
      try {
        execFileSync("taskkill", ["/pid", String(proc.pid), "/t"], { windowsHide: true, stdio: "ignore", timeout: 2500 });
      } catch {
        try { execFileSync("taskkill", ["/pid", String(proc.pid), "/f", "/t"], { windowsHide: true, stdio: "ignore", timeout: 3500 }); } catch { /* yok */ }
      }
    } else {
      try { proc.kill("SIGTERM"); } catch { /* yok */ }
    }

    const hardTimer = setTimeout(() => {
      if (settled) return;
      if (process.platform === "win32") {
        try { execFileSync("taskkill", ["/pid", String(proc.pid), "/f", "/t"], { windowsHide: true, stdio: "ignore", timeout: 3500 }); } catch { /* yok */ }
      } else if (!viaPkexec) {
        try { proc.kill("SIGKILL"); } catch { /* yok */ }
      }
    }, 1200);

    const doneTimer = setTimeout(finish, 2200);
  });
}

function killStale() {
  const pairs = [
    [pidPath(), "aether-core"],
    [xrayPidPath(), "aether-xray"],
  ];
  for (const [file, expected] of pairs) {
    try {
      const pid = parseInt(fs.readFileSync(file, "utf8"), 10);
      if (pid && pidMatchesExpected(pid, expected)) {
        pushLog("core", `eski surec temizleniyor: ${expected} (pid=${pid})`);
        killPidForce(pid);
      }
    } catch { /* pid dosyasi yok */ }
    try { fs.unlinkSync(file); } catch { /* yok */ }
  }
}

function stopTrafficMonitor() {
  if (trafficRetryTimer) { clearTimeout(trafficRetryTimer); trafficRetryTimer = null; }
  if (trafficFallbackTimer) { clearInterval(trafficFallbackTimer); trafficFallbackTimer = null; }
  if (trafficReq) {
    try { trafficReq.destroy(); } catch { /* yok */ }
    trafficReq = null;
  }
  connectedAt = 0;
  sessionUpBytes = 0;
  sessionDownBytes = 0;
}

function startLinuxTunTrafficFallback(proc) {
  if (process.platform !== "linux" || !tunActive || trafficFallbackTimer) return;
  const rxPath = "/sys/class/net/aether-tun/statistics/rx_bytes";
  const txPath = "/sys/class/net/aether-tun/statistics/tx_bytes";
  let prevRx = null;
  let prevTx = null;
  trafficFallbackTimer = setInterval(() => {
    if (child !== proc) return stopTrafficMonitor();
    try {
      // TUN cihazinda tx_bytes cihaza yazilan (internetten inen), rx_bytes cihazdan okunan (yuklenen)
      const rx = Number(fs.readFileSync(rxPath, "utf8").trim()) || 0;
      const tx = Number(fs.readFileSync(txPath, "utf8").trim()) || 0;
      if (prevRx !== null) {
        const upBps = Math.max(0, rx - prevRx);
        const downBps = Math.max(0, tx - prevTx);
        sessionUpBytes += upBps;
        sessionDownBytes += downBps;
        send("traffic", { upBps, downBps, totalUp: sessionUpBytes, totalDown: sessionDownBytes, connectedAt });
      }
      prevRx = rx;
      prevTx = tx;
    } catch { /* tun arayuzu henuz hazir olmayabilir */ }
  }, 1000);
}

function startTrafficMonitor(apiPort, apiSecret, proc, retry = 0) {
  const isInitial = retry === 0;
  if (trafficReq) {
    try { trafficReq.destroy(); } catch { /* yok */ }
    trafficReq = null;
  }
  if (trafficFallbackTimer) {
    clearInterval(trafficFallbackTimer);
    trafficFallbackTimer = null;
  }
  if (trafficRetryTimer) {
    clearTimeout(trafficRetryTimer);
    trafficRetryTimer = null;
  }
  if (isInitial) {
    connectedAt = Date.now();
    sessionUpBytes = 0;
    sessionDownBytes = 0;
  }
  if (!apiPort) {
    startLinuxTunTrafficFallback(proc);
    return;
  }
  let endRetries = 0;
  const connectStream = () => {
    if (child !== proc) return;
    const req = http.request({
      host: "127.0.0.1",
      port: apiPort,
      path: "/traffic",
      method: "GET",
      headers: apiSecret ? { Authorization: `Bearer ${apiSecret}` } : {},
    }, (res) => {
      if (res.statusCode !== 200) {
        res.resume();
        startLinuxTunTrafficFallback(proc);
        return;
      }
      let buf = "";
      res.setEncoding("utf8");
      res.on("data", (chunk) => {
        if (child !== proc) return;
        buf += chunk;
        let idx;
        while ((idx = buf.indexOf("\n")) >= 0) {
          const line = buf.slice(0, idx).trim();
          buf = buf.slice(idx + 1);
          if (!line) continue;
          try {
            const j = JSON.parse(line);
            const upBps = Math.max(0, Number(j.up) || 0);
            const downBps = Math.max(0, Number(j.down) || 0);
            sessionUpBytes += upBps;
            sessionDownBytes += downBps;
            send("traffic", { upBps, downBps, totalUp: sessionUpBytes, totalDown: sessionDownBytes, connectedAt });
          } catch { /* gecersiz satir */ }
        }
      });
      res.on("end", () => {
        if (child === proc && endRetries < 2) {
          endRetries += 1;
          trafficRetryTimer = setTimeout(() => {
            if (child === proc) connectStream();
          }, 1500);
        } else if (child === proc) {
          startLinuxTunTrafficFallback(proc);
        }
      });
    });
    req.on("error", () => {
      if (child !== proc) return;
      if (retry < 1) {
        trafficRetryTimer = setTimeout(() => {
          if (child === proc) startTrafficMonitor(apiPort, apiSecret, proc, retry + 1);
        }, 1200);
      } else {
        startLinuxTunTrafficFallback(proc);
      }
    });
    req.end();
    trafficReq = req;
  };
  connectStream();
}

function cancelAutoReconnect() {
  if (reconnectTimer) {
    clearTimeout(reconnectTimer);
    reconnectTimer = null;
  }
}

async function stopCore({ preserveKillSwitch = false } = {}) {
  if (stopPromise) return stopPromise;
  connectSeq += 1;
  if (!preserveKillSwitch) {
    cancelAutoReconnect();
    killSwitchActive = false;
  }
  stopTrafficMonitor();
  const proc = child;
  const pkexec = childViaPkexec;
  const xproc = xrayChild;
  child = null;
  childViaPkexec = false;
  xrayChild = null;
  activeId = null;
  lastExitIp = "";
  lastLatencyMs = 0;
  tunActive = false;

  stopPromise = (async () => {
    try {
      await Promise.all([terminateChild(proc, pkexec), terminateChild(xproc, false)]);
    } finally {
      try { fs.unlinkSync(pidPath()); } catch { /* yok */ }
      try { fs.unlinkSync(xrayPidPath()); } catch { /* yok */ }
      if (!preserveKillSwitch) {
        await clearSystemProxyAsync();
      } else {
        await applySystemProxyAsync();
      }
      stopPromise = null;
      send("status", statusPayload());
    }
  })();
  return stopPromise;
}

function stopCoreSync() {
  connectSeq += 1;
  cancelAutoReconnect();
  killSwitchActive = false;
  stopTrafficMonitor();
  const proc = child;
  const pkexec = childViaPkexec;
  const xproc = xrayChild;
  child = null;
  childViaPkexec = false;
  xrayChild = null;
  activeId = null;
  lastExitIp = "";
  lastLatencyMs = 0;
  tunActive = false;
  if (proc) {
    if (pkexec) {
      try { if (proc.stdin && !proc.stdin.destroyed) proc.stdin.end(); } catch { /* yok */ }
    } else if (proc.pid) {
      killPidForce(proc.pid);
    }
  }
  if (xproc && xproc.pid) killPidForce(xproc.pid);
  try { fs.unlinkSync(pidPath()); } catch { /* yok */ }
  try { fs.unlinkSync(xrayPidPath()); } catch { /* yok */ }
  clearSystemProxy();
}

// ---------------------------------------------------------------------------
// Sistem proxy'si (Windows WinINet + Linux GNOME / KDE / XFCE tespiti)
// ---------------------------------------------------------------------------

const WIN_INET_KEY = "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings";
const WIN_BYPASS = "<local>;localhost;127.*;10.*;172.16.*;192.168.*";

function winReg(args) {
  try {
    return execFileSync("reg", args, { windowsHide: true, timeout: 4000, stdio: ["ignore", "pipe", "pipe"] }).toString();
  } catch (e) {
    return String((e && (e.stdout || e.stderr)) || "");
  }
}

function winRegGet(name, key = WIN_INET_KEY) {
  const out = winReg(["query", key, "/v", name]);
  const m = out.match(new RegExp(`${name}\\s+(REG_\\w+)\\s+(.*)`, "i"));
  if (!m) return null;
  const value = m[2].trim();
  return m[1].toUpperCase() === "REG_DWORD" ? String(parseInt(value, 16)) : value;
}

function winRegSet(name, type, value) {
  if (value === null || value === undefined) {
    winReg(["delete", WIN_INET_KEY, "/v", name, "/f"]);
  } else {
    winReg(["add", WIN_INET_KEY, "/v", name, "/t", type, "/d", String(value), "/f"]);
  }
}

function winRegSetAsync(name, type, value) {
  const args = value === null || value === undefined
    ? ["delete", WIN_INET_KEY, "/v", name, "/f"]
    : ["add", WIN_INET_KEY, "/v", name, "/t", type, "/d", String(value), "/f"];
  return tryExecAsync("reg", args, 4000);
}

function checkWindowsProxyPolicy() {
  if (process.platform !== "win32") return "";
  const perUser = winRegGet("ProxySettingsPerUser", "HKLM\\SOFTWARE\\Policies\\Microsoft\\Windows\\CurrentVersion\\Internet Settings");
  if (perUser === "0") return "Okul/sistem Grup İlkesi (ProxySettingsPerUser=0) kullanıcı proxy ayarını kilitliyor; tüm tarayıcılar için TUN modunu kullanın.";
  for (const [label, key] of [
    ["Chrome", "HKLM\\SOFTWARE\\Policies\\Google\\Chrome"],
    ["Edge", "HKLM\\SOFTWARE\\Policies\\Microsoft\\Edge"],
  ]) {
    if (winRegGet("ProxyMode", key) || winRegGet("ProxySettings", key)) {
      return `${label} proxy ayarı sistem ilkesiyle kilitli; tüm tarayıcılar için TUN modunu veya İzole Tarayıcıyı kullanın.`;
    }
  }
  return "";
}

// Windows WinINet: DefaultConnectionSettings + AutoDetect(WPAD) + canli Chrome/Edge/Firefox yenileme.
// 64-bit guvenli IntPtr imzasiyla INTERNET_OPTION_PER_CONNECTION_OPTION(75) + SETTINGS_CHANGED(39) + REFRESH(37) cagirir.
function applyWinInetOptions({ enable, server, bypass, autoDetect, pacUrl }) {
  if (process.platform !== "win32") return true;
  const flags = (enable ? 0x03 : 0x01) | (autoDetect ? 0x08 : 0) | (pacUrl ? 0x04 : 0);
  const ps = `
$ErrorActionPreference = 'Stop'
$src = @'
using System;
using System.Runtime.InteropServices;
public static class AetherWinInet {
  [StructLayout(LayoutKind.Explicit)]
  public struct OptVal {
    [FieldOffset(0)] public int dwValue;
    [FieldOffset(0)] public IntPtr pszValue;
  }
  [StructLayout(LayoutKind.Sequential)]
  public struct Opt {
    public int dwOption;
    public OptVal Value;
  }
  [StructLayout(LayoutKind.Sequential)]
  public struct OptList {
    public int dwSize;
    public IntPtr pszConnection;
    public int dwOptionCount;
    public int dwOptionError;
    public IntPtr pOptions;
  }
  [DllImport("wininet.dll", SetLastError = true, CharSet = CharSet.Unicode)]
  public static extern bool InternetSetOptionW(IntPtr hInternet, int dwOption, IntPtr lpBuffer, int dwBufferLength);

  public static void Apply(int flags, string server, string bypass, string pacUrl) {
    int count = 4;
    int optSize = Marshal.SizeOf(typeof(Opt));
    IntPtr optsPtr = Marshal.AllocHGlobal(optSize * count);
    IntPtr pServer = Marshal.StringToHGlobalUni(server ?? "");
    IntPtr pBypass = Marshal.StringToHGlobalUni(bypass ?? "");
    IntPtr pPac = Marshal.StringToHGlobalUni(pacUrl ?? "");
    try {
      Opt[] opts = new Opt[4];
      opts[0].dwOption = 1; opts[0].Value.dwValue = flags;
      opts[1].dwOption = 2; opts[1].Value.pszValue = pServer;
      opts[2].dwOption = 3; opts[2].Value.pszValue = pBypass;
      opts[3].dwOption = 4; opts[3].Value.pszValue = pPac;
      for (int i = 0; i < count; i++) {
        Marshal.StructureToPtr(opts[i], IntPtr.Add(optsPtr, i * optSize), false);
      }
      OptList list = new OptList();
      list.dwSize = Marshal.SizeOf(typeof(OptList));
      list.pszConnection = IntPtr.Zero;
      list.dwOptionCount = count;
      list.dwOptionError = 0;
      list.pOptions = optsPtr;
      IntPtr listPtr = Marshal.AllocHGlobal(list.dwSize);
      try {
        Marshal.StructureToPtr(list, listPtr, false);
        InternetSetOptionW(IntPtr.Zero, 75, listPtr, list.dwSize);
      } finally {
        Marshal.FreeHGlobal(listPtr);
      }
      InternetSetOptionW(IntPtr.Zero, 95, IntPtr.Zero, 0);
      InternetSetOptionW(IntPtr.Zero, 39, IntPtr.Zero, 0);
      InternetSetOptionW(IntPtr.Zero, 37, IntPtr.Zero, 0);
    } finally {
      Marshal.FreeHGlobal(pServer);
      Marshal.FreeHGlobal(pBypass);
      Marshal.FreeHGlobal(pPac);
      Marshal.FreeHGlobal(optsPtr);
    }
  }
}
'@
Add-Type -TypeDefinition $src -Language CSharp
[AetherWinInet]::Apply(${flags}, [string]$env:AETHER_PS_SRV, [string]$env:AETHER_PS_BYP, [string]$env:AETHER_PS_PAC)
`;
  try {
    execFileSync("powershell.exe", ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", ps], {
      windowsHide: true,
      timeout: 15000,
      stdio: ["ignore", "pipe", "pipe"],
      env: { ...process.env, AETHER_PS_SRV: String(server || ""), AETHER_PS_BYP: String(bypass || ""), AETHER_PS_PAC: String(pacUrl || "") },
    });
    return true;
  } catch (e) {
    pushLog("proxy", `WinINet guncelleme uyarisi: ${stripAnsi(e.stderr || e.message).slice(0, 180)}`);
    return false;
  }
}

function applyWinInetOptionsAsync({ enable, server = "", bypass = "", autoDetect = false, pacUrl = "" }) {
  if (process.platform !== "win32") return Promise.resolve(true);
  const flags = 1 | (enable ? 2 : 0) | (pacUrl ? 4 : 0) | (autoDetect ? 8 : 0);
  const ps = `
$src = @'
using System;
using System.Runtime.InteropServices;
public static class AetherWinInet {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
  struct INTERNET_PER_CONNECTION_OPTION {
    public int dwOption;
    public IntPtr Value;
  }
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
  struct INTERNET_PER_CONNECTION_OPTION_LIST {
    public int dwSize;
    public IntPtr pszConnection;
    public int dwOptionCount;
    public int dwOptionError;
    public IntPtr pOptions;
  }
  [DllImport("wininet.dll", SetLastError = true, CharSet = CharSet.Unicode)]
  static extern bool InternetSetOptionW(IntPtr hInternet, int dwOption, IntPtr lpBuffer, int dwBufferLength);
  public static void Apply(int flags, string server, string bypass, string pacUrl) {
    IntPtr pServer = Marshal.StringToHGlobalUni(server ?? "");
    IntPtr pBypass = Marshal.StringToHGlobalUni(bypass ?? "");
    IntPtr pPac = Marshal.StringToHGlobalUni(pacUrl ?? "");
    int optSize = Marshal.SizeOf(typeof(INTERNET_PER_CONNECTION_OPTION));
    IntPtr optsPtr = Marshal.AllocHGlobal(optSize * 4);
    try {
      var o = new INTERNET_PER_CONNECTION_OPTION[] {
        new INTERNET_PER_CONNECTION_OPTION { dwOption = 1, Value = (IntPtr)flags },
        new INTERNET_PER_CONNECTION_OPTION { dwOption = 2, Value = pServer },
        new INTERNET_PER_CONNECTION_OPTION { dwOption = 3, Value = pBypass },
        new INTERNET_PER_CONNECTION_OPTION { dwOption = 4, Value = pPac }
      };
      for (int i = 0; i < 4; i++) Marshal.StructureToPtr(o[i], IntPtr.Add(optsPtr, i * optSize), false);
      var list = new INTERNET_PER_CONNECTION_OPTION_LIST {
        dwSize = Marshal.SizeOf(typeof(INTERNET_PER_CONNECTION_OPTION_LIST)),
        pszConnection = IntPtr.Zero, dwOptionCount = 4, dwOptionError = 0, pOptions = optsPtr
      };
      IntPtr listPtr = Marshal.AllocHGlobal(list.dwSize);
      try {
        Marshal.StructureToPtr(list, listPtr, false);
        InternetSetOptionW(IntPtr.Zero, 75, listPtr, list.dwSize);
      } finally { Marshal.FreeHGlobal(listPtr); }
      InternetSetOptionW(IntPtr.Zero, 95, IntPtr.Zero, 0);
      InternetSetOptionW(IntPtr.Zero, 39, IntPtr.Zero, 0);
      InternetSetOptionW(IntPtr.Zero, 37, IntPtr.Zero, 0);
    } finally {
      Marshal.FreeHGlobal(pServer); Marshal.FreeHGlobal(pBypass); Marshal.FreeHGlobal(pPac); Marshal.FreeHGlobal(optsPtr);
    }
  }
}
'@
Add-Type -TypeDefinition $src -Language CSharp
[AetherWinInet]::Apply(${flags}, [string]$env:AETHER_PS_SRV, [string]$env:AETHER_PS_BYP, [string]$env:AETHER_PS_PAC)
`;
  return new Promise((resolve) => {
    execFile(
      "powershell.exe",
      ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", ps],
      {
        windowsHide: true,
        timeout: 15000,
        env: { ...process.env, AETHER_PS_SRV: String(server || ""), AETHER_PS_BYP: String(bypass || ""), AETHER_PS_PAC: String(pacUrl || "") },
      },
      (err, _stdout, stderr) => {
        if (err) {
          pushLog("proxy", `WinINet guncelleme uyarisi: ${stripAnsi(stderr || err.message).slice(0, 180)}`);
          return resolve(false);
        }
        resolve(true);
      },
    );
  });
}

function readPrevProxy() {
  try {
    return JSON.parse(fs.readFileSync(proxyPrevPath(), "utf8"));
  } catch {
    return null;
  }
}

function snapshotSystemProxy() {
  if (readPrevProxy()) return;
  if (process.platform === "win32") {
    const prev = {
      platform: "win32",
      ProxyEnable: winRegGet("ProxyEnable"),
      ProxyServer: winRegGet("ProxyServer"),
      ProxyOverride: winRegGet("ProxyOverride"),
      AutoConfigURL: winRegGet("AutoConfigURL"),
      AutoDetect: winRegGet("AutoDetect"),
    };
    writeAtomic(proxyPrevPath(), JSON.stringify(prev));
    return;
  }
  if (process.platform !== "linux") return;
  const prev = { platform: "linux", gnome: null, kde5: null, kde6: null };
  const mode = tryExec("gsettings", ["get", "org.gnome.system.proxy", "mode"]);
  if (mode !== null) {
    prev.gnome = {
      mode,
      same: tryExec("gsettings", ["get", "org.gnome.system.proxy", "use-same-proxy"]),
      ignore: tryExec("gsettings", ["get", "org.gnome.system.proxy", "ignore-hosts"]),
    };
    for (const k of ["http", "https", "ftp", "socks"]) {
      prev.gnome[k] = {
        host: tryExec("gsettings", ["get", `org.gnome.system.proxy.${k}`, "host"]),
        port: tryExec("gsettings", ["get", `org.gnome.system.proxy.${k}`, "port"]),
      };
    }
  }
  for (const v of ["5", "6"]) {
    const type = tryExec(`kreadconfig${v}`, ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ProxyType"]);
    if (type !== null) {
      prev[`kde${v}`] = {
        ProxyType: type,
        httpProxy: tryExec(`kreadconfig${v}`, ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "httpProxy"]),
        httpsProxy: tryExec(`kreadconfig${v}`, ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "httpsProxy"]),
        ftpProxy: tryExec(`kreadconfig${v}`, ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ftpProxy"]),
        socksProxy: tryExec(`kreadconfig${v}`, ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "socksProxy"]),
        NoProxyFor: tryExec(`kreadconfig${v}`, ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "NoProxyFor"]),
        ReversedException: tryExec(`kreadconfig${v}`, ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ReversedException"]),
      };
    }
  }
  writeAtomic(proxyPrevPath(), JSON.stringify(prev));
}

const LINUX_NO_PROXY = "localhost,127.0.0.1,127.0.0.0/8,::1,10.0.0.0/8,172.16.0.0/12,192.168.0.0/16";
const LINUX_PROXY_VALUE_KEYS = ["http_proxy", "https_proxy", "all_proxy", "HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY"];
const LINUX_NO_PROXY_KEYS = ["no_proxy", "NO_PROXY"];

function isOurProxyStr(val) {
  const s = String(val || "").trim();
  if (!s) return false;
  const eff = effectiveLocalPort();
  for (const p of [LOCAL_PORT, eff]) {
    if (s.includes(`127.0.0.1:${p}`) || s.includes(`127.0.0.1 ${p}`)) return true;
  }
  return false;
}

function unquoteGsettings(v) {
  return String(v || "").trim().replace(/^['"]|['"]$/g, "");
}

function isOurGnomeHostPort(host, port) {
  const p = String(port || "").trim();
  return unquoteGsettings(host) === "127.0.0.1" && (p === String(LOCAL_PORT) || p === String(effectiveLocalPort()));
}

function findPoisonedSystemdKeys(envOutput) {
  const matched = [];
  let anyProxyMatched = false;
  const noProxyCandidates = [];
  for (const line of String(envOutput || "").split(/\r?\n/)) {
    const eq = line.indexOf("=");
    if (eq <= 0) continue;
    const k = line.slice(0, eq);
    const v = line.slice(eq + 1);
    if (LINUX_PROXY_VALUE_KEYS.includes(k)) {
      if (isOurProxyStr(v)) {
        matched.push(k);
        anyProxyMatched = true;
      }
    } else if (LINUX_NO_PROXY_KEYS.includes(k)) {
      if (isOurProxyStr(v)) matched.push(k);
      else noProxyCandidates.push(k);
    }
  }
  if (anyProxyMatched) {
    for (const nk of noProxyCandidates) {
      if (!matched.includes(nk)) matched.push(nk);
    }
  }
  return matched;
}

function cleanPoisonedSystemdEnvSync() {
  const envOut = tryExec("systemctl", ["--user", "show-environment"]);
  if (!envOut) return false;
  const keys = findPoisonedSystemdKeys(envOut);
  if (!keys.length) return false;
  tryExec("systemctl", ["--user", "unset-environment", ...keys]);
  return true;
}

async function cleanPoisonedSystemdEnvAsync() {
  const envOut = await tryExecAsync("systemctl", ["--user", "show-environment"]);
  if (!envOut) return false;
  const keys = findPoisonedSystemdKeys(envOut);
  if (!keys.length) return false;
  await tryExecAsync("systemctl", ["--user", "unset-environment", ...keys]);
  return true;
}

function cleanSelfGnomeProxySync(forceModeNone) {
  let touched = false;
  for (const k of ["http", "https", "ftp", "socks"]) {
    const host = tryExec("gsettings", ["get", `org.gnome.system.proxy.${k}`, "host"]);
    const port = tryExec("gsettings", ["get", `org.gnome.system.proxy.${k}`, "port"]);
    if (isOurGnomeHostPort(host, port)) {
      tryExec("gsettings", ["set", `org.gnome.system.proxy.${k}`, "host", ""]);
      tryExec("gsettings", ["set", `org.gnome.system.proxy.${k}`, "port", "0"]);
      touched = true;
    }
  }
  if (touched || forceModeNone) {
    tryExec("gsettings", ["set", "org.gnome.system.proxy", "mode", "none"]);
    touched = true;
  }
  return touched;
}

async function cleanSelfGnomeProxyAsync(forceModeNone) {
  let touched = false;
  const checks = await Promise.all(["http", "https", "ftp", "socks"].map(async (k) => {
    const [host, port] = await Promise.all([
      tryExecAsync("gsettings", ["get", `org.gnome.system.proxy.${k}`, "host"]),
      tryExecAsync("gsettings", ["get", `org.gnome.system.proxy.${k}`, "port"]),
    ]);
    return { k, host, port };
  }));
  const tasks = [];
  for (const { k, host, port } of checks) {
    if (isOurGnomeHostPort(host, port)) {
      tasks.push(tryExecAsync("gsettings", ["set", `org.gnome.system.proxy.${k}`, "host", ""]));
      tasks.push(tryExecAsync("gsettings", ["set", `org.gnome.system.proxy.${k}`, "port", "0"]));
      touched = true;
    }
  }
  if (tasks.length) await Promise.all(tasks);
  if (touched || forceModeNone) {
    await tryExecAsync("gsettings", ["set", "org.gnome.system.proxy", "mode", "none"]);
    touched = true;
  }
  return touched;
}

function cleanSelfKdeProxySync(ver, forceDisable) {
  let touched = false;
  const kr = (key) => tryExec(`kreadconfig${ver}`, ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", key]);
  const kw = (key, value) => tryExec(`kwriteconfig${ver}`, ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", key, value]);
  for (const key of ["httpProxy", "httpsProxy", "ftpProxy", "socksProxy"]) {
    const val = kr(key);
    if (isOurProxyStr(val)) {
      kw(key, "");
      touched = true;
    }
  }
  if (touched || forceDisable) {
    if (kw("ProxyType", "0") !== null) touched = true;
  }
  return touched;
}

async function cleanSelfKdeProxyAsync(ver, forceDisable) {
  let touched = false;
  const kr = (key) => tryExecAsync(`kreadconfig${ver}`, ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", key]);
  const kw = (key, value) => tryExecAsync(`kwriteconfig${ver}`, ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", key, value]);
  const keys = ["httpProxy", "httpsProxy", "ftpProxy", "socksProxy"];
  const vals = await Promise.all(keys.map((key) => kr(key)));
  const clearTasks = [];
  for (let i = 0; i < keys.length; i++) {
    if (isOurProxyStr(vals[i])) {
      clearTasks.push(kw(keys[i], ""));
      touched = true;
    }
  }
  if (clearTasks.length) await Promise.all(clearTasks);
  if (touched || forceDisable) {
    if ((await kw("ProxyType", "0")) !== null) touched = true;
  }
  return touched;
}

function kdeWriteOrder() {
  return process.env.KDE_SESSION_VERSION === "5" ? ["5", "6"] : ["6", "5"];
}

function reloadKdeProxy() {
  tryExec("dbus-send", ["--session", "--type=signal", "/KIO/Scheduler", "org.kde.KIO.Scheduler.reparseSlaveConfiguration", "string:"]);
  const kded = process.env.KDE_SESSION_VERSION === "5" ? "org.kde.kded5.reloadConfiguration" : "org.kde.kded6.reloadConfiguration";
  tryExec("dbus-send", ["--session", "--type=signal", "/kded", kded]);
}

function applySystemProxy() {
  if (proxyArmed) return;
  proxyNote = "";
  const local = `127.0.0.1:${LOCAL_PORT}`;
  if (process.platform === "win32") {
    snapshotSystemProxy();
    // Tekil host:port bicimi ("127.0.0.1:17890") WinINet, Chrome, Edge, Brave, Firefox ve Go/Electron
    // uygulamalarinda HTTP/HTTPS/SOCKS icin "http=...;https=..." biciminden daha evrensel calisir.
    const proxySpec = local;
    // Registry yedegi + WinINet PER_CONNECTION_OPTION (DefaultConnectionSettings + WPAD kapatma + canlı bildirim).
    winRegSet("ProxyEnable", "REG_DWORD", 1);
    winRegSet("AutoDetect", "REG_DWORD", 0);
    winRegSet("ProxyServer", "REG_SZ", proxySpec);
    winRegSet("ProxyOverride", "REG_SZ", WIN_BYPASS);
    winRegSet("AutoConfigURL", "REG_SZ", null);
    const ok = applyWinInetOptions({ enable: true, server: proxySpec, bypass: WIN_BYPASS, autoDetect: false, pacUrl: "" });
    if (!ok) proxyNote = "WinINet canlı bildirimi engellendi; açık tarayıcıyı yeniden başlatmanız veya TUN kullanmanız gerekebilir.";
    proxyArmed = true;
    pushLog("proxy", `Windows sistem proxy uygulandi (${proxySpec}, wininet=${ok})`);
    return;
  }
  if (process.platform !== "linux") {
    proxyArmed = true;
    return;
  }

  snapshotSystemProxy();
  const de = detectDesktopEnv();
  const gs = (schema, key, value) => tryExec("gsettings", ["set", schema, key, value]);
  // Once host/port/ignore-hosts yaz, en son mode='manual' tetikle (dinleyiciler eksik ayar okumasin).
  let gnomeSet = false;
  if (gs("org.gnome.system.proxy", "use-same-proxy", "true") !== null) {
    for (const k of ["http", "https", "ftp", "socks"]) {
      gs(`org.gnome.system.proxy.${k}`, "host", "127.0.0.1");
      gs(`org.gnome.system.proxy.${k}`, "port", String(LOCAL_PORT));
    }
    gs("org.gnome.system.proxy", "ignore-hosts", "['localhost', '127.0.0.0/8', '::1', '10.0.0.0/8', '172.16.0.0/12', '192.168.0.0/16']");
    gs("org.gnome.system.proxy", "mode", "manual");
    gnomeSet = true;
  }
  // KDE Plasma 6 KIO, libproxy (Firefox) ve Chromium standart URL bicimi (http://127.0.0.1:PORT) bekler.
  // Once adresleri yaz, en son ProxyType=1 yaz ki Chromium inotify tek seferde tam ayari okusun.
  let kdeVer = "";
  for (const v of kdeWriteOrder()) {
    const kw = (key, value) => tryExec(`kwriteconfig${v}`, ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", key, value]);
    if (kw("httpProxy", `http://127.0.0.1:${LOCAL_PORT}`) !== null) {
      kw("httpsProxy", `http://127.0.0.1:${LOCAL_PORT}`);
      kw("ftpProxy", `http://127.0.0.1:${LOCAL_PORT}`);
      kw("socksProxy", `socks://127.0.0.1:${LOCAL_PORT}`);
      kw("NoProxyFor", LINUX_NO_PROXY);
      kw("ReversedException", "false");
      kw("ProxyType", "1");
      kdeVer = v;
      break;
    }
  }
  if (kdeVer) reloadKdeProxy();
  proxyArmed = true;
  pushLog("proxy", `Linux sistem proxy uygulandi (de=${de}, gnome=${gnomeSet}, kde=${kdeVer || "false"})`);
}

// TUN modunda mevcut kurum/okul sistem proxy'si aciksa tarayicilar 10.x.x.x:8080'e gidip TUN'u atlar.
// detectUplink() okuduktan sonra gecici olarak kapatip baglanti kesilince geri yukleriz.
function disableSystemProxyForTun() {
  if (process.platform === "win32") {
    const enabled = winRegGet("ProxyEnable");
    const pac = winRegGet("AutoConfigURL");
    if (enabled !== "1" && !pac) return;
    snapshotSystemProxy();
    winRegSet("ProxyEnable", "REG_DWORD", 0);
    winRegSet("AutoDetect", "REG_DWORD", 0);
    winRegSet("AutoConfigURL", "REG_SZ", null);
    applyWinInetOptions({ enable: false, server: "", bypass: "", autoDetect: false, pacUrl: "" });
    proxyArmed = true;
    pushLog("proxy", "TUN modu icin mevcut Windows proxy gecici olarak kapatildi");
    return;
  }
  if (process.platform !== "linux") return;
  cleanPoisonedSystemdEnvSync();
  const mode = tryExec("gsettings", ["get", "org.gnome.system.proxy", "mode"]);
  const kde5 = tryExec("kreadconfig5", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ProxyType"]);
  const kde6 = tryExec("kreadconfig6", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ProxyType"]);
  if (!(mode && mode.includes("manual")) && kde5 !== "1" && kde6 !== "1") return;
  snapshotSystemProxy();
  if (mode && mode.includes("manual")) tryExec("gsettings", ["set", "org.gnome.system.proxy", "mode", "none"]);
  if (kde5 === "1") tryExec("kwriteconfig5", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ProxyType", "0"]);
  if (kde6 === "1") tryExec("kwriteconfig6", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ProxyType", "0"]);
  if (kde5 === "1" || kde6 === "1") reloadKdeProxy();
  proxyArmed = true;
  pushLog("proxy", "TUN modu icin mevcut Linux proxy gecici olarak kapatildi");
}

function clearSystemProxy() {
  const prev = readPrevProxy();
  const hadMarker = Boolean(prev) || proxyArmed;
  proxyNote = "";
  if (process.platform === "win32") {
    if (prev) {
      const isSelf = isOurProxyStr(prev.ProxyServer);
      if (!isSelf) {
        const wasEnabled = String(prev.ProxyEnable || "0") === "1";
        const wasAutoDetect = prev.AutoDetect !== null && prev.AutoDetect !== undefined ? String(prev.AutoDetect) === "1" : true;
        winRegSet("ProxyEnable", "REG_DWORD", wasEnabled ? 1 : 0);
        winRegSet("AutoDetect", "REG_DWORD", wasAutoDetect ? 1 : 0);
        winRegSet("ProxyServer", "REG_SZ", prev.ProxyServer || null);
        winRegSet("ProxyOverride", "REG_SZ", prev.ProxyOverride || null);
        winRegSet("AutoConfigURL", "REG_SZ", prev.AutoConfigURL || null);
        applyWinInetOptions({
          enable: wasEnabled,
          server: prev.ProxyServer || "",
          bypass: prev.ProxyOverride || "",
          autoDetect: wasAutoDetect,
          pacUrl: prev.AutoConfigURL || "",
        });
      } else {
        winRegSet("ProxyEnable", "REG_DWORD", 0);
        winRegSet("AutoDetect", "REG_DWORD", 1);
        winRegSet("ProxyServer", "REG_SZ", null);
        applyWinInetOptions({ enable: false, server: "", bypass: "", autoDetect: true, pacUrl: "" });
      }
    } else {
      const curSrv = winRegGet("ProxyServer");
      if (isOurProxyStr(curSrv) || proxyArmed) {
        winRegSet("ProxyEnable", "REG_DWORD", 0);
        winRegSet("AutoDetect", "REG_DWORD", 1);
        if (isOurProxyStr(curSrv)) winRegSet("ProxyServer", "REG_SZ", null);
        applyWinInetOptions({ enable: false, server: "", bypass: "", autoDetect: true, pacUrl: "" });
      }
    }
  } else if (process.platform === "linux") {
    const p = prev || {};
    if (p.gnome) {
      const isSelf = isOurGnomeHostPort(p.gnome.http && p.gnome.http.host, p.gnome.http && p.gnome.http.port)
        || isOurGnomeHostPort(p.gnome.https && p.gnome.https.host, p.gnome.https && p.gnome.https.port);
      if (!isSelf) {
        if (p.gnome.same) tryExec("gsettings", ["set", "org.gnome.system.proxy", "use-same-proxy", p.gnome.same]);
        for (const k of ["http", "https", "ftp", "socks"]) {
          const o = p.gnome[k] || {};
          if (o.host !== null && o.host !== undefined) tryExec("gsettings", ["set", `org.gnome.system.proxy.${k}`, "host", unquoteGsettings(o.host)]);
          if (o.port) tryExec("gsettings", ["set", `org.gnome.system.proxy.${k}`, "port", o.port]);
        }
        if (p.gnome.ignore) tryExec("gsettings", ["set", "org.gnome.system.proxy", "ignore-hosts", p.gnome.ignore]);
        tryExec("gsettings", ["set", "org.gnome.system.proxy", "mode", unquoteGsettings(p.gnome.mode) || "none"]);
      } else {
        cleanSelfGnomeProxySync(true);
      }
    } else {
      cleanSelfGnomeProxySync(hadMarker);
    }
    let kdeRestored = false;
    for (const v of kdeWriteOrder()) {
      const o = p[`kde${v}`];
      const kw = (key, value) => tryExec(`kwriteconfig${v}`, ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", key, value]);
      if (o) {
        const isSelf = isOurProxyStr(o.httpProxy) || isOurProxyStr(o.httpsProxy) || isOurProxyStr(o.socksProxy);
        if (!isSelf) {
          kw("httpProxy", o.httpProxy || "");
          kw("httpsProxy", o.httpsProxy || "");
          if (o.ftpProxy !== null && o.ftpProxy !== undefined) kw("ftpProxy", o.ftpProxy);
          if (o.socksProxy !== null && o.socksProxy !== undefined) kw("socksProxy", o.socksProxy);
          if (o.NoProxyFor !== null && o.NoProxyFor !== undefined) kw("NoProxyFor", o.NoProxyFor);
          if (o.ReversedException !== null && o.ReversedException !== undefined) kw("ReversedException", o.ReversedException);
          kw("ProxyType", o.ProxyType || "0");
          kdeRestored = true;
          break;
        } else if (cleanSelfKdeProxySync(v, true)) {
          kdeRestored = true;
        }
      } else if (cleanSelfKdeProxySync(v, hadMarker)) {
        kdeRestored = true;
      }
    }
    if (kdeRestored) reloadKdeProxy();
    cleanPoisonedSystemdEnvSync();
    delete process.env.http_proxy;
    delete process.env.https_proxy;
    delete process.env.all_proxy;
  }
  try { fs.unlinkSync(proxyPrevPath()); } catch { /* yok */ }
  proxyArmed = false;
}

async function reloadKdeProxyAsync() {
  await Promise.all([
    tryExecAsync("dbus-send", ["--session", "--type=signal", "/KIO/Scheduler", "org.kde.KIO.Scheduler.reparseSlaveConfiguration", "string:"]),
    tryExecAsync("dbus-send", ["--session", "--type=method_call", "--dest=org.kde.kded6", "/kded", "org.kde.kded6.reloadConfiguration"]),
    tryExecAsync("dbus-send", ["--session", "--type=method_call", "--dest=org.kde.kded5", "/kded", "org.kde.kded5.reloadConfiguration"]),
  ]);
}

async function applySystemProxyAsync() {
  if (proxyArmed) return;
  proxyNote = "";
  const port = effectiveLocalPort();
  const local = `127.0.0.1:${port}`;
  if (process.platform === "win32") {
    snapshotSystemProxy();
    const proxySpec = local;
    await Promise.all([
      winRegSetAsync("ProxyEnable", "REG_DWORD", 1),
      winRegSetAsync("AutoDetect", "REG_DWORD", 0),
      winRegSetAsync("ProxyServer", "REG_SZ", proxySpec),
      winRegSetAsync("ProxyOverride", "REG_SZ", WIN_BYPASS),
      winRegSetAsync("AutoConfigURL", "REG_SZ", null),
    ]);
    const ok = await applyWinInetOptionsAsync({ enable: true, server: proxySpec, bypass: WIN_BYPASS, autoDetect: false, pacUrl: "" });
    if (!ok) proxyNote = "WinINet canlı bildirimi engellendi; açık tarayıcıyı yeniden başlatmanız veya TUN kullanmanız gerekebilir.";
    proxyArmed = true;
    pushLog("proxy", `Windows sistem proxy uygulandi (${proxySpec}, wininet=${ok})`);
    return;
  }
  if (process.platform !== "linux") {
    proxyArmed = true;
    return;
  }
  snapshotSystemProxy();
  const de = detectDesktopEnv();
  const gs = (schema, key, value) => tryExecAsync("gsettings", ["set", schema, key, value]);
  let gnomeSet = false;
  if ((await gs("org.gnome.system.proxy", "use-same-proxy", "true")) !== null) {
    await Promise.all([
      ...["http", "https", "ftp", "socks"].flatMap((k) => [
        gs(`org.gnome.system.proxy.${k}`, "host", "127.0.0.1"),
        gs(`org.gnome.system.proxy.${k}`, "port", String(port)),
      ]),
      gs("org.gnome.system.proxy", "ignore-hosts", "['localhost', '127.0.0.0/8', '::1', '10.0.0.0/8', '172.16.0.0/12', '192.168.0.0/16']"),
    ]);
    await gs("org.gnome.system.proxy", "mode", "manual");
    gnomeSet = true;
  }
  let kdeVer = "";
  for (const v of kdeWriteOrder()) {
    const kw = (key, value) => tryExecAsync(`kwriteconfig${v}`, ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", key, value]);
    if ((await kw("httpProxy", `http://127.0.0.1:${port}`)) !== null) {
      await Promise.all([
        kw("httpsProxy", `http://127.0.0.1:${port}`),
        kw("ftpProxy", `http://127.0.0.1:${port}`),
        kw("socksProxy", `socks://127.0.0.1:${port}`),
        kw("NoProxyFor", LINUX_NO_PROXY),
        kw("ReversedException", "false"),
      ]);
      await kw("ProxyType", "1");
      kdeVer = v;
      break;
    }
  }
  if (kdeVer) {
    await reloadKdeProxyAsync();
  }
  proxyArmed = true;
  pushLog("proxy", `Linux sistem proxy uygulandi (de=${de}, gnome=${gnomeSet}, kde=${kdeVer || "false"}, port=${port})`);
}

async function disableSystemProxyForTunAsync() {
  if (process.platform === "win32") {
    const enabled = winRegGet("ProxyEnable");
    const pac = winRegGet("AutoConfigURL");
    if (enabled !== "1" && !pac) return;
    snapshotSystemProxy();
    await Promise.all([
      winRegSetAsync("ProxyEnable", "REG_DWORD", 0),
      winRegSetAsync("AutoDetect", "REG_DWORD", 0),
      winRegSetAsync("AutoConfigURL", "REG_SZ", null),
    ]);
    await applyWinInetOptionsAsync({ enable: false, server: "", bypass: "", autoDetect: false, pacUrl: "" });
    proxyArmed = true;
    pushLog("proxy", "TUN modu icin mevcut Windows proxy gecici olarak kapatildi");
    return;
  }
  if (process.platform !== "linux") return;
  await cleanPoisonedSystemdEnvAsync();
  const [mode, kde5, kde6] = await Promise.all([
    tryExecAsync("gsettings", ["get", "org.gnome.system.proxy", "mode"]),
    tryExecAsync("kreadconfig5", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ProxyType"]),
    tryExecAsync("kreadconfig6", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ProxyType"]),
  ]);
  if (!(mode && mode.includes("manual")) && kde5 !== "1" && kde6 !== "1") return;
  snapshotSystemProxy();
  const tasks = [];
  if (mode && mode.includes("manual")) tasks.push(tryExecAsync("gsettings", ["set", "org.gnome.system.proxy", "mode", "none"]));
  if (kde5 === "1") tasks.push(tryExecAsync("kwriteconfig5", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ProxyType", "0"]));
  if (kde6 === "1") tasks.push(tryExecAsync("kwriteconfig6", ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ProxyType", "0"]));
  await Promise.all(tasks);
  if (kde5 === "1" || kde6 === "1") {
    await reloadKdeProxyAsync();
  }
  proxyArmed = true;
  pushLog("proxy", "TUN modu icin mevcut Linux proxy gecici olarak kapatildi");
}

async function clearSystemProxyAsync() {
  const prev = readPrevProxy();
  const hadMarker = Boolean(prev) || proxyArmed;
  proxyNote = "";
  if (process.platform === "win32") {
    if (prev) {
      const isSelf = isOurProxyStr(prev.ProxyServer);
      if (!isSelf) {
        const wasEnabled = String(prev.ProxyEnable || "0") === "1";
        const wasAutoDetect = prev.AutoDetect !== null && prev.AutoDetect !== undefined ? String(prev.AutoDetect) === "1" : true;
        await Promise.all([
          winRegSetAsync("ProxyEnable", "REG_DWORD", wasEnabled ? 1 : 0),
          winRegSetAsync("AutoDetect", "REG_DWORD", wasAutoDetect ? 1 : 0),
          winRegSetAsync("ProxyServer", "REG_SZ", prev.ProxyServer || null),
          winRegSetAsync("ProxyOverride", "REG_SZ", prev.ProxyOverride || null),
          winRegSetAsync("AutoConfigURL", "REG_SZ", prev.AutoConfigURL || null),
        ]);
        await applyWinInetOptionsAsync({
          enable: wasEnabled,
          server: prev.ProxyServer || "",
          bypass: prev.ProxyOverride || "",
          autoDetect: wasAutoDetect,
          pacUrl: prev.AutoConfigURL || "",
        });
      } else {
        await Promise.all([
          winRegSetAsync("ProxyEnable", "REG_DWORD", 0),
          winRegSetAsync("AutoDetect", "REG_DWORD", 1),
          winRegSetAsync("ProxyServer", "REG_SZ", null),
        ]);
        await applyWinInetOptionsAsync({ enable: false, server: "", bypass: "", autoDetect: true, pacUrl: "" });
      }
    } else {
      const curSrv = winRegGet("ProxyServer");
      if (isOurProxyStr(curSrv) || proxyArmed) {
        await Promise.all([
          winRegSetAsync("ProxyEnable", "REG_DWORD", 0),
          winRegSetAsync("AutoDetect", "REG_DWORD", 1),
          ...(isOurProxyStr(curSrv) ? [winRegSetAsync("ProxyServer", "REG_SZ", null)] : []),
        ]);
        await applyWinInetOptionsAsync({ enable: false, server: "", bypass: "", autoDetect: true, pacUrl: "" });
      }
    }
  } else if (process.platform === "linux") {
    const p = prev || {};
    if (p.gnome) {
      const isSelf = isOurGnomeHostPort(p.gnome.http && p.gnome.http.host, p.gnome.http && p.gnome.http.port)
        || isOurGnomeHostPort(p.gnome.https && p.gnome.https.host, p.gnome.https && p.gnome.https.port);
      if (!isSelf) {
        const tasks = [];
        if (p.gnome.same) tasks.push(tryExecAsync("gsettings", ["set", "org.gnome.system.proxy", "use-same-proxy", p.gnome.same]));
        for (const k of ["http", "https", "ftp", "socks"]) {
          const o = p.gnome[k] || {};
          if (o.host !== null && o.host !== undefined) tasks.push(tryExecAsync("gsettings", ["set", `org.gnome.system.proxy.${k}`, "host", unquoteGsettings(o.host)]));
          if (o.port) tasks.push(tryExecAsync("gsettings", ["set", `org.gnome.system.proxy.${k}`, "port", o.port]));
        }
        if (p.gnome.ignore) tasks.push(tryExecAsync("gsettings", ["set", "org.gnome.system.proxy", "ignore-hosts", p.gnome.ignore]));
        await Promise.all(tasks);
        await tryExecAsync("gsettings", ["set", "org.gnome.system.proxy", "mode", unquoteGsettings(p.gnome.mode) || "none"]);
      } else {
        await cleanSelfGnomeProxyAsync(true);
      }
    } else {
      await cleanSelfGnomeProxyAsync(hadMarker);
    }
    let kdeRestored = false;
    for (const v of kdeWriteOrder()) {
      const o = p[`kde${v}`];
      const kw = (key, value) => tryExecAsync(`kwriteconfig${v}`, ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", key, value]);
      if (o) {
        const isSelf = isOurProxyStr(o.httpProxy) || isOurProxyStr(o.httpsProxy) || isOurProxyStr(o.socksProxy);
        if (!isSelf) {
          const kt = [kw("httpProxy", o.httpProxy || ""), kw("httpsProxy", o.httpsProxy || "")];
          if (o.ftpProxy !== null && o.ftpProxy !== undefined) kt.push(kw("ftpProxy", o.ftpProxy));
          if (o.socksProxy !== null && o.socksProxy !== undefined) kt.push(kw("socksProxy", o.socksProxy));
          if (o.NoProxyFor !== null && o.NoProxyFor !== undefined) kt.push(kw("NoProxyFor", o.NoProxyFor));
          if (o.ReversedException !== null && o.ReversedException !== undefined) kt.push(kw("ReversedException", o.ReversedException));
          await Promise.all(kt);
          await kw("ProxyType", o.ProxyType || "0");
          kdeRestored = true;
          break;
        } else if (await cleanSelfKdeProxyAsync(v, true)) {
          kdeRestored = true;
        }
      } else if (await cleanSelfKdeProxyAsync(v, hadMarker)) {
        kdeRestored = true;
      }
    }
    if (kdeRestored) {
      await tryExecAsync("dbus-send", ["--type=signal", "/KIO/Scheduler", "org.kde.KIO.Scheduler.reparseSlaveConfiguration", "string:"]);
    }
    await cleanPoisonedSystemdEnvAsync();
    delete process.env.http_proxy;
    delete process.env.https_proxy;
    delete process.env.all_proxy;
  }
  try { fs.unlinkSync(proxyPrevPath()); } catch { /* yok */ }
  proxyArmed = false;
}

// ---------------------------------------------------------------------------
// Okul / kurum proxy'si (uplink) tespiti
// ---------------------------------------------------------------------------

function parseProxyHostPort(raw) {
  if (!raw) return null;
  let s = String(raw).trim().replace(/^["']|["']$/g, "");
  if (!s) return null;
  // KDE kioslaverc bosluklu bicim: "http://10.0.0.1 8080" -> "http://10.0.0.1:8080"
  s = s.replace(/^(https?:\/\/[^\s:]+)\s+(\d+)$/i, "$1:$2");
  try {
    if (!s.includes("://")) s = `http://${s}`;
    const u = new URL(s);
    if (!u.hostname || u.hostname === "127.0.0.1" || u.hostname === "localhost") return null;
    return { server: u.hostname, server_port: Number(u.port || 8080) };
  } catch {
    return null;
  }
}

function detectUplink() {
  const env = process.env.HTTPS_PROXY || process.env.https_proxy
    || process.env.HTTP_PROXY || process.env.http_proxy
    || process.env.ALL_PROXY || process.env.all_proxy;
  const fromEnv = parseProxyHostPort(env);
  if (fromEnv) return fromEnv;

  const prev = readPrevProxy();
  if (process.platform === "win32") {
    const enabled = prev ? prev.ProxyEnable : winRegGet("ProxyEnable");
    const raw = prev ? prev.ProxyServer : winRegGet("ProxyServer");
    if (enabled !== "1" || !raw) return null;
    const httpsP = raw.match(/https=([^;]+)/i);
    const httpP = raw.match(/http=([^;]+)/i);
    return parseProxyHostPort((httpsP && httpsP[1]) || (httpP && httpP[1]) || raw);
  }
  if (process.platform !== "linux") return null;
  const g = prev && prev.gnome;
  const mode = g ? g.mode : tryExec("gsettings", ["get", "org.gnome.system.proxy", "mode"]);
  if (mode && mode.includes("manual")) {
    const host = (g ? g.https.host : tryExec("gsettings", ["get", "org.gnome.system.proxy.https", "host"])) || "";
    const port = (g ? g.https.port : tryExec("gsettings", ["get", "org.gnome.system.proxy.https", "port"])) || "";
    const parsed = parseProxyHostPort(`${host.replace(/['"\s]/g, "")}:${port.replace(/[^0-9]/g, "") || "8080"}`);
    if (parsed) return parsed;
  }
  for (const v of ["6", "5"]) {
    const ko = prev && prev[`kde${v}`];
    const type = ko ? ko.ProxyType : tryExec(`kreadconfig${v}`, ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ProxyType"]);
    if (type === "1") {
      const raw = (ko ? (ko.httpsProxy || ko.httpProxy) : (
        tryExec(`kreadconfig${v}`, ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "httpsProxy"])
        || tryExec(`kreadconfig${v}`, ["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "httpProxy"])
      ));
      const parsed = parseProxyHostPort(raw);
      if (parsed) return parsed;
    }
  }
  return null;
}

// ---------------------------------------------------------------------------
// TLS: ag SSL denetimi (MITM) tespiti
// ---------------------------------------------------------------------------

function openTls(host, port, uplink, cb, servername, { verifyTls = false } = {}) {
  const done = (rawSocket) => {
    const opts = {
      host,
      port,
      servername: servername || host,
      rejectUnauthorized: Boolean(verifyTls),
      ALPNProtocols: ["http/1.1"],
    };
    if (rawSocket) opts.socket = rawSocket;
    cb(null, tls.connect(opts));
  };
  if (!uplink) return done(null);
  const req = http.request({
    host: uplink.server, port: uplink.server_port, method: "CONNECT", path: `${host}:${port}`,
    headers: { Host: `${host}:${port}` }, timeout: 8000,
  });
  req.on("connect", (res, socket) => {
    if (res.statusCode !== 200) {
      socket.destroy();
      return cb(new Error(`kurum proxy'si reddetti (HTTP ${res.statusCode})`));
    }
    done(socket);
  });
  req.on("timeout", () => req.destroy(new Error("kurum proxy'si zaman asimi")));
  req.on("error", (e) => cb(e));
  req.end();
}

function chainInfo(socket) {
  const pins = [];
  let leaf = "";
  let issuer = "";
  const seen = new Set();
  let cert = socket.getPeerCertificate(true);
  let depth = 0;
  while (cert && cert.raw && !seen.has(cert.fingerprint256)) {
    seen.add(cert.fingerprint256);
    const hash = crypto.createHash("sha256").update(cert.raw).digest("hex");
    if (depth === 0) {
      leaf = hash;
      issuer = (cert.issuer && (cert.issuer.CN || cert.issuer.O)) || "";
    } else {
      if (depth === 1) issuer = (cert.subject && (cert.subject.CN || cert.subject.O)) || issuer;
      pins.push(hash);
    }
    cert = cert.issuerCertificate;
    depth += 1;
  }
  return { pins, leaf, issuer };
}

function recordNetwork(host, socket) {
  // TUN aktifken gelen sertifika tunelin icinden gecer; gercek yerel ag durumunu bozmamak icin kaydetme.
  if (tunActive) return loadStore().network || null;
  const info = chainInfo(socket);
  const network = {
    host,
    mitm: !socket.authorized,
    error: socket.authorized ? "" : String(socket.authorizationError || ""),
    issuer: info.issuer,
    pins: socket.authorized ? [] : info.pins,
    leaf: socket.authorized ? "" : info.leaf,
    checkedAt: new Date().toISOString(),
  };
  const store = loadStore();
  store.network = network;
  saveStore(store);
  return network;
}

function probeNetwork(host, servername, port = 443, seq = null) {
  const key = `${servername || host}:${port}`;
  const cached = netProbeCache.get(key);
  if (cached && Date.now() - cached.at < 30000) {
    return Promise.resolve(cached.value);
  }
  return new Promise((resolve) => {
    openTls(host, port, detectUplink(), (err, socket) => {
      if (err) return resolve(null);
      const timer = setTimeout(() => { socket.destroy(); resolve(null); }, 6000);
      socket.on("secureConnect", () => {
        clearTimeout(timer);
        if (seq !== null && seq !== connectSeq) {
          socket.destroy();
          return resolve(null);
        }
        const n = recordNetwork(servername || host, socket);
        netProbeCache.set(key, { at: Date.now(), value: n });
        socket.end();
        resolve(n);
      });
      socket.on("error", () => { clearTimeout(timer); resolve(null); });
    }, servername, { verifyTls: false });
  });
}

function shortDeviceName() {
  const osLabel = process.platform === "win32" ? "Windows" : (process.platform === "darwin" ? "macOS" : "Linux");
  let host = "";
  try { host = String(os.hostname() || "").trim().slice(0, 32); } catch { host = ""; }
  return host ? `${osLabel} · ${host}` : osLabel;
}

function deviceHeaders(store) {
  const s = store || loadStore();
  return {
    "X-Aether-Device-Id": s.deviceId || "",
    "X-Aether-Device-Name": shortDeviceName(),
    "X-Aether-Client": `AetherElectron/${app.getVersion()}`,
  };
}

function fetchText(
  url,
  timeoutMs = 12000,
  hops = 0,
  { withMeta = false, method = "GET", bodyPayload = null, extraHeaders = null, allowStatus = false } = {},
) {
  return new Promise((resolve, reject) => {
    if (hops > 5) return reject(new Error("cok fazla yonlendirme"));
    let u;
    try {
      u = new URL(url);
    } catch (e) {
      return reject(e);
    }
    if (u.protocol !== "https:") return reject(new Error("abonelik linki https:// olmali"));
    const port = Number(u.port) || 443;
    const viaLocalProxy = Boolean(child && !tunActive);
    const viaTunnel = Boolean(child);
    // TUN aktifken kurum proxy'sine degil dogrudan TUN uzerinden git;
    // Proxy VPN aktifken yerel proxy uzerinden git; her iki VPN modunda tam TLS dogrulamasi zorunlu!
    const uplink = viaLocalProxy
      ? { server: "127.0.0.1", server_port: effectiveLocalPort() }
      : (tunActive ? null : detectUplink());
    openTls(u.hostname, port, uplink, (err, socket) => {
      if (err) return reject(err);
      let aborted = false;
      const bodyStr = bodyPayload !== null && bodyPayload !== undefined
        ? (typeof bodyPayload === "string" ? bodyPayload : JSON.stringify(bodyPayload))
        : "";
      const reqHeaders = {
        Host: u.host,
        "User-Agent": `AetherClient/${app.getVersion()}`,
        Accept: "application/json, text/plain, */*",
        Connection: "close",
        ...(extraHeaders || {}),
      };
      if (bodyStr) {
        reqHeaders["Content-Type"] = "application/json; charset=utf-8";
        reqHeaders["Content-Length"] = String(Buffer.byteLength(bodyStr, "utf8"));
      }
      const req = http.request({
        host: u.hostname, port, path: `${u.pathname}${u.search}`, method,
        createConnection: () => socket,
        headers: reqHeaders,
        timeout: timeoutMs,
      }, (res) => {
        if (!viaTunnel && hops === 0) recordNetwork(u.hostname, socket);
        const loc = res.headers.location;
        if (res.statusCode >= 300 && res.statusCode < 400 && loc && (method === "GET" || method === "HEAD")) {
          res.resume();
          return fetchText(
            new URL(loc, url).href,
            timeoutMs,
            hops + 1,
            { withMeta, method, bodyPayload, extraHeaders, allowStatus },
          ).then(resolve, reject);
        }
        let body = "";
        let totalBytes = 0;
        res.setEncoding("utf8");
        res.on("data", (c) => {
          totalBytes += Buffer.byteLength(c, "utf8");
          if (totalBytes > 2000000) {
            aborted = true;
            req.destroy(new Error("yanit cok buyuk"));
            return;
          }
          body += c;
        });
        res.on("end", () => {
          if (aborted) return;
          if (allowStatus) {
            return resolve({ statusCode: res.statusCode || 0, body, headers: res.headers || {} });
          }
          if (res.statusCode !== 200) return reject(new Error(body.trim().slice(0, 120) || `HTTP ${res.statusCode}`));
          resolve(withMeta ? { body, headers: res.headers || {} } : body);
        });
      });
      req.on("error", reject);
      req.on("timeout", () => {
        aborted = true;
        req.destroy(new Error("zaman asimi"));
      });
      if (bodyStr) req.write(bodyStr);
      req.end();
    }, u.hostname, { verifyTls: viaTunnel });
  });
}

// ---------------------------------------------------------------------------
// Abonelik
// ---------------------------------------------------------------------------

function subscriptionCandidates(url, extraMirrors = [], { includeFormatJson = true } = {}) {
  const u = new URL(url);
  const primary = new URL(u.href);
  if (includeFormatJson) primary.searchParams.set("format", "json");
  const list = [primary.href];
  const seenHosts = new Set([u.hostname.toLowerCase()]);
  const ownHosts = [DEFAULT_SERVER, ...LEGACY_SERVERS].map((h) => h.toLowerCase());
  const mirrorsToTry = [];
  if (ownHosts.includes(u.hostname.toLowerCase())) {
    mirrorsToTry.push(...SUB_MIRRORS);
  }
  for (const m of parseMirrorsHeader(extraMirrors)) {
    mirrorsToTry.push(m);
  }
  for (const mirror of mirrorsToTry) {
    const low = mirror.toLowerCase();
    if (seenHosts.has(low)) continue;
    seenHosts.add(low);
    const m = new URL(primary.href);
    m.hostname = mirror;
    list.push(m.href);
  }
  return list;
}

function decodeHeaderB64(val) {
  const s = String(val || "").trim();
  if (!s) return "";
  try {
    return Buffer.from(s, "base64").toString("utf8").trim();
  } catch {
    return "";
  }
}

function getHeaderCI(headers, name) {
  if (!headers || typeof headers !== "object") return "";
  const want = name.toLowerCase();
  if (headers[want] !== undefined) return String(headers[want] || "");
  for (const [k, v] of Object.entries(headers)) {
    if (k.toLowerCase() === want) return String(v || "");
  }
  return "";
}

function extractSubInfo(headers, body) {
  const base = parseSubUserinfo(getHeaderCI(headers, "subscription-userinfo"));
  let info = base ? { ...base } : null;

  const ensure = () => {
    if (!info) info = { upload: 0, download: 0, total: 0, expire: 0 };
    return info;
  };

  const spdHdr = Number(getHeaderCI(headers, "x-aether-speedlimit"));
  if (Number.isFinite(spdHdr) && spdHdr > 0) ensure().speedLimitMbps = Math.round(spdHdr);
  const warpHdr = getHeaderCI(headers, "x-aether-warp").trim().toLowerCase();
  if (warpHdr === "off" || warpHdr === "domains" || warpHdr === "all" || warpHdr === "cloudflare") ensure().warpMode = warpHdr;
  const warpSrvHdr = getHeaderCI(headers, "x-aether-warp-server").trim().toLowerCase();
  if (warpSrvHdr === "off" || warpSrvHdr === "domains" || warpSrvHdr === "all" || warpSrvHdr === "cloudflare") ensure().serverWarpMode = warpSrvHdr;
  const warpUsrHdr = getHeaderCI(headers, "x-aether-warp-user").trim().toLowerCase();
  if (warpUsrHdr === "off" || warpUsrHdr === "false" || warpUsrHdr === "0") ensure().warpEnabled = false;
  else if (warpUsrHdr === "on" || warpUsrHdr === "true" || warpUsrHdr === "1") ensure().warpEnabled = true;
  const userHdr = decodeHeaderB64(getHeaderCI(headers, "x-aether-user"));
  if (userHdr) ensure().userName = userHdr;
  const noticeHdr = decodeHeaderB64(getHeaderCI(headers, "x-aether-notice"));
  if (noticeHdr) ensure().notice = noticeHdr;
  const statusHdr = getHeaderCI(headers, "x-aether-status").trim().toLowerCase();
  if (statusHdr) ensure().status = statusHdr;
  const resetHdr = (getHeaderCI(headers, "x-aether-quota-reset") || getHeaderCI(headers, "x-aether-quotareset")).trim().toLowerCase();
  if (resetHdr && resetHdr !== "none") ensure().quotaReset = resetHdr;
  const planHdr = decodeHeaderB64(getHeaderCI(headers, "x-aether-plan"));
  if (planHdr) ensure().plan = planHdr;
  const devHdr = parseDevicesHeader(getHeaderCI(headers, "x-aether-devices"));
  if (devHdr) {
    ensure().devicesUsed = devHdr.devicesUsed;
    ensure().maxDevices = devHdr.maxDevices;
  }
  const mirrorsHdr = parseMirrorsHeader(getHeaderCI(headers, "x-aether-mirrors"));
  if (mirrorsHdr.length) ensure().mirrors = mirrorsHdr;

  try {
    const j = JSON.parse(String(body || ""));
    if (j && typeof j === "object") {
      const hasQuota = j.quotaGb !== undefined || j.usedBytes !== undefined || j.expiry !== undefined;
      if (hasQuota) {
        const dst = ensure();
        if (!base) {
          const expire = j.expiry ? Math.floor(Date.parse(`${j.expiry}T23:59:59+03:00`) / 1000) : 0;
          dst.upload = 0;
          dst.download = Math.max(0, Number(j.usedBytes) || 0);
          dst.total = Math.max(0, (Number(j.quotaGb) || 0) * 1024 * 1024 * 1024);
          dst.expire = Number.isFinite(expire) && expire > 0 ? expire : 0;
        }
      }
      const spdJ = Number(j.speedLimitMbps);
      if (Number.isFinite(spdJ) && spdJ > 0 && !ensure().speedLimitMbps) ensure().speedLimitMbps = Math.round(spdJ);
      if (typeof j.warpMode === "string") {
        const w = j.warpMode.trim().toLowerCase();
        if ((w === "domains" || w === "all" || w === "cloudflare") && !(info && info.warpMode)) ensure().warpMode = w;
      }
      const userJ = typeof j.user === "string" ? j.user.trim() : (typeof j.userName === "string" ? j.userName.trim() : "");
      if (userJ && !(info && info.userName)) ensure().userName = userJ;
      if (typeof j.notice === "string" && j.notice.trim() && !(info && info.notice)) ensure().notice = j.notice.trim();
      if (typeof j.status === "string" && j.status.trim() && !(info && info.status)) ensure().status = j.status.trim().toLowerCase();
      if (typeof j.quotaReset === "string") {
        const qr = j.quotaReset.trim().toLowerCase();
        if (qr && qr !== "none" && !(info && info.quotaReset)) ensure().quotaReset = qr;
      }
      if (typeof j.plan === "string" && j.plan.trim() && !(info && info.plan)) ensure().plan = j.plan.trim();
      if (j.devicesUsed !== undefined && !(info && info.devicesUsed !== undefined)) {
        ensure().devicesUsed = Math.max(0, Number(j.devicesUsed) || 0);
      }
      if (j.maxDevices !== undefined && !(info && info.maxDevices !== undefined)) {
        ensure().maxDevices = Math.max(0, Number(j.maxDevices) || 0);
      }
      if (Array.isArray(j.mirrors) && !(info && info.mirrors && info.mirrors.length)) {
        const mj = parseMirrorsHeader(j.mirrors);
        if (mj.length) ensure().mirrors = mj;
      }
    }
  } catch { /* json degil */ }

  if (!info) return null;
  return {
    upload: Math.max(0, Number(info.upload) || 0),
    download: Math.max(0, Number(info.download) || 0),
    total: Math.max(0, Number(info.total) || 0),
    expire: Math.max(0, Number(info.expire) || 0),
    speedLimitMbps: Math.max(0, Number(info.speedLimitMbps) || 0),
    warpMode: info.warpMode || "",
    warpEnabled: info.warpEnabled !== false,
    serverWarpMode: info.serverWarpMode || "",
    userName: info.userName || "",
    notice: info.notice || "",
    status: info.status || "",
    quotaReset: info.quotaReset || "",
    plan: info.plan || "",
    devicesUsed: Math.max(0, Number(info.devicesUsed) || 0),
    maxDevices: Math.max(0, Number(info.maxDevices) || 0),
    mirrors: Array.isArray(info.mirrors) ? info.mirrors : [],
  };
}

function accountJsonToSubInfo(a) {
  if (!a || typeof a !== "object") return null;
  const rawExpire = a.expiry ? Math.floor(Date.parse(`${a.expiry}T23:59:59+03:00`) / 1000) : 0;
  const expire = Number.isFinite(rawExpire) && rawExpire > 0 ? rawExpire : 0;
  const up = Math.max(0, Number(a.upBytes) || 0);
  const used = Math.max(0, Number(a.usedBytes) || 0);
  const down = a.downBytes !== undefined ? Math.max(0, Number(a.downBytes) || 0) : Math.max(0, used - up);
  return {
    upload: up,
    download: down,
    total: Math.max(0, Math.round((Number(a.quotaGb) || 0) * 1024 * 1024 * 1024)),
    expire,
    speedLimitMbps: Math.max(0, Math.round(Number(a.speedLimitMbps) || 0)),
    warpMode: String(a.warpMode || "").trim().toLowerCase(),
    warpEnabled: a.warpEnabled !== false,
    serverWarpMode: String(a.serverWarpMode || "").trim().toLowerCase(),
    userName: String(a.name || a.username || "").trim(),
    notice: String(a.notice || "").trim(),
    status: String(a.status || "active").trim().toLowerCase(),
    quotaReset: String(a.quotaReset || "none").trim().toLowerCase(),
    plan: String(a.plan || "").trim(),
    devicesUsed: Math.max(0, Number(a.devicesUsed) || 0),
    maxDevices: Math.max(0, Number(a.maxDevices) || 0),
    mirrors: parseMirrorsHeader(a.mirrors),
  };
}

function clearExpiredAuth() {
  const fresh = loadStore();
  if (fresh.auth) {
    fresh.auth = null;
    saveStore(fresh);
    send("account-expired", {});
    send("status", statusPayload());
  }
}

async function fetchAuthConfig(server) {
  const store = loadStore();
  const host = normalizeServerHost(server);
  const cands = subscriptionCandidates(`https://${host}/api/auth/config`, store.mirrors || [], { includeFormatJson: false });
  let lastErr = null;
  for (const url of cands) {
    try {
      const res = await fetchText(url, 8000, 0, { allowStatus: true });
      if (res.statusCode === 200) {
        return JSON.parse(res.body || "{}");
      }
      lastErr = new Error(`HTTP ${res.statusCode}`);
    } catch (e) {
      lastErr = e;
    }
  }
  throw lastErr || new Error("Sunucu yapılandırması alınamadı");
}

async function postAuthEndpoint(server, route, bodyPayload) {
  const store = loadStore();
  const host = normalizeServerHost(server);
  const extraHeaders = deviceHeaders(store);
  const payload = Object.assign({
    deviceId: store.deviceId,
    deviceName: shortDeviceName(),
    client: `AetherElectron/${app.getVersion()}`,
  }, bodyPayload || {});
  const cands = subscriptionCandidates(`https://${host}${route}`, store.mirrors || [], { includeFormatJson: false });
  let lastErr = null;
  for (const url of cands) {
    try {
      const res = await fetchText(url, 12000, 0, {
        method: "POST",
        bodyPayload: payload,
        extraHeaders,
        allowStatus: true,
      });
      let data = null;
      try { data = JSON.parse(res.body || "{}"); } catch { data = null; }
      if (res.statusCode >= 200 && res.statusCode < 300 && data) return data;
      const msg = (data && data.error) || res.body.trim().slice(0, 160) || `HTTP ${res.statusCode}`;
      lastErr = new Error(msg);
      if (res.statusCode >= 400 && res.statusCode < 500) break;
    } catch (e) {
      lastErr = e;
    }
  }
  throw lastErr || new Error("Sunucuya bağlanılamadı");
}

async function accountApiCall(method, route, bodyPayload = null, { ignorePassword401 = false } = {}) {
  const store = loadStore();
  if (!store.auth || !store.auth.accessToken) throw new Error("Aktif hesap oturumu yok.");
  const host = normalizeServerHost(store.auth.server);
  const extraHeaders = Object.assign({}, deviceHeaders(store), {
    Authorization: `Bearer ${store.auth.accessToken}`,
  });
  const cands = subscriptionCandidates(`https://${host}${route}`, store.mirrors || [], { includeFormatJson: false });
  let lastErr = null;
  for (const url of cands) {
    try {
      const res = await fetchText(url, 12000, 0, {
        method,
        bodyPayload,
        extraHeaders,
        allowStatus: true,
      });
      let data = null;
      try { data = JSON.parse(res.body || "{}"); } catch { data = null; }
      if (res.statusCode >= 200 && res.statusCode < 300) return data || { success: true };
      const msg = (data && data.error) || res.body.trim().slice(0, 160) || `HTTP ${res.statusCode}`;
      if (res.statusCode === 401 && !(ignorePassword401 && msg.includes("Mevcut şifreniz"))) {
        clearExpiredAuth();
      }
      lastErr = new Error(msg);
      if (res.statusCode >= 400 && res.statusCode < 500) break;
    } catch (e) {
      lastErr = e;
    }
  }
  throw lastErr || new Error("Hesap sunucusuna erişilemedi");
}

async function completeAuthSession(server, data) {
  if (!data || !data.accessToken || !data.account) {
    throw new Error("Sunucudan geçerli oturum alınamadı.");
  }
  const a = data.account;
  const subInfo = accountJsonToSubInfo(a);
  const store = loadStore();
  store.auth = {
    server: normalizeServerHost(server),
    username: String(a.username || "").trim(),
    name: String(a.name || "").trim(),
    email: String(a.email || "").trim(),
    accessToken: String(data.accessToken).trim(),
    sessionId: String(data.sessionId || "").trim(),
    mobileSubUrl: String(data.subUrl || "").trim(),
  };
  if (subInfo) {
    store.subInfo = subInfo;
    if (subInfo.mirrors && subInfo.mirrors.length) store.mirrors = subInfo.mirrors;
  }
  saveStore(store);
  let pulled = null;
  try {
    pulled = await pullSubscription();
  } catch { /* 403 vb. durumda hesap yine de bagli kalir */ }
  scheduleSubRefresh();
  scheduleMetaRefresh();
  const latest = loadStore();
  send("status", statusPayload());
  return {
    auth: publicAuth(latest.auth),
    subInfo: (pulled && pulled.subInfo) || latest.subInfo,
    profiles: (pulled && pulled.profiles) || latest.profiles,
    sessions: Array.isArray(data.sessions) ? data.sessions : [],
    recoveryCode: data.recoveryCode || null,
  };
}

async function pullSubscription() {
  const store = loadStore();
  if (!store.auth && !store.subscription) throw new Error("Hesap girişi veya abonelik kodu gerekli");
  const isAccount = Boolean(store.auth && store.auth.accessToken);
  const extraHeaders = deviceHeaders(store);
  if (isAccount) {
    extraHeaders.Authorization = `Bearer ${store.auth.accessToken}`;
  }
  const baseUrl = isAccount
    ? `https://${normalizeServerHost(store.auth.server)}/api/account/nodes`
    : store.subscription.url;
  let lastErr = null;
  for (const url of subscriptionCandidates(baseUrl, store.mirrors || [])) {
    try {
      const res = await fetchText(url, 12000, 0, { withMeta: true, extraHeaders, allowStatus: true });
      if (isAccount && res.statusCode === 401) {
        clearExpiredAuth();
        throw new Error("Oturumunuz sonlandırıldı veya süresi doldu. Lütfen tekrar giriş yapın.");
      }
      if (res.statusCode === 403) {
        const subInfo = extractSubInfo(res.headers, res.body);
        if (subInfo) {
          const fresh = loadStore();
          if (fresh.auth || fresh.subscription) {
            fresh.subInfo = subInfo;
            if (subInfo.mirrors && subInfo.mirrors.length) fresh.mirrors = subInfo.mirrors;
            saveStore(fresh);
            send("vlist", { profiles: fresh.profiles, remoteAt: fresh.remoteAt, network: fresh.network, subInfo: fresh.subInfo });
          }
        }
        throw new Error(res.body.trim().slice(0, 160) || "Hesap aktif değil (HTTP 403)");
      }
      if (res.statusCode !== 200) {
        throw new Error(res.body.trim().slice(0, 120) || `HTTP ${res.statusCode}`);
      }
      const remote = parseSubscription(res.body);
      const subInfo = extractSubInfo(res.headers, res.body);
      const fresh = loadStore();
      if (!fresh.auth && !fresh.subscription) {
        return { profiles: fresh.profiles, remoteAt: fresh.remoteAt, network: fresh.network, subInfo: fresh.subInfo };
      }
      fresh.profiles = remote.concat(fresh.profiles.filter((p) => p.source === "local"));
      const validIds = new Set(fresh.profiles.map((p) => p.id));
      fresh.favorites = (fresh.favorites || []).filter((id) => validIds.has(id));
      if (fresh.selectedId && !validIds.has(fresh.selectedId)) {
        fresh.selectedId = fresh.profiles[0] ? fresh.profiles[0].id : null;
      }
      fresh.remoteAt = new Date().toISOString();
      fresh.subInfo = subInfo;
      if (subInfo && subInfo.mirrors && subInfo.mirrors.length) {
        fresh.mirrors = subInfo.mirrors;
      }
      saveStore(fresh);
      updateTrayMenu();
      return { profiles: fresh.profiles, remoteAt: fresh.remoteAt, network: fresh.network, subInfo: fresh.subInfo };
    } catch (e) {
      lastErr = e;
      if (e && /401|403|oturum|limiti|kotası|süresi|askıya/i.test(String(e.message || ""))) break;
    }
  }
  throw lastErr || new Error("abonelik alinamadi");
}

async function refreshSubMetadata() {
  const store = loadStore();
  const isAccount = Boolean(store.auth && store.auth.accessToken);
  if (!isAccount && (!store.subscription || !store.subscription.url)) return null;
  const extraHeaders = deviceHeaders(store);
  if (isAccount) extraHeaders.Authorization = `Bearer ${store.auth.accessToken}`;
  const baseUrl = isAccount
    ? `https://${normalizeServerHost(store.auth.server)}/api/account/nodes`
    : store.subscription.url;
  for (const url of subscriptionCandidates(baseUrl, store.mirrors || [], { includeFormatJson: false })) {
    try {
      const res = await fetchText(url, 8000, 0, { method: "HEAD", extraHeaders, allowStatus: true });
      if (isAccount && res.statusCode === 401) {
        clearExpiredAuth();
        return null;
      }
      if (res.statusCode !== 200 && res.statusCode !== 403) continue;
      const subInfo = extractSubInfo(res.headers, "");
      if (!subInfo) continue;
      const fresh = loadStore();
      if (!fresh.auth && !fresh.subscription) return null;
      fresh.subInfo = subInfo;
      if (subInfo.mirrors && subInfo.mirrors.length) fresh.mirrors = subInfo.mirrors;
      saveStore(fresh);
      const payload = { profiles: fresh.profiles, remoteAt: fresh.remoteAt, network: fresh.network, subInfo: fresh.subInfo };
      send("vlist", payload);
      return payload;
    } catch { /* sonraki aynayi dene */ }
  }
  return null;
}

async function redeemCoupon(rawCode) {
  const code = String(rawCode || "").trim().toUpperCase();
  if (!isCouponCode(code)) throw new Error("Geçerli bir kupon kodu girin (örn: AETH-XXXX-XXXX)");
  const store = loadStore();
  const extraHeaders = deviceHeaders(store);

  if (store.auth && store.auth.accessToken) {
    const data = await accountApiCall("POST", "/api/account/redeem", { code });
    let pulled = null;
    try { pulled = await pullSubscription(); } catch { /* ok */ }
    const latest = loadStore();
    return {
      ok: true,
      message: (data && data.message) || "Kupon uygulandı!",
      profiles: (pulled && pulled.profiles) || latest.profiles,
      subInfo: (pulled && pulled.subInfo) || accountJsonToSubInfo(data && data.account) || latest.subInfo,
    };
  }

  if (store.subscription && store.subscription.url) {
    const baseUrl = new URL(store.subscription.url);
    baseUrl.search = "";
    baseUrl.hash = "";
    const redeemBase = `${baseUrl.origin}${baseUrl.pathname.replace(/\/+$/, "")}/redeem`;
    const candidates = subscriptionCandidates(redeemBase, store.mirrors || [], { includeFormatJson: false });
    let lastErr = null;
    for (const url of candidates) {
      try {
        const res = await fetchText(url, 12000, 0, {
          method: "POST",
          bodyPayload: { code },
          extraHeaders,
          allowStatus: true,
        });
        let data = null;
        try { data = JSON.parse(res.body || "{}"); } catch { data = null; }
        if (res.statusCode >= 200 && res.statusCode < 300) {
          const pulled = await pullSubscription();
          return {
            ok: true,
            message: (data && data.message) || "Kupon uygulandı!",
            ...pulled,
          };
        }
        const msg = (data && data.error) || res.body.trim().slice(0, 160) || `HTTP ${res.statusCode}`;
        lastErr = new Error(msg);
        if (res.statusCode >= 400 && res.statusCode < 500) break;
      } catch (e) {
        lastErr = e;
      }
    }
    throw lastErr || new Error("Kupon uygulanamadı");
  }

  // Abonelik yoksa aktivasyon kuponu olarak yeni hesap olustur
  const candidates = subscriptionCandidates(`https://${DEFAULT_SERVER}/redeem`, store.mirrors || [], { includeFormatJson: false });
  let lastErr = null;
  for (const url of candidates) {
    try {
      const res = await fetchText(url, 12000, 0, {
        method: "POST",
        bodyPayload: { code, name: shortDeviceName() },
        extraHeaders,
        allowStatus: true,
      });
      let data = null;
      try { data = JSON.parse(res.body || "{}"); } catch { data = null; }
      if (res.statusCode >= 200 && res.statusCode < 300 && data && (data.subUrl || data.token)) {
        const target = data.subUrl || data.token;
        const pulled = await setSubscription(target);
        return {
          ok: true,
          message: data.message || "Hesabınız aktifleştirildi!",
          ...pulled,
        };
      }
      const msg = (data && data.error) || res.body.trim().slice(0, 160) || `HTTP ${res.statusCode}`;
      lastErr = new Error(msg);
      if (res.statusCode >= 400 && res.statusCode < 500) break;
    } catch (e) {
      lastErr = e;
    }
  }
  throw lastErr || new Error("Kupon aktifleştirilemedi");
}

async function setSubscription(input) {
  const url = migrateSubscriptionUrl(normalizeSubscription(input, DEFAULT_SERVER), DEFAULT_SERVER, LEGACY_SERVERS);
  const store = loadStore();
  const previous = store.subscription;
  store.subscription = { url };
  saveStore(store);
  try {
    const res = await pullSubscription();
    scheduleSubRefresh();
    scheduleMetaRefresh();
    return res;
  } catch (e) {
    const s = loadStore();
    s.subscription = previous;
    saveStore(s);
    throw e;
  }
}

function addFromText(raw) {
  const text = String(raw || "").trim();
  if (!text) throw new Error("Boş");
  const lines = text.split(/\r?\n/).map((l) => l.trim()).filter(Boolean);
  if (lines.length === 1 && isCouponCode(text)) {
    const store = loadStore();
    if (!store.auth || !store.auth.accessToken) {
      throw new Error("Kupon kodunu Hesabım sekmesinden hesap oluştururken veya giriş yaptıktan sonra kullanabilirsiniz.");
    }
    return redeemCoupon(text).then((r) => r.profiles);
  }
  if (lines.length === 1) {
    const deep = parseDeepLink(text);
    if (deep || /^https?:\/\//i.test(text) || /^(sub\/)?[A-Za-z0-9_-]{8,64}$/.test(text)) {
      throw new Error("Aether hesapları için lütfen Hesabım sekmesinden kullanıcı adı ve şifrenizle giriş yapın.");
    }
  }
  const store = loadStore();
  const linkLines = lines.filter((l) => hasLinkScheme(l));
  if (linkLines.length) {
    for (const l of linkLines) {
      const { name, ob } = parseLink(l);
      const profile = makeProfile(ob, name, "local");
      store.profiles = store.profiles.filter((p) => p.id !== profile.id).concat(profile);
    }
    saveStore(store);
    return Promise.resolve(store.profiles);
  }
  const ob = proxyOutboundFromConfig(JSON.parse(text));
  if (!ob) throw new Error("Geçerli vless://, trojan://, vmess://, ss://, hy2:// veya wg:// linki girin.");
  const profile = makeProfile(ob, ob.server, "local");
  store.profiles = store.profiles.filter((p) => p.id !== profile.id).concat(profile);
  saveStore(store);
  return Promise.resolve(store.profiles);
}

// ---------------------------------------------------------------------------
// Yetki kontrolu (Windows fltmc + Linux root/setcap/pkexec + tek seferlik kurulum)
// ---------------------------------------------------------------------------

const LINUX_SYSTEM_CORE = "/usr/local/lib/aether/aether-core";
const LINUX_RESOLVED_POLKIT_MARKER = "/usr/local/lib/aether/resolved-polkit.ok";
let bundledCoreHashCache = { path: "", hash: "" };
let passwordlessCache = { key: "", value: null };
let winElevatedCache = null;
let pkexecCache = null;

function fileSha256(file) {
  try {
    return crypto.createHash("sha256").update(fs.readFileSync(file)).digest("hex");
  } catch {
    return "";
  }
}

function bundledCoreHash() {
  const p = corePath();
  if (bundledCoreHashCache.path === p && bundledCoreHashCache.hash) return bundledCoreHashCache.hash;
  const h = fileSha256(p);
  if (h) bundledCoreHashCache = { path: p, hash: h };
  return h;
}

function hasCapNetAdmin(file) {
  if (process.platform !== "linux" || !file || !fs.existsSync(file)) return false;
  for (const cmd of ["getcap", "/usr/sbin/getcap", "/sbin/getcap"]) {
    const caps = tryExec(cmd, [file]);
    if (caps && caps.includes("cap_net_admin")) return true;
  }
  return false;
}

function isLinuxRpFilterStrict() {
  if (process.platform !== "linux") return false;
  try {
    return fs.readFileSync("/proc/sys/net/ipv4/conf/all/rp_filter", "utf8").trim() === "1";
  } catch {
    return false;
  }
}

function needsResolvedPolkitRule() {
  const resolvedActive = fs.existsSync("/run/systemd/resolve/io.systemd.Resolve")
    || fs.existsSync("/run/systemd/resolve/stub-resolv.conf");
  if (!resolvedActive || !fs.existsSync("/etc/polkit-1/rules.d")) return false;
  return !fs.existsSync(LINUX_RESOLVED_POLKIT_MARKER);
}

function findPasswordlessTunCore() {
  if (process.platform !== "linux") return null;
  if (needsResolvedPolkitRule()) return null;
  // Siki rp_filter=1 aktifken setcap'li cekirdek sysctl degistiremez; pkexec veya 1 kez kurulum gerekir.
  const strictRp = isLinuxRpFilterStrict();
  if (strictRp) return null;
  const localBin = corePath();
  let cacheKey = `rp0|${localBin}`;
  try {
    const ls = fs.statSync(localBin);
    cacheKey += `:${ls.mtimeMs}:${ls.size}`;
  } catch { cacheKey += ":0"; }
  try {
    const ss = fs.statSync(LINUX_SYSTEM_CORE);
    cacheKey += `|sys:${ss.mtimeMs}:${ss.size}:${ss.mode}:${ss.uid}`;
  } catch { cacheKey += "|sys:0"; }
  if (passwordlessCache.key === cacheKey) return passwordlessCache.value;

  let found = null;
  if (hasCapNetAdmin(localBin)) {
    found = localBin;
  } else {
    try {
      const st = fs.statSync(LINUX_SYSTEM_CORE);
      if (st.isFile() && st.uid === 0 && (st.mode & 0o022) === 0 && hasCapNetAdmin(LINUX_SYSTEM_CORE)) {
        const wantHash = bundledCoreHash();
        if (wantHash && fileSha256(LINUX_SYSTEM_CORE) === wantHash) found = LINUX_SYSTEM_CORE;
      }
    } catch { /* kurulu degil */ }
  }
  passwordlessCache = { key: cacheKey, value: found };
  return found;
}

function isElevated() {
  if (process.platform === "win32") {
    if (winElevatedCache !== null) return winElevatedCache;
    try {
      execFileSync("fltmc", [], { windowsHide: true, stdio: "ignore", timeout: 4000 });
      winElevatedCache = true;
      return true;
    } catch {
      try {
        execFileSync("net", ["session"], { windowsHide: true, stdio: "ignore", timeout: 4000 });
        winElevatedCache = true;
        return true;
      } catch {
        winElevatedCache = false;
        return false;
      }
    }
  }
  if (typeof process.getuid === "function" && process.getuid() === 0) return true;
  if (process.platform === "linux") return Boolean(findPasswordlessTunCore());
  return false;
}

function installLinuxPasswordlessTun() {
  if (process.platform !== "linux") return Promise.reject(new Error("Yalnızca Linux için desteklenir."));
  if (!hasPkexec()) return Promise.reject(new Error("pkexec bulunamadı."));
  const bin = corePath();
  if (!fs.existsSync(bin)) return Promise.reject(new Error("Çekirdek bulunamadı."));
  let stagedBin;
  try {
    stagedBin = stageExecForRoot(bin, readLinuxMounts(), "cekirdegi");
  } catch (e) {
    return Promise.reject(e);
  }
  return new Promise((resolve, reject) => {
    const proc = spawn("pkexec", ["sh", "-c", buildTunInstallScript(LINUX_SYSTEM_CORE), "_", stagedBin], {
      cwd: "/",
      stdio: ["ignore", "pipe", "pipe"],
      windowsHide: true,
    });
    let stderr = "";
    let done = false;
    const finish = (err, res) => {
      if (done) return;
      done = true;
      clearTimeout(timer);
      if (err) reject(err);
      else resolve(res);
    };
    const timer = setTimeout(() => {
      try { proc.kill("SIGTERM"); } catch { /* yok */ }
      finish(new Error("Yönetici yetkilendirmesi zaman aşımına uğradı."));
    }, PKEXEC_AUTH_TIMEOUT_MS);
    proc.stderr.on("data", (d) => { stderr += d.toString(); });
    proc.on("error", (e) => finish(e));
    proc.on("close", (code) => {
      if (code === 0) {
        bundledCoreHashCache = { path: "", hash: "" };
        passwordlessCache = { key: "", value: null };
        pushLog("tun", `sifresiz TUN yetkisi kuruldu (${LINUX_SYSTEM_CORE})`);
        send("status", statusPayload());
        finish(null, { ok: true, tunPasswordless: isElevated() });
        return;
      }
      if (code === 41 || stderr.includes("SETCAP_MISSING")) {
        finish(new Error("Sistemde 'setcap' (libcap) aracı bulunamadı. Standart TUN modunu kullanabilirsiniz."));
        return;
      }
      const classified = classifyPkexecExit(code, stderr, false);
      finish(new Error(classified ? classified.message : `Kurulum başarısız (kod ${code ?? "?"})`));
    });
  });
}

function hasPkexec() {
  if (process.platform !== "linux") return false;
  if (pkexecCache !== null) return pkexecCache;
  pkexecCache = Boolean(tryExec("which", ["pkexec"]));
  return pkexecCache;
}

function isHostIpv6Enabled() {
  if (process.platform !== "linux") return true;
  for (const sysctl of [
    "/proc/sys/net/ipv6/conf/all/disable_ipv6",
    "/proc/sys/net/ipv6/conf/default/disable_ipv6",
  ]) {
    try {
      if (fs.readFileSync(sysctl, "utf8").trim() === "1") return false;
    } catch { /* dosya yoksa IPv6 durumunu varsayilan acik birak */ }
  }
  return true;
}

function readLinuxMounts() {
  try {
    return parseProcMounts(fs.readFileSync("/proc/mounts", "utf8"));
  } catch {
    return [];
  }
}

function safeRealpath(p) {
  try {
    return fs.realpathSync(p);
  } catch {
    return p;
  }
}

function stageExecForRoot(bin, mounts, label) {
  const realBin = safeRealpath(bin);
  if (!needsRootStaging(realBin, mounts)) return realBin;
  const uid = typeof process.getuid === "function" ? process.getuid() : process.pid;
  const candidates = [
    path.join(app.getPath("userData"), "runtime"),
    `/tmp/aether-tun-${uid}`,
    `/var/tmp/aether-tun-${uid}`,
  ];
  let dir = null;
  for (const c of candidates) {
    if (needsRootStaging(c, mounts)) continue;
    if (isMountNoExec(c, mounts)) continue;
    try {
      fs.mkdirSync(c, { recursive: true, mode: 0o700 });
      const lst = fs.lstatSync(c);
      if (!lst.isDirectory() || lst.isSymbolicLink() || (typeof process.getuid === "function" && lst.uid !== uid)) {
        continue;
      }
      fs.chmodSync(c, 0o700);
      dir = c;
      break;
    } catch { /* sonraki adaya gec */ }
  }
  if (!dir) throw new Error("Root erişimli geçici TUN çalışma dizini oluşturulamadı.");
  const dst = path.join(dir, path.basename(realBin));
  const srcStat = fs.statSync(realBin);
  let needCopy = true;
  try {
    const dstStat = fs.statSync(dst);
    if (dstStat.size === srcStat.size && Math.floor(dstStat.mtimeMs) === Math.floor(srcStat.mtimeMs)) {
      fs.chmodSync(dst, 0o700);
      needCopy = false;
    }
  } catch { /* hedef yok */ }
  if (needCopy) {
    const tmp = `${dst}.${process.pid}.tmp`;
    fs.copyFileSync(realBin, tmp);
    fs.chmodSync(tmp, 0o700);
    try { fs.utimesSync(tmp, srcStat.atime, srcStat.mtime); } catch { /* yoksay */ }
    fs.renameSync(tmp, dst);
  }
  pushLog("tun", `AppImage/FUSE ${label} root erisimli yola kopyalandi: ${dst}`);
  return dst;
}

// Linux AppImage (/tmp/.mount_*) veya kullaniciya ozel FUSE/ecryptfs/NFS baglantilarinda root (pkexec)
// dosyaya EACCES alir. Cekirdek/config boyle bir yoldaysa root'un okuyup calistirabilecegi ozel (0700) dizine kopyala.
function prepareRootCorePaths(bin, cfgPath) {
  if (process.platform !== "linux") return { coreBin: bin, coreCfg: cfgPath };
  const realCfg = safeRealpath(cfgPath);
  const mounts = readLinuxMounts();
  const coreBin = stageExecForRoot(bin, mounts, "cekirdegi");

  let coreCfg = realCfg;
  if (needsRootStaging(realCfg, mounts)) {
    const uid = typeof process.getuid === "function" ? process.getuid() : process.pid;
    const candidates = [
      path.join(app.getPath("userData"), "runtime"),
      `/tmp/aether-tun-${uid}`,
      `/var/tmp/aether-tun-${uid}`,
    ];
    let dir = null;
    for (const c of candidates) {
      if (needsRootStaging(c, mounts)) continue;
      try {
        fs.mkdirSync(c, { recursive: true, mode: 0o700 });
        const lst = fs.lstatSync(c);
        if (!lst.isDirectory() || lst.isSymbolicLink() || (typeof process.getuid === "function" && lst.uid !== uid)) {
          continue;
        }
        fs.chmodSync(c, 0o700);
        dir = c;
        break;
      } catch { /* sonraki adaya gec */ }
    }
    if (!dir) throw new Error("Root erişimli geçici TUN çalışma dizini oluşturulamadı.");
    const dst = path.join(dir, "active.json");
    const tmp = `${dst}.${process.pid}.tmp`;
    fs.copyFileSync(realCfg, tmp);
    fs.chmodSync(tmp, 0o600);
    fs.renameSync(tmp, dst);
    coreCfg = dst;
    pushLog("tun", `FUSE config root erisimli yola kopyalandi: ${coreCfg}`);
  }
  return { coreBin, coreCfg };
}

function resolveHostIPv4(host, timeoutMs = 3000) {
  const h = String(host || "").trim();
  if (!h) return Promise.resolve([]);
  const ver = net.isIP(h);
  if (ver === 4) return Promise.resolve(h.startsWith("127.") || h === "0.0.0.0" ? [] : [h]);
  if (ver === 6) return Promise.resolve([]);
  const clean = (list) => Array.from(new Set(
    (Array.isArray(list) ? list : [])
      .map((x) => (typeof x === "string" ? x : x && x.address))
      .filter((ip) => ip && net.isIPv4(ip) && !ip.startsWith("127.") && ip !== "0.0.0.0"),
  ));
  const lookup = dns.promises.resolve4(h)
    .then(clean)
    .catch(() => dns.promises.lookup(h, { family: 4, all: true }).then(clean).catch(() => []));
  return Promise.race([
    lookup,
    new Promise((resolve) => setTimeout(() => resolve([]), timeoutMs)),
  ]);
}

// ---------------------------------------------------------------------------
// Port & Tunel dogrulama (hizli paralel yoklama)
// ---------------------------------------------------------------------------

function allocateLoopbackPort() {
  return new Promise((resolve, reject) => {
    const srv = net.createServer();
    srv.unref();
    srv.on("error", reject);
    srv.listen(0, "127.0.0.1", () => {
      const { port } = srv.address();
      srv.close(() => resolve(port));
    });
  });
}

function isPortFree(port, allowLan = false) {
  return new Promise((resolve) => {
    const srv = net.createServer();
    srv.unref();
    srv.once("error", () => resolve(false));
    srv.listen(port, allowLan ? "0.0.0.0" : "127.0.0.1", () => srv.close(() => resolve(true)));
  });
}

function probeOne(url, viaProxy = true) {
  return new Promise((resolve, reject) => {
    const started = Date.now();
    const u = new URL(url);
    const port = effectiveLocalPort();
    const opts = viaProxy
      ? {
        host: "127.0.0.1", port, path: url, method: "GET",
        headers: { Host: u.host, Connection: "close", "User-Agent": "Aether" }, timeout: 4500,
      }
      : {
        host: u.hostname, port: Number(u.port) || 80, path: `${u.pathname}${u.search}`, method: "GET",
        headers: { Host: u.host, Connection: "close", "User-Agent": "Aether" }, timeout: 4500,
      };
    const req = http.request(opts, (res) => {
      let d = "";
      res.on("data", (c) => { d += c; });
      res.on("error", reject);
      res.on("end", () => {
        if (res.statusCode < 200 || res.statusCode >= 400) return reject(new Error(`HTTP ${res.statusCode}`));
        const ip = parseIp(d);
        if (ip) resolve({ ip, ms: Date.now() - started });
        else reject(new Error("ip alinamadi"));
      });
    });
    req.on("error", reject);
    req.on("timeout", () => { req.destroy(); reject(new Error("tunel zaman asimi")); });
    req.end();
  });
}

function probeViaProxy() {
  return Promise.any([
    probeOne("http://cloudflare.com/cdn-cgi/trace", true),
    probeOne("http://ipv4.icanhazip.com/", true),
    probeOne("http://checkip.amazonaws.com/", true),
  ]).catch(() => { throw new Error("tunel zaman asimi"); });
}

function probeDirect() {
  return Promise.any([
    probeOne("http://checkip.amazonaws.com/", false),
    probeOne("http://ipv4.icanhazip.com/", false),
    probeOne("http://cloudflare.com/cdn-cgi/trace", false),
  ]).catch(() => { throw new Error("TUN arayüzünden internet trafiği geçmedi (güvenlik duvarı veya yönlendirme engeli)."); });
}

function waitPort(port, ms, alive, proc = null) {
  return new Promise((resolve, reject) => {
    let settled = false;
    let timer = null;
    const start = Date.now();
    const cleanup = () => {
      if (timer) clearTimeout(timer);
      if (proc) proc.removeListener("close", onClose);
    };
    const done = (err) => {
      if (settled) return;
      settled = true;
      cleanup();
      if (err) reject(err);
      else resolve();
    };
    const onClose = () => done(new Error("surec kapandi"));
    if (proc) proc.once("close", onClose);

    const once = () => {
      if (settled) return;
      if (!alive()) return done(new Error("surec kapandi"));
      const s = net.connect({ host: "127.0.0.1", port }, () => {
        s.end();
        done(null);
      });
      s.on("error", () => {
        if (settled) return;
        if (!alive()) return done(new Error("surec kapandi"));
        if (Date.now() - start > ms) done(new Error("cekirdek portu acilmadi"));
        else timer = setTimeout(once, 150);
      });
    };
    once();
  });
}

async function waitForTunnel(proc, seq, isTun = false) {
  let last = new Error("tunel yok");
  await waitPort(effectiveLocalPort(), CORE_PORT_TIMEOUT_MS, () => child === proc && seq === connectSeq, proc);
  let proxyResult = null;
  for (let i = 0; i < 4; i++) {
    if (seq !== connectSeq) throw Object.assign(new Error("iptal edildi"), { cancelled: true });
    if (child !== proc) throw new Error("cekirdek beklenmedik sekilde kapandi");
    try {
      proxyResult = await probeViaProxy();
      break;
    } catch (e) {
      last = e;
    }
    await new Promise((r) => setTimeout(r, 350 + i * 250));
  }
  if (!proxyResult) throw last;
  if (!isTun) return proxyResult;

  // TUN modunda yalnizca yerel proxy portunu degil, gercek OS TUN arayuzunden trafik gectigini de dogrula.
  let directErr = null;
  for (let i = 0; i < 3; i++) {
    if (seq !== connectSeq) throw Object.assign(new Error("iptal edildi"), { cancelled: true });
    if (child !== proc) throw new Error("cekirdek beklenmedik sekilde kapandi");
    try {
      const tr = await probeDirect();
      pushLog("tun", `TUN dogrudan yoklama basarili: ${tr.ip} (${tr.ms}ms, proxy=${proxyResult.ip})`);
      return { ip: tr.ip || proxyResult.ip, ms: tr.ms || proxyResult.ms };
    } catch (e) {
      directErr = e;
    }
    await new Promise((r) => setTimeout(r, 450 + i * 350));
  }
  pushLog("tun", `TUN dogrudan yoklama basarisiz: ${directErr ? directErr.message : "zaman asimi"}`);
  throw Object.assign(directErr || new Error("TUN arayüzünden internet trafiği geçmedi."), { fatal: true });
}

// ---------------------------------------------------------------------------
// Tek bir profili baslatma + akilli otomatik yedekleme
// ---------------------------------------------------------------------------

async function startSingleProfile(profile, { seq, isTun, usePkexec, bin, xbin, uplink }) {
  const reality = isReality(profile.outbound);
  const sni = (profile.outbound.tls && profile.outbound.tls.server_name) || profile.outbound.server;
  const viaXray = needsXray(profile.outbound);
  const bypassTarget = isTun
    ? ((uplink && uplink.server) || (profile.outbound && profile.outbound.server) || "")
    : "";
  const [network, resolvedBypass] = await Promise.all([
    reality ? Promise.resolve(null) : probeNetwork(profile.outbound.server, sni, profile.outbound.server_port || 443, seq),
    bypassTarget ? resolveHostIPv4(bypassTarget) : Promise.resolve([]),
  ]);
  if (seq !== connectSeq) throw Object.assign(new Error("iptal edildi"), { cancelled: true });

  const insecure = Boolean(!reality && network && network.mitm);
  const explain = (msg) => (reality || network ? msg : `${msg} (Ağ yoklanamadı; güvenlik için sertifika doğrulaması açık tutuldu.)`);

  pushLog("core", `baslatiliyor: ${profile.name} (${profile.meta.proto}/${profile.meta.net}, tun=${isTun}, viaXray=${viaXray})`);

  // TUN modunda sunucu (veya kurum proxy) IP'sini TUN acilmadan once coz:
  let bypassIps = resolvedBypass;
  let dialAddress = "";
  if (isTun) {
    if (!(uplink && uplink.server) && viaXray && bypassIps.length && profile.outbound && !net.isIP(profile.outbound.server)) {
      dialAddress = bypassIps[0];
    }
    pushLog("tun", `bypass IP: ${bypassIps.join(", ") || "yok"}${dialAddress ? ` (xray dial=${dialAddress})` : ""}`);
  }

  let xrayPort = 0;
  let xrayBinActual = xbin;
  let xrayBuf = "";
  let coreBuf = "";
  const appendTo = (setter, getter) => (d) => {
    const text = d.toString();
    pushLog(setter === "xray" ? "xray" : "core", text);
    const next = getter() + text;
    if (setter === "xray") xrayBuf = next.length > 6000 ? next.slice(-3000) : next;
    else coreBuf = next.length > 6000 ? next.slice(-3000) : next;
  };

  if (viaXray) {
    if (!fs.existsSync(xbin)) throw new Error("Xray çekirdeği bulunamadı — GitHub Release paketini kullanın");
    // Linux AppImage/FUSE icinden calisan Xray'i de root erisimli dizine kopyala (find_process yedek guvenligi).
    if (isTun && usePkexec && process.platform === "linux") {
      try {
        xrayBinActual = stageExecForRoot(xbin, readLinuxMounts(), "xray");
      } catch { /* zorunlu degil; route_exclude_address ana bypass katmani */ }
    }
    const pins = reality ? [] : xrayPins(profile.outbound, network);
    if (insecure && !pins.length) {
      throw new Error("Ağın sertifikası okunamadı; XHTTP bu ağda kullanılamıyor. VMess HTTPUpgrade hattını deneyin.");
    }
    xrayPort = await allocateLoopbackPort();
    const xcfg = buildXrayConfig(profile.outbound, { pins, uplink, socksPort: xrayPort, dialAddress });
    const xcfgPath = dataPath("xray.json");
    writeAtomic(xcfgPath, JSON.stringify(xcfg, null, 2));

    const xproc = spawn(xrayBinActual, ["run", "-c", xcfgPath], {
      cwd: path.dirname(xrayBinActual),
      stdio: ["ignore", "pipe", "pipe"],
      windowsHide: true,
    });
    xrayChild = xproc;
    try { fs.writeFileSync(xrayPidPath(), String(xproc.pid)); } catch { /* yok */ }
    xproc.stdout.on("data", appendTo("xray", () => xrayBuf));
    xproc.stderr.on("data", appendTo("xray", () => xrayBuf));
    xproc.on("error", (err) => {
      pushLog("xray", `spawn hatasi: ${err.message}`);
      xrayBuf += `\n${err.message}\n`;
    });
    xproc.on("close", (code, signal) => {
      if (xrayChild !== xproc) return;
      xrayChild = null;
      if (!child) return;
      const errMsg = extractCoreError(xrayBuf) || `xray cikis ${code ?? signal ?? "?"}`;
      const st = loadStore().settings || DEFAULT_SETTINGS;
      const ks = Boolean(st.killSwitch);
      const wantReconnect = (st.autoReconnect !== false || ks) && Boolean(lastConnectArgs);
      if (ks) killSwitchActive = true;
      stopCore({ preserveKillSwitch: ks }).then(() => {
        const msg = explain(friendlyErr(errMsg));
        send("status", statusPayload({ lastError: msg }));
        if (wantReconnect) scheduleAutoReconnect(msg, ks);
      });
    });

    try {
      await waitPort(xrayPort, 7000, () => xrayChild === xproc && seq === connectSeq, xproc);
    } catch (e) {
      if (seq !== connectSeq) {
        if (xrayChild === xproc) xrayChild = null;
        await terminateChild(xproc, false);
        throw Object.assign(new Error("iptal edildi"), { cancelled: true });
      }
      const errMsg = extractCoreError(xrayBuf);
      await stopCore();
      throw new Error(errMsg ? explain(friendlyErr(errMsg)) : explain(friendlyErr(e)));
    }
    if (seq !== connectSeq) {
      if (xrayChild === xproc) xrayChild = null;
      await terminateChild(xproc, false);
      throw Object.assign(new Error("iptal edildi"), { cancelled: true });
    }
  }

  const currentSettings = loadStore().settings || DEFAULT_SETTINGS;
  const localPort = effectiveLocalPort();
  if (!(await isPortFree(localPort, Boolean(currentSettings.allowLan)))) {
    await stopCore();
    throw Object.assign(new Error(`Yerel proxy portu (${localPort}) başka bir uygulama tarafından kullanılıyor.`), { fatal: true });
  }

  const ipv6Enabled = isTun ? isHostIpv6Enabled() : true;
  if (isTun && !ipv6Enabled) {
    pushLog("tun", "host cekirdeginde IPv6 kapali; IPv4-only TUN yapilandirmasi kullaniliyor");
  }
  const apiPort = await allocateLoopbackPort().catch(() => 0);
  const apiSecret = apiPort ? crypto.randomBytes(12).toString("hex") : "";
  const realXbin = viaXray ? safeRealpath(xrayBinActual) : xrayBinActual;
  const cfg = buildCoreConfig(profile.outbound, {
    tun: isTun,
    insecure,
    uplink,
    localPort,
    xrayPort,
    xrayProcess: path.basename(realXbin),
    xrayPath: realXbin,
    platform: process.platform,
    ipv6: ipv6Enabled,
    bypassIps,
    apiPort,
    apiSecret,
    settings: currentSettings,
  });
  const cfgPath = dataPath("active.json");
  writeAtomic(cfgPath, JSON.stringify(cfg, null, 2));

  let proc;
  let authConfirmed = !(isTun && usePkexec);
  let resolveAuth = null;
  let rejectAuth = null;
  let authPromise = null;
  let startupSettled = false;

  if (isTun && usePkexec) {
    let staged;
    try {
      staged = prepareRootCorePaths(bin, cfgPath);
    } catch (e) {
      await stopCore();
      throw Object.assign(new Error(e.message), { fatal: true });
    }
    send("status", statusPayload({ connectingNote: "Yönetici şifresi bekleniyor…" }));
    authPromise = new Promise((res, rej) => {
      resolveAuth = res;
      rejectAuth = rej;
    });
    proc = spawn("pkexec", ["sh", "-c", buildPkexecWrapper(), "_", staged.coreBin, staged.coreCfg], {
      cwd: "/",
      stdio: ["pipe", "pipe", "pipe"],
      windowsHide: true,
    });
    if (proc.stdin) proc.stdin.on("error", () => {});
    childViaPkexec = true;
  } else {
    if (isTun) send("status", statusPayload({ connectingNote: "TUN arayüzü başlatılıyor…" }));
    proc = spawn(bin, ["run", "-c", cfgPath], {
      cwd: path.dirname(bin),
      stdio: ["ignore", "pipe", "pipe"],
      windowsHide: true,
    });
    childViaPkexec = false;
  }

  child = proc;
  activeId = profile.id;
  tunActive = isTun;
  try { fs.writeFileSync(pidPath(), String(proc.pid)); } catch { /* yok */ }
  const appendCore = appendTo("core", () => coreBuf);
  let authProbeBuf = "";
  proc.stderr.on("data", (chunk) => {
    const raw = chunk.toString();
    if (!authConfirmed) {
      authProbeBuf += raw;
      if (authProbeBuf.includes(PKEXEC_AUTH_MARKER)) {
        authConfirmed = true;
        pushLog("tun", "pkexec yetkilendirmesi onaylandi");
        if (resolveAuth) resolveAuth();
        const cleaned = authProbeBuf.replace(new RegExp(`^.*${PKEXEC_AUTH_MARKER}.*\\r?\\n?`, "gm"), "");
        authProbeBuf = "";
        if (cleaned.trim()) appendCore(Buffer.from(cleaned));
        return;
      }
      if (authProbeBuf.length > 4096) authProbeBuf = authProbeBuf.slice(-2048);
    }
    appendCore(chunk);
  });
  proc.stdout.on("data", appendCore);
  proc.on("error", (err) => {
    pushLog("core", `spawn hatasi: ${err.message}`);
    coreBuf += `\n${err.message}\n`;
    if (!authConfirmed && rejectAuth) {
      rejectAuth(Object.assign(new Error(err.message), { fatal: true }));
    }
  });
  proc.on("close", (code, signal) => {
    if (!authConfirmed && rejectAuth) {
      const classified = classifyPkexecExit(code, coreBuf, false);
      rejectAuth(Object.assign(new Error(classified.message), { fatal: true, code: classified.code }));
    }
    if (child !== proc) return;
    const rawErr = extractCoreError(coreBuf) || extractCoreError(xrayBuf);
    const unexpected = code !== 0 || Boolean(signal);
    const xproc = xrayChild;
    child = null;
    childViaPkexec = false;
    xrayChild = null;
    activeId = null;
    lastExitIp = "";
    lastLatencyMs = 0;
    tunActive = false;
    stopTrafficMonitor();
    if (xproc) terminateChild(xproc, false);
    try { fs.unlinkSync(pidPath()); } catch { /* yok */ }
    try { fs.unlinkSync(xrayPidPath()); } catch { /* yok */ }
    const st = loadStore().settings || DEFAULT_SETTINGS;
    const ks = unexpected && startupSettled && Boolean(st.killSwitch);
    const wantReconnect = unexpected && startupSettled && (st.autoReconnect !== false || ks) && Boolean(lastConnectArgs);
    if (ks) {
      killSwitchActive = true;
      // Proxy kapaliydiysa (TUN) bile tarayicilarin sizmasini onlemek icin olu yerel proxy'yi kurulu tut
      applySystemProxyAsync().catch(() => {});
    } else {
      clearSystemProxy();
    }
    // Baslangic asamasinda hata bildirimi try/catch tarafindan temizce yapilir; erken ham hata basma.
    if (!startupSettled) return;
    const lastError = unexpected
      ? explain(friendlyErr(rawErr || `cekirdek kapandi (${code ?? signal})`))
      : "";
    send("status", statusPayload({ lastError }));
    if (wantReconnect) scheduleAutoReconnect(lastError, ks);
  });

  try {
    if (isTun && usePkexec) {
      let authTimer = null;
      let cancelPoll = null;
      try {
        await Promise.race([
          authPromise,
          new Promise((_, rej) => {
            authTimer = setTimeout(() => {
              rej(Object.assign(new Error("Yönetici şifresi zaman aşımına uğradı."), { fatal: true, code: "AUTH_TIMEOUT" }));
            }, PKEXEC_AUTH_TIMEOUT_MS);
            cancelPoll = setInterval(() => {
              if (seq !== connectSeq) {
                rej(Object.assign(new Error("iptal edildi"), { cancelled: true }));
              }
            }, 150);
          }),
        ]);
      } finally {
        if (authTimer) clearTimeout(authTimer);
        if (cancelPoll) clearInterval(cancelPoll);
      }
      if (seq !== connectSeq || child !== proc) {
        if (child === proc) child = null;
        await terminateChild(proc, isTun && usePkexec);
        throw Object.assign(new Error("iptal edildi"), { cancelled: true });
      }
      // Yetki alindi: kabuga cekirdegi baslatma komutunu gonder ve port zaman asimini SIMDI baslat.
      try {
        proc.stdin.write("START\n");
      } catch (wErr) {
        throw Object.assign(new Error(`pkexec iletişim hatası: ${wErr.message}`), { fatal: true });
      }
      send("status", statusPayload({ connectingNote: "TUN arayüzü başlatılıyor…" }));
    }

    const r = await waitForTunnel(proc, seq, isTun);
    if (seq !== connectSeq) {
      if (child === proc) child = null;
      await terminateChild(proc, isTun && usePkexec);
      throw Object.assign(new Error("iptal edildi"), { cancelled: true });
    }
    if (child !== proc) {
      const rawErr = extractCoreError(coreBuf) || extractCoreError(xrayBuf);
      throw new Error(explain(friendlyErr(rawErr || "cekirdek kapandi")));
    }
    startupSettled = true;
    killSwitchActive = false;
    lastExitIp = r.ip;
    lastLatencyMs = r.ms;
    startTrafficMonitor(apiPort, apiSecret, proc);
    if (isTun) {
      await disableSystemProxyForTunAsync();
    } else {
      await applySystemProxyAsync();
    }
    const payload = statusPayload({ activeId: profile.id, connectingNote: "" });
    activeId = profile.id;
    send("status", payload);
    setTimeout(() => { refreshSubMetadata().catch(() => {}); }, 2500);
    return payload;
  } catch (e) {
    startupSettled = true;
    if (e && e.cancelled) {
      if (child === proc) child = null;
      await terminateChild(proc, isTun && usePkexec);
      throw e;
    }
    if (seq !== connectSeq) {
      if (child === proc) child = null;
      await terminateChild(proc, isTun && usePkexec);
      throw Object.assign(new Error("iptal edildi"), { cancelled: true });
    }
    const rawErr = extractCoreError(coreBuf) || extractCoreError(xrayBuf);
    pushLog("core", `baslatma hatasi: ${rawErr || (e && e.message) || e}`);
    await stopCore();
    if (e && e.fatal) {
      const msg = e.code ? friendlyErr(e) : explain(friendlyErr(rawErr || e));
      throw Object.assign(new Error(msg), { fatal: true, code: e.code });
    }
    const primary = friendlyErr(rawErr || e);
    const fatal = isTun && isFatalTunError(rawErr || (e && e.message));
    throw Object.assign(new Error(explain(primary)), { fatal });
  }
}

function scheduleAutoReconnect(initialErr, ks, attempt = 1) {
  cancelAutoReconnect();
  const maxTries = ks ? 5 : 3;
  if (!lastConnectArgs || attempt > maxTries || quitting) {
    send("status", statusPayload({ lastError: initialErr, connectingNote: "" }));
    return;
  }
  const delayMs = (ks ? 1500 : 2500) * attempt;
  pushLog("watchdog", `otomatik yeniden baglanti denemesi ${attempt}/${maxTries} (${delayMs}ms)`);
  send("status", statusPayload({
    lastError: initialErr,
    connectingNote: `Yeniden bağlanıyor… (${attempt}/${maxTries})`,
  }));
  reconnectTimer = setTimeout(async () => {
    reconnectTimer = null;
    if (quitting || child || !lastConnectArgs) return;
    try {
      await startCore(lastConnectArgs.id, lastConnectArgs.transport);
    } catch (e) {
      if (e && (e.cancelled || String(e.message || "").includes("iptal"))) return;
      scheduleAutoReconnect((e && e.message) || initialErr, ks, attempt + 1);
    }
  }, delayMs);
}

async function startCore(id, transport) {
  cancelAutoReconnect();
  lastConnectArgs = { id, transport: typeof transport === "string" ? transport : "auto" };
  return runSerialized(() => startCoreImpl(id, typeof transport === "string" ? transport : "auto"));
}

async function startCoreImpl(id, transport) {
  if (child || xrayChild) await stopCore({ preserveKillSwitch: killSwitchActive });
  const seq = ++connectSeq;
  const store = loadStore();
  const bin = corePath();
  const xbin = xrayPath();
  if (!fs.existsSync(bin)) throw new Error("Çekirdek bulunamadı — GitHub Release paketini kullanın");

  const isTun = Boolean(store.tunMode);
  let usePkexec = false;
  let coreBin = bin;
  if (isTun) {
    if (process.platform === "win32") {
      if (!fs.existsSync(path.join(path.dirname(bin), "wintun.dll"))) {
        throw new Error("wintun.dll bulunamadı — antivirüs engellemiş olabilir veya paketi yeniden indirin.");
      }
      if (!isElevated()) {
        const e = new Error("TUN modu yönetici yetkisi ister.");
        e.code = "NEED_ADMIN";
        throw e;
      }
    } else if (process.platform === "linux") {
      const pwCore = (typeof process.getuid === "function" && process.getuid() === 0) ? bin : findPasswordlessTunCore();
      if (pwCore) {
        coreBin = pwCore;
        pushLog("tun", `sifresiz TUN cekirdegi kullaniliyor: ${coreBin}`);
      } else if (hasPkexec()) {
        usePkexec = true;
      } else {
        const e = new Error(`TUN modu yönetici yetkisi ister. Alternatif: sudo setcap cap_net_admin,cap_net_bind_service+ep "${bin}"`);
        e.code = "NEED_ADMIN";
        throw e;
      }
    } else if (!isElevated()) {
      const e = new Error("TUN modu yönetici yetkisi ister.");
      e.code = "NEED_ADMIN";
      throw e;
    }
  }

  const uplink = detectUplink();
  const knownMitm = Boolean(store.network && store.network.mitm);

  // Secilen hat: "exact" -> dogrudan secili dugum; "__auto__" veya "auto" -> akilli otomatik yedekleme.
  let candidates;
  if (transport === "exact") {
    const exact = store.profiles.find((p) => p.id === id);
    if (!exact) throw new Error("Düğüm yok");
    candidates = [exact];
  } else if (id === "__auto__" || !transport || transport === "auto") {
    const pref = id && id !== "__auto__" ? id : null;
    candidates = smartAutoCandidates(store, pref, { mitm: knownMitm }).slice(0, 3);
    if (!candidates.length) throw new Error("Düğüm yok");
  } else {
    candidates = [pickProfile(store, id, transport, { preferEncrypted: knownMitm })];
  }

  let lastErr = null;
  for (let i = 0; i < candidates.length; i++) {
    const candidate = candidates[i];
    if (seq !== connectSeq) throw new Error("iptal edildi");
    if (i > 0) {
      pushLog("core", `yedek hat deneniyor (${i + 1}/${candidates.length}): ${candidate.name}`);
      send("status", statusPayload({ connectingNote: `Yedek hat deneniyor: ${candidate.name}` }));
    }
    try {
      return await startSingleProfile(candidate, { seq, isTun, usePkexec, bin: coreBin, xbin, uplink });
    } catch (e) {
      if ((e && e.cancelled) || seq !== connectSeq) throw new Error("iptal edildi");
      lastErr = e;
      pushLog("core", `${candidate.name} basarisiz: ${e.message}`);
      // Yetki iptali, Polkit hatasi veya yerel TUN acilis hatasinda baska hatlari deneyip tekrar sifre isteme.
      if (e && e.fatal) throw e;
    }
  }
  throw lastErr || new Error("Bağlantı kurulamadı");
}

// ---------------------------------------------------------------------------
// Tarayici (ayri profil ile; acik Chrome --proxy-server'i yok sayar)
// ---------------------------------------------------------------------------

function findBrowser() {
  if (process.platform === "win32") {
    const env = process.env;
    const candidates = [
      path.join(env.PROGRAMFILES || "C:\\Program Files", "Google\\Chrome\\Application\\chrome.exe"),
      path.join(env["PROGRAMFILES(X86)"] || "C:\\Program Files (x86)", "Google\\Chrome\\Application\\chrome.exe"),
      path.join(env.LOCALAPPDATA || "", "Google\\Chrome\\Application\\chrome.exe"),
      path.join(env["PROGRAMFILES(X86)"] || "C:\\Program Files (x86)", "Microsoft\\Edge\\Application\\msedge.exe"),
      path.join(env.PROGRAMFILES || "C:\\Program Files", "Microsoft\\Edge\\Application\\msedge.exe"),
    ];
    return candidates.find((p) => p && fs.existsSync(p)) || null;
  }
  for (const b of ["google-chrome-stable", "google-chrome", "brave", "brave-browser", "chromium-browser", "chromium", "vivaldi-stable", "microsoft-edge"]) {
    const found = tryExec("which", [b]);
    if (found) return found;
  }
  return null;
}

// ---------------------------------------------------------------------------
// Pencere / tepsi (840x580 iki panelli modern masaustu duzeni)
// ---------------------------------------------------------------------------

function themeChromeColors(theme) {
  return theme === "light"
    ? { bg: "#F6F6F3", symbol: "#545A66" }
    : { bg: "#0D1017", symbol: "#9AA2B2" };
}

function createWindow() {
  const store = loadStore();
  const colors = themeChromeColors(store.theme);
  const ico = iconFile();
  const opts = {
    width: 880, height: 620, minWidth: 740, minHeight: 540,
    backgroundColor: colors.bg, autoHideMenuBar: true, title: "Aether", show: false,
    icon: fs.existsSync(ico) ? ico : undefined,
    webPreferences: { preload: path.join(__dirname, "preload.js"), contextIsolation: true, nodeIntegration: false, sandbox: true },
  };
  if (process.platform === "win32") {
    opts.titleBarStyle = "hidden";
    opts.titleBarOverlay = { color: colors.bg, symbolColor: colors.symbol, height: 44 };
  } else if (process.platform === "darwin") {
    opts.titleBarStyle = "hiddenInset";
  }
  win = new BrowserWindow(opts);
  win.loadFile(path.join(__dirname, "renderer", "index.html"));
  win.once("ready-to-show", () => {
    win.show();
    if (startupVlistErr) {
      send("vlist-error", { message: startupVlistErr });
      startupVlistErr = null;
    }
    const s = loadStore();
    const wantAuto = (autoConnectOnLaunch && isElevated())
      || (Boolean(s.settings && s.settings.autoConnect) && (!s.tunMode || isElevated()));
    if (wantAuto) {
      const target = (s.selectedId && s.profiles.some((p) => p.id === s.selectedId) && s.selectedId)
        || (s.profiles[0] && s.profiles[0].id);
      if (target) {
        startCore(target, s.autoNode !== false ? "auto" : "exact").catch((e) => {
          send("status", statusPayload({ lastError: e.message || String(e), connectingNote: "" }));
        });
      }
    }
  });
  win.on("close", (e) => {
    if (!quitting && child && tray) {
      e.preventDefault();
      win.hide();
      return;
    }
    stopCoreSync();
  });
  win.on("session-end", () => shutdownAllSync());
  win.webContents.setWindowOpenHandler(() => ({ action: "deny" }));
  win.webContents.on("will-navigate", (e) => e.preventDefault());
}

function updateTrayMenu() {
  if (!tray) return;
  const store = loadStore();
  const en = store.locale === "en";
  const isUp = Boolean(child);
  const statusLbl = isUp
    ? (lastExitIp ? `${en ? "Connected" : "Bağlı"} · ${lastExitIp}` : (en ? "Connected" : "Bağlı"))
    : (killSwitchActive ? (en ? "Kill Switch Active" : "Kill Switch Aktif") : (en ? "Disconnected" : "Bağlı değil"));
  const quickNodes = (store.profiles || []).slice(0, 6).map((p) => ({
    label: `${p.id === activeId && isUp ? "✓ " : ""}${String(p.name || "").slice(0, 34)}`,
    click: () => {
      const s = loadStore();
      s.autoNode = false;
      s.selectedId = p.id;
      saveStore(s);
      startCore(p.id, "exact").catch((e) => {
        send("status", statusPayload({ lastError: e.message || String(e) }));
      });
    },
  }));
  const targetId = (store.selectedId && store.profiles.some((p) => p.id === store.selectedId) && store.selectedId)
    || (store.profiles[0] && store.profiles[0].id);
  tray.setToolTip(`Aether — ${statusLbl}`);
  tray.setContextMenu(Menu.buildFromTemplate([
    { label: statusLbl, enabled: false },
    {
      label: isUp ? (en ? "Disconnect" : "Bağlantıyı Kes") : (en ? "Connect" : "Bağlan"),
      enabled: isUp || Boolean(targetId),
      click: () => {
        if (isUp) stopCore();
        else if (targetId) {
          startCore(targetId, store.autoNode !== false ? "auto" : "exact").catch((e) => {
            send("status", statusPayload({ lastError: e.message || String(e) }));
          });
        }
      },
    },
    {
      label: store.tunMode ? (en ? "Mode: Full VPN (TUN)" : "Mod: Tam VPN (TUN)") : (en ? "Mode: System Proxy" : "Mod: Sistem Proxy"),
      click: async () => {
        const s = loadStore();
        s.tunMode = !s.tunMode;
        saveStore(s);
        send("status", statusPayload());
        if (isUp && activeId) {
          startCore(activeId, s.autoNode !== false ? "auto" : "exact").catch((e) => {
            send("status", statusPayload({ lastError: e.message || String(e) }));
          });
        }
      },
    },
    ...(quickNodes.length ? [{ label: en ? "Quick Nodes" : "Hızlı Sunucular", submenu: quickNodes }] : []),
    { type: "separator" },
    { label: en ? "Show Window" : "Pencereyi Göster", click: () => { if (win) { win.show(); win.focus(); } } },
    { label: en ? "Quit" : "Çıkış", click: () => { shutdownAllSync(); app.quit(); } },
  ]));
}

function createTray() {
  try {
    const ico = iconFile();
    let img = fs.existsSync(ico) ? nativeImage.createFromPath(ico) : nativeImage.createEmpty();
    if (!img.isEmpty()) img = img.resize({ width: 16, height: 16 });
    tray = new Tray(img);
    tray.setToolTip("Aether");
    tray.on("click", () => { if (win) { win.show(); win.focus(); } });
    updateTrayMenu();
  } catch (e) {
    pushLog("tray", `tepsi olusturulamadi: ${e.message}`);
  }
}

function shutdownAllSync() {
  if (quitting) return;
  quitting = true;
  stopCoreSync();
}

// ---------------------------------------------------------------------------
// Uygulama yasam dongusu
// ---------------------------------------------------------------------------

function focusMainWindow() {
  if (win && !win.isDestroyed()) {
    if (win.isMinimized()) win.restore();
    win.show();
    win.focus();
  }
}

function handleDeepLink(rawUrl) {
  const target = parseDeepLink(rawUrl);
  if (!target) return;
  focusMainWindow();
  pushLog("deeplink", `aether:// içe aktarılıyor`);
  setSubscription(target)
    .then((r) => {
      send("vlist", r);
      send("status", statusPayload());
    })
    .catch((e) => {
      const msg = friendlyErr(e);
      if (win && !win.isDestroyed() && !win.webContents.isLoading()) send("vlist-error", { message: msg });
      else startupVlistErr = msg;
    });
}

app.on("second-instance", (_ev, argv) => {
  focusMainWindow();
  const link = Array.isArray(argv) ? argv.find((a) => /^aether:\/\//i.test(String(a || "").trim())) : null;
  if (link) handleDeepLink(link);
});

app.on("open-url", (ev, url) => {
  ev.preventDefault();
  if (app.isReady()) handleDeepLink(url);
  else pendingDeepLink = url;
});

function scheduleMetaRefresh() {
  if (metaRefreshTimer) {
    clearInterval(metaRefreshTimer);
    metaRefreshTimer = null;
  }
  const s = loadStore();
  if (!s.auth && !s.subscription) return;
  metaRefreshTimer = setInterval(() => {
    const cur = loadStore();
    if (!cur.auth && !cur.subscription) return;
    refreshSubMetadata().catch(() => {});
  }, 5 * 60 * 1000);
  if (metaRefreshTimer.unref) metaRefreshTimer.unref();
}

function scheduleSubRefresh() {
  if (subRefreshTimer) {
    clearInterval(subRefreshTimer);
    subRefreshTimer = null;
  }
  const s = loadStore();
  const hrs = Number(s.settings && s.settings.subRefreshHours) || 0;
  if (hrs <= 0 || (!s.auth && !s.subscription)) return;
  subRefreshTimer = setInterval(() => {
    const cur = loadStore();
    if (!cur.auth && !cur.subscription) return;
    pullSubscription().then((r) => send("vlist", r)).catch(() => {});
  }, hrs * 3600 * 1000);
  if (subRefreshTimer.unref) subRefreshTimer.unref();
}

function applyLinuxAutostart(enable) {
  if (process.platform !== "linux") return;
  try {
    const dir = path.join(app.getPath("home"), ".config", "autostart");
    const file = path.join(dir, "aether-vpn.desktop");
    if (enable) {
      fs.mkdirSync(dir, { recursive: true });
      const execPath = process.env.APPIMAGE || process.execPath;
      const content = [
        "[Desktop Entry]",
        "Type=Application",
        "Name=Aether VPN",
        `Exec="${execPath}"`,
        "X-GNOME-Autostart-enabled=true",
        "Terminal=false",
        "",
      ].join("\n");
      fs.writeFileSync(file, content, { encoding: "utf8", mode: 0o644 });
    } else if (fs.existsSync(file)) {
      fs.unlinkSync(file);
    }
  } catch (e) {
    pushLog("autostart", `Linux autostart guncellenemedi: ${e.message}`);
  }
}

app.whenReady().then(() => {
  try {
    if (process.defaultApp && process.argv.length >= 2) {
      app.setAsDefaultProtocolClient("aether", process.execPath, [path.resolve(process.argv[1])]);
    } else {
      app.setAsDefaultProtocolClient("aether");
    }
  } catch { /* desteklenmiyor */ }
  try {
    session.defaultSession.setPermissionRequestHandler((_wc, _perm, cb) => cb(false));
  } catch { /* yoksay */ }
  killStale();
  try { clearSystemProxy(); } catch { /* yok */ }
  createWindow();
  createTray();
  const store = loadStore();
  saveStore(store);
  scheduleSubRefresh();
  scheduleMetaRefresh();
  if (pendingDeepLink) {
    const link = pendingDeepLink;
    pendingDeepLink = null;
    handleDeepLink(link);
  } else if (store.auth || store.subscription) {
    pullSubscription()
      .then((r) => send("vlist", r))
      .catch((e) => {
        const msg = friendlyErr(e);
        if (win && !win.isDestroyed() && !win.webContents.isLoading()) send("vlist-error", { message: msg });
        else startupVlistErr = msg;
      });
  }
});

app.on("window-all-closed", () => { shutdownAllSync(); app.quit(); });
app.on("before-quit", shutdownAllSync);
try {
  powerMonitor.on("shutdown", shutdownAllSync);
  powerMonitor.on("resume", () => {
    // Uyku sonrasi ag degismis olabilir (okul <-> ev); eski MITM onbellegini temizle.
    netProbeCache.clear();
    const store = loadStore();
    if (store.network) {
      store.network = null;
      saveStore(store);
      send("status", statusPayload());
    }
  });
} catch { /* desteklenmiyor */ }
process.on("SIGINT", () => { shutdownAllSync(); app.quit(); });
process.on("SIGTERM", () => { shutdownAllSync(); app.quit(); });
process.on("unhandledRejection", (reason) => {
  const msg = reason && reason.message ? reason.message : String(reason);
  pushLog("fatal", `unhandledRejection: ${msg}`);
});
process.on("uncaughtException", (e) => {
  console.error(e);
  pushLog("fatal", e.message || String(e));
  try { stopCoreSync(); } catch { /* yok */ }
  process.exit(1);
});

// ---------------------------------------------------------------------------
// IPC
// ---------------------------------------------------------------------------

ipcMain.handle("state", () => {
  const store = loadStore();
  return Object.assign(statusPayload(), {
    profiles: store.profiles,
    locale: store.locale,
    theme: store.theme,
    mood: store.mood,
    autoNode: store.autoNode !== false,
    selectedId: store.selectedId,
    selectedProto: store.selectedProto,
    favorites: store.favorites || [],
    settings: store.settings || DEFAULT_SETTINGS,
    remoteAt: store.remoteAt,
    subInfo: store.subInfo || null,
  });
});

ipcMain.handle("set-locale", (_e, locale) => {
  const store = loadStore();
  store.locale = locale === "en" ? "en" : "tr";
  saveStore(store);
  updateTrayMenu();
  return store.locale;
});

ipcMain.handle("set-theme", (_e, theme) => {
  const next = theme === "light" ? "light" : "dark";
  const store = loadStore();
  store.theme = next;
  saveStore(store);
  if (win && !win.isDestroyed()) {
    const c = themeChromeColors(next);
    win.setBackgroundColor(c.bg);
    if (process.platform === "win32" && typeof win.setTitleBarOverlay === "function") {
      try { win.setTitleBarOverlay({ color: c.bg, symbolColor: c.symbol, height: 44 }); } catch { /* yok */ }
    }
  }
  return next;
});

ipcMain.handle("set-mood", (_e, mood) => {
  const next = ["sage", "apricot", "pearl", "rose"].includes(mood) ? mood : "sage";
  const store = loadStore();
  store.mood = next;
  saveStore(store);
  return next;
});

ipcMain.handle("set-selection", (_e, selectedId, autoNode) => {
  const store = loadStore();
  if (selectedId !== undefined) store.selectedId = selectedId ? String(selectedId) : null;
  if (typeof autoNode === "boolean") store.autoNode = autoNode;
  store.selectedProto = "auto";
  saveStore(store);
  return { selectedId: store.selectedId, autoNode: store.autoNode };
});

ipcMain.handle("save-settings", (_e, next) => {
  const store = loadStore();
  const prevAuto = Boolean(store.settings && store.settings.autostart);
  store.settings = normalizeSettings(Object.assign({}, store.settings, next || {}));
  saveStore(store);
  if (Boolean(store.settings.autostart) !== prevAuto) {
    try {
      if (process.platform === "linux") {
        applyLinuxAutostart(Boolean(store.settings.autostart));
      } else if (typeof app.setLoginItemSettings === "function" && (process.platform === "win32" || process.platform === "darwin")) {
        app.setLoginItemSettings({ openAtLogin: Boolean(store.settings.autostart) });
      }
    } catch { /* yoksay */ }
  }
  scheduleSubRefresh();
  return store.settings;
});

ipcMain.handle("toggle-favorite", (_e, id) => {
  const store = loadStore();
  const sid = String(id || "");
  const favs = new Set(store.favorites || []);
  if (favs.has(sid)) favs.delete(sid);
  else if (sid) favs.add(sid);
  store.favorites = Array.from(favs);
  saveStore(store);
  return store.favorites;
});

function tcpPingHost(host, port, timeoutMs = 2600) {
  return new Promise((resolve) => {
    if (!host) return resolve(null);
    const started = Date.now();
    const sock = net.createConnection({ host, port: Number(port) || 443 });
    let done = false;
    const finish = (ms) => {
      if (done) return;
      done = true;
      try { sock.destroy(); } catch { /* yok */ }
      resolve(ms);
    };
    sock.setTimeout(timeoutMs);
    sock.once("connect", () => finish(Math.max(1, Date.now() - started)));
    sock.once("timeout", () => finish(null));
    sock.once("error", () => finish(null));
  });
}

ipcMain.handle("ping-one", async (_e, id) => {
  const store = loadStore();
  const prof = store.profiles.find((p) => p.id === id);
  if (!prof) return { profileId: id, latencyMs: null };
  const ms = await tcpPingHost(prof.outbound && prof.outbound.server, prof.outbound && prof.outbound.server_port);
  return { profileId: prof.id, latencyMs: ms };
});

ipcMain.handle("ping-all", async () => {
  const store = loadStore();
  const list = store.profiles || [];
  const results = new Array(list.length);
  let cursor = 0;
  const workers = Array.from({ length: Math.min(8, Math.max(1, list.length)) }, async () => {
    while (cursor < list.length) {
      const i = cursor++;
      const p = list[i];
      results[i] = {
        profileId: p.id,
        latencyMs: await tcpPingHost(p.outbound && p.outbound.server, p.outbound && p.outbound.server_port),
      };
    }
  });
  await Promise.all(workers);
  return results;
});

function testIpv6Reachable(timeoutMs = 1800) {
  return new Promise((resolve) => {
    const sock = net.createConnection({ host: "2606:4700:4700::1111", port: 443 });
    let done = false;
    const finish = (ok) => {
      if (done) return;
      done = true;
      try { sock.destroy(); } catch { /* yok */ }
      resolve(ok);
    };
    sock.setTimeout(timeoutMs);
    sock.once("connect", () => finish(true));
    sock.once("timeout", () => finish(false));
    sock.once("error", () => finish(false));
  });
}

ipcMain.handle("run-diagnostics", async () => {
  const running = Boolean(child);
  const store = loadStore();
  const en = store.locale === "en";
  const dnsPreset = (store.settings && store.settings.dnsPreset) || "cloudflare";
  const ipv6Enabled = Boolean(store.settings && store.settings.ipv6Enabled);

  const [tunnelRes, dnsOk, ipv6Leak] = await Promise.all([
    running
      ? probeViaProxy().catch(() => null)
      : probeDirect().catch(() => null),
    dns.promises.resolve4("cloudflare.com").then(() => true).catch(() =>
      new Promise((res) => dns.lookup("cloudflare.com", { family: 4 }, (err) => res(!err)))),
    running && !ipv6Enabled ? testIpv6Reachable(1800) : Promise.resolve(false),
  ]);

  const tunnelOk = running ? Boolean(tunnelRes && tunnelRes.ip) : false;
  const exitIp = (tunnelRes && tunnelRes.ip) || lastExitIp || "";
  const latencyMs = (tunnelRes && tunnelRes.ms) || lastLatencyMs || 0;
  const dnsResolver = running
    ? (dnsPreset === "system"
      ? (en ? "System DNS" : "Sistem DNS")
      : (tunActive ? `VPN TUN DNS (${dnsPreset})` : `Proxy DNS (${dnsPreset})`))
    : (en ? "System DNS" : "Sistem DNS");

  let summary;
  if (!running) {
    summary = en
      ? `VPN disconnected. Direct IP: ${exitIp || "—"}.`
      : `VPN bağlantısı kapalı. Doğrudan IP: ${exitIp || "—"}.`;
  } else if (!tunnelOk) {
    summary = en
      ? "Tunnel is running but did not respond to live probe."
      : "Tünel çalışıyor ancak canlı yoklamaya yanıt vermedi.";
  } else if (ipv6Leak) {
    summary = en
      ? `Tunnel active (${exitIp}, ${latencyMs} ms) — IPv6 leak detected!`
      : `Tünel aktif (${exitIp}, ${latencyMs} ms) — IPv6 sızıntısı tespit edildi!`;
  } else {
    summary = en
      ? `Tunnel healthy (${tunActive ? "TUN" : "Proxy"}), exit IP ${exitIp} (${latencyMs} ms).`
      : `Tünel sağlıklı (${tunActive ? "TUN" : "Proxy"}), çıkış IP ${exitIp} (${latencyMs} ms).`;
  }

  return {
    tunnelOk,
    exitIp,
    latencyMs,
    dnsOk,
    dnsResolver,
    ipv6Checked: running && !ipv6Enabled,
    ipv6Leak,
    summary,
  };
});

ipcMain.handle("repair-network", async () => {
  await stopCore();
  killStale();
  try { await clearSystemProxyAsync(); } catch { clearSystemProxy(); }
  pushLog("repair", "Sistem proxy ve artık çekirdek süreçleri temizlendi.");
  send("status", statusPayload());
  return "Sistem proxy ve çekirdek durumu sıfırlandı.";
});

ipcMain.handle("get-logs", () => logRing.slice());

ipcMain.handle("clear-logs", () => {
  logRing.length = 0;
  return true;
});

ipcMain.handle("set-tun", async (_e, on) => {
  const want = Boolean(on);
  const store = loadStore();
  const prev = Boolean(store.tunMode);
  const wasRunning = Boolean(child);
  const prevActiveId = activeId;
  store.tunMode = want;
  saveStore(store);
  if (wasRunning && prev !== want && prevActiveId) {
    try {
      const targetId = store.autoNode ? "__auto__" : prevActiveId;
      const mode = store.autoNode ? "auto" : "exact";
      return await startCore(targetId, mode);
    } catch (e) {
      const s = loadStore();
      s.tunMode = prev;
      saveStore(s);
      send("status", statusPayload({ connectingNote: "" }));
      throw new Error(e.code === "NEED_ADMIN" ? `NEED_ADMIN:${e.message}` : e.message);
    }
  }
  const payload = statusPayload();
  send("status", payload);
  return payload;
});

ipcMain.handle("add-profile", (_e, text) => addFromText(text));

ipcMain.handle("remove-profile", async (_e, id) => {
  const store = loadStore();
  if (activeId === id) await stopCore();
  store.profiles = store.profiles.filter((p) => p.id !== id);
  if (store.selectedId === id) store.selectedId = store.profiles[0] ? store.profiles[0].id : null;
  saveStore(store);
  return store.profiles;
});

ipcMain.handle("clear-subscription", async () => {
  const store = loadStore();
  if (activeId && store.profiles.some((p) => p.id === activeId && p.source === "remote")) {
    await stopCore();
  }
  store.subscription = null;
  store.subInfo = null;
  store.remoteAt = null;
  store.profiles = store.profiles.filter((p) => p.source === "local");
  const validIds = new Set(store.profiles.map((p) => p.id));
  store.favorites = (store.favorites || []).filter((id) => validIds.has(id));
  if (store.selectedId && !validIds.has(store.selectedId)) {
    store.selectedId = store.profiles[0] ? store.profiles[0].id : null;
  }
  saveStore(store);
  scheduleSubRefresh();
  scheduleMetaRefresh();
  send("status", statusPayload());
  return { profiles: store.profiles, subscription: "", subInfo: null };
});

ipcMain.handle("connect", async (_e, id, transport) => {
  try {
    return await startCore(id, transport);
  } catch (e) {
    throw new Error(e.code === "NEED_ADMIN" ? `NEED_ADMIN:${e.message}` : e.message);
  }
});

ipcMain.handle("disconnect", async () => {
  await stopCore();
  return statusPayload();
});

ipcMain.handle("launch-browser", () => {
  const exe = findBrowser();
  if (!exe) return { ok: false, error: "Chrome/Edge bulunamadı" };
  const args = [
    `--proxy-server=http://127.0.0.1:${effectiveLocalPort()}`,
    `--user-data-dir=${dataPath("browser-profile")}`,
    "--no-first-run",
    "--no-default-browser-check",
    "https://www.google.com",
  ];
  spawn(exe, args, { detached: true, stdio: "ignore", windowsHide: false }).unref();
  return { ok: true, browser: path.basename(exe) };
});

ipcMain.handle("refresh-vlist", () => pullSubscription());
ipcMain.handle("refresh-meta", () => refreshSubMetadata());
ipcMain.handle("redeem-coupon", (_e, code) => redeemCoupon(code));

ipcMain.handle("auth-config", (_e, server) => fetchAuthConfig(server));
ipcMain.handle("auth-login", async (_e, payload) => {
  const p = payload && typeof payload === "object" ? payload : {};
  const data = await postAuthEndpoint(p.server, "/api/auth/login", {
    username: p.username,
    password: p.password,
  });
  return completeAuthSession(p.server, data);
});
ipcMain.handle("auth-register", async (_e, payload) => {
  const p = payload && typeof payload === "object" ? payload : {};
  const data = await postAuthEndpoint(p.server, "/api/auth/register", {
    username: p.username,
    password: p.password,
    email: p.email || "",
    couponCode: p.couponCode || "",
  });
  return completeAuthSession(p.server, data);
});
ipcMain.handle("auth-recover", async (_e, payload) => {
  const p = payload && typeof payload === "object" ? payload : {};
  const data = await postAuthEndpoint(p.server, "/api/auth/recover", {
    username: p.username,
    recoveryCode: p.recoveryCode,
    newPassword: p.newPassword,
  });
  return completeAuthSession(p.server, data);
});
ipcMain.handle("account-me", async () => {
  const data = await accountApiCall("GET", "/api/account/me");
  const store = loadStore();
  const subInfo = accountJsonToSubInfo(data && data.account);
  if (store.auth && data && data.account) {
    store.auth.name = String(data.account.name || store.auth.name || "");
    store.auth.email = String(data.account.email || "");
    if (data.subUrl) store.auth.mobileSubUrl = String(data.subUrl);
    if (subInfo) {
      store.subInfo = subInfo;
      if (subInfo.mirrors && subInfo.mirrors.length) store.mirrors = subInfo.mirrors;
    }
    saveStore(store);
  }
  return {
    auth: publicAuth(store.auth),
    subInfo: subInfo || store.subInfo,
    sessions: Array.isArray(data && data.sessions) ? data.sessions : [],
  };
});
ipcMain.handle("account-logout", async () => {
  try { await accountApiCall("POST", "/api/account/logout", {}); } catch { /* ok */ }
  const store = loadStore();
  if (activeId && store.profiles.some((p) => p.id === activeId && p.source === "remote")) {
    await stopCore();
  }
  store.auth = null;
  if (!store.subscription) {
    store.subInfo = null;
    store.remoteAt = null;
    store.profiles = store.profiles.filter((p) => p.source === "local");
  }
  saveStore(store);
  scheduleSubRefresh();
  scheduleMetaRefresh();
  send("status", statusPayload());
  return { profiles: store.profiles, auth: null, subInfo: store.subInfo };
});
ipcMain.handle("account-logout-others", async () => {
  const data = await accountApiCall("POST", "/api/account/logout-all", { keepCurrent: true });
  return { sessions: Array.isArray(data && data.sessions) ? data.sessions : [] };
});
ipcMain.handle("account-revoke-session", async (_e, sessionId) => {
  const sid = String(sessionId || "").replace(/[^A-Za-z0-9_-]/g, "");
  if (!sid) throw new Error("Geçersiz oturum kimliği.");
  const data = await accountApiCall("DELETE", `/api/account/sessions/${sid}`);
  return { sessions: Array.isArray(data && data.sessions) ? data.sessions : [] };
});
ipcMain.handle("account-change-password", async (_e, payload) => {
  const p = payload && typeof payload === "object" ? payload : {};
  const data = await accountApiCall("POST", "/api/account/password", {
    currentPassword: p.currentPassword,
    newPassword: p.newPassword,
    revokeOthers: p.revokeOthers !== false,
  }, { ignorePassword401: true });
  return { sessions: Array.isArray(data && data.sessions) ? data.sessions : [] };
});
ipcMain.handle("account-rotate-mobile", async () => {
  const data = await accountApiCall("POST", "/api/account/rotate-mobile-token", {});
  const subUrl = String((data && data.subUrl) || "").trim();
  if (subUrl) {
    const store = loadStore();
    if (store.auth) {
      store.auth.mobileSubUrl = subUrl;
      saveStore(store);
    }
  }
  return { subUrl };
});
ipcMain.handle("account-set-warp", async (_e, enabled) => {
  const data = await accountApiCall("POST", "/api/account/warp", { enabled: Boolean(enabled) });
  const store = loadStore();
  const subInfo = accountJsonToSubInfo(data && data.account);
  if (store.auth && subInfo) {
    store.subInfo = subInfo;
    if (subInfo.mirrors && subInfo.mirrors.length) store.mirrors = subInfo.mirrors;
    saveStore(store);
  }
  return {
    auth: publicAuth(store.auth),
    subInfo: subInfo || store.subInfo,
    sessions: Array.isArray(data && data.sessions) ? data.sessions : [],
  };
});

const RELEASES_API_URL = "https://api.github.com/repos/MuhammeDTayyiP0/aether-client/releases/latest";
const RELEASES_PAGE_URL = "https://github.com/MuhammeDTayyiP0/aether-client/releases/latest";

function parseSemverTuple(ver) {
  const clean = String(ver || "").trim().replace(/^[vV]/, "").split(/[-+]/)[0];
  if (!clean) return null;
  const parts = clean.split(".").map((n) => Number(n));
  if (parts.some((n) => !Number.isInteger(n) || n < 0)) return null;
  return [parts[0] || 0, parts[1] || 0, parts[2] || 0];
}
function isNewerSemver(current, latest) {
  const a = parseSemverTuple(current);
  const b = parseSemverTuple(latest);
  if (!a || !b) return false;
  for (let i = 0; i < 3; i += 1) {
    if (b[i] > a[i]) return true;
    if (b[i] < a[i]) return false;
  }
  return false;
}

async function checkForUpdateElectron() {
  const current = app.getVersion();
  const res = await fetchText(RELEASES_API_URL, 10000, 0, {
    extraHeaders: { Accept: "application/vnd.github+json", "User-Agent": "Aether-VPN-Client" },
    allowStatus: true,
    skipNetworkRecord: true,
  });
  if (res.statusCode === 403) {
    throw new Error("GitHub API hız sınırı aşıldı — birazdan tekrar deneyin");
  }
  if (res.statusCode !== 200) {
    throw new Error(`GitHub yanıt hatası (HTTP ${res.statusCode})`);
  }
  const json = JSON.parse(res.body || "{}");
  const tag = String(json.tag_name || "").trim();
  if (!tag) throw new Error("Yayınlanmış sürüm bulunamadı");
  const latest = tag.replace(/^[vV]/, "");
  const releaseUrl = String(json.html_url || RELEASES_PAGE_URL).trim();
  const notes = String(json.body || "").replace(/\r\n/g, "\n").trim().slice(0, 420);
  const assets = Array.isArray(json.assets) ? json.assets : [];
  const wantExt = process.platform === "win32" ? ".exe" : (process.platform === "darwin" ? ".dmg" : ".AppImage");
  const asset = assets.find((a) => String(a && a.name || "").endsWith(wantExt)) || assets[0] || null;
  const update = isNewerSemver(current, latest)
    ? {
        current,
        latest,
        tag,
        releaseUrl,
        notes,
        assetName: asset ? String(asset.name || "") : "",
        downloadUrl: asset ? String(asset.browser_download_url || "") : "",
      }
    : null;
  return { current, update, releaseUrl };
}

ipcMain.handle("check-update", async () => {
  try {
    const r = await checkForUpdateElectron();
    return { ok: true, ...r };
  } catch (e) {
    return { ok: false, current: app.getVersion(), update: null, releaseUrl: RELEASES_PAGE_URL, error: e.message || String(e) };
  }
});

ipcMain.handle("open-release-page", (_e, url) => {
  const target = String(url || RELEASES_PAGE_URL).trim();
  if (/^https:\/\/(github\.com|objects\.githubusercontent\.com|release-assets\.githubusercontent\.com)\//i.test(target)) {
    shell.openExternal(target);
    return true;
  }
  shell.openExternal(RELEASES_PAGE_URL);
  return true;
});

ipcMain.handle("copy", (_e, text) => {
  clipboard.writeText(String(text || ""));
  return true;
});

ipcMain.handle("copy-logs", () => {
  const store = loadStore();
  const header = [
    `Aether v${app.getVersion()} (${process.platform} / ${detectDesktopEnv()})`,
    `Mode: ${tunActive ? "TUN" : "Proxy"} | Running: ${Boolean(child)} | ExitIP: ${lastExitIp || "-"} | PasswordlessTUN: ${isElevated()}`,
    `Network: ${store.network ? (store.network.mitm ? `MITM (${store.network.issuer || "?"})` : "Normal") : "Unknown"}`,
    "---",
  ].join("\n");
  const full = `${header}\n${logRing.join("\n") || "(henüz kayıt yok)"}`;
  clipboard.writeText(full);
  return { count: logRing.length };
});

ipcMain.handle("install-tun-service", async () => {
  return installLinuxPasswordlessTun();
});

ipcMain.handle("relaunch-admin", async () => {
  if (process.platform !== "win32" || isElevated()) return false;
  const prevStore = loadStore();
  const prevTunMode = Boolean(prevStore.tunMode);
  await stopCore();
  prevStore.tunMode = true;
  saveStore(prevStore);
  const userDataDir = app.getPath("userData");
  const forwarded = process.argv
    .slice(1)
    .filter((a) => !a.startsWith("--aether-data-dir=") && a !== "--aether-auto-connect");
  forwarded.push(`--aether-data-dir=${userDataDir}`, "--aether-auto-connect");
  // Pass dynamic paths/args via env vars to prevent PowerShell Unicode quote injection
  const ps = "$a = ConvertFrom-Json $env:AETHER_RELAUNCH_ARGS; Start-Process -FilePath $env:AETHER_RELAUNCH_EXE -WorkingDirectory $env:AETHER_RELAUNCH_WD -Verb RunAs -ArgumentList $a";
  app.releaseSingleInstanceLock();
  try {
    execFileSync("powershell.exe", ["-NoProfile", "-NonInteractive", "-Command", ps], {
      windowsHide: true,
      timeout: 60000,
      env: {
        ...process.env,
        AETHER_RELAUNCH_EXE: process.execPath,
        AETHER_RELAUNCH_WD: path.dirname(process.execPath),
        AETHER_RELAUNCH_ARGS: JSON.stringify(forwarded),
      },
    });
  } catch {
    const s = loadStore();
    s.tunMode = prevTunMode;
    saveStore(s);
    app.requestSingleInstanceLock();
    return false;
  }
  shutdownAllSync();
  app.quit();
  return true;
});
