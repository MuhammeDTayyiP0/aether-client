"use strict";

const MOOD_COLORS = {
  sage:    { c1: "#5eead4", c2: "#fbbf24", c3: "#86efac", light: "#0d9488" },
  apricot: { c1: "#fb923c", c2: "#f472b6", c3: "#fde68a", light: "#d95d24" },
  pearl:   { c1: "#7dd3fc", c2: "#c4b5fd", c3: "#99f6e4", light: "#0284c7" },
  rose:    { c1: "#fda4af", c2: "#f5c28b", c3: "#d8b4fe", light: "#be123c" },
};

const PROTO_ORDER = ["auto", "xh", "direct", "upg", "ws", "grpc"];
const PROTO_SHIFTS = { auto: 0, xh: 18, direct: 42, upg: -16, ws: -32, grpc: 55 };

const CLOSE_SVG = '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true"><line x1="4" y1="4" x2="12" y2="12"/><line x1="12" y1="4" x2="4" y2="12"/></svg>';

const copy = {
  tr: {
    go: "Bağlan",
    busy: "Bağlanıyor…",
    up: "Bağlandı",
    touchConnect: "Bağlanmak için dokun",
    touchStop: "Kesmek için dokun",
    touchCancel: "İptal için dokun",
    pick: "Düğüm seçilmedi",
    nodesPill: "Düğümler",
    drawerTitle: "Düğümler & Abonelik",
    refreshTip: "Aboneliği yenile",
    addTip: "Abonelik veya link ekle",
    themeTip: "Tema değiştir",
    langTip: "Dili değiştir",
    closeTip: "Kapat",
    ipCopyTip: "IP adresini kopyala",
    copied: "✓ Kopyalandı",
    importLabel: "Abonelik kodu veya profil linki",
    importPlaceholder: "Abonelik kodu, https://…/sub/… veya vless:// / trojan:// / vmess:// linkleri",
    importAction: "İçe Aktar",
    cancelBtn: "İptal",
    clearSub: "Aboneliği Kaldır",
    clearSubConfirm: "Kayıtlı abonelik ve sunucudan gelen düğümler kaldırılsın mı?",
    empty: "Henüz düğüm yok. Başlamak için abonelik kodunuzu veya profil linkinizi ekleyin.",
    emptyCta: "Abonelik Kodu Gir",
    needSub: "Önce abonelik kodunuzu ekleyin (yöneticiden alınır).",
    noSubYet: "Abonelik eklenmedi",
    noNode: "Önce listeden bir düğüm seçin.",
    noCore: "Çekirdek bulunamadı. GitHub Release paketini kullanın.",
    fetching: "güncelleniyor…",
    unlimited: "Sınırsız",
    noExpiry: "Süresiz",
    expired: "Süresi doldu",
    tunBtn: "Tam VPN (TUN)",
    proxyBtn: "Sistem Proxy",
    setupTun: "Şifresiz TUN Kur (1 kez)",
    setupTunBusy: "Yetkilendiriliyor…",
    switchTun: "Tam VPN'e (TUN) Geç",
    browser: "↗ İzole Tarayıcıyı Aç",
    elevate: "Yönetici Olarak Yeniden Başlat",
    logsBtn: "Log Kopyala",
    logsCopied: "✓ Kopyalandı",
    removeNode: "Düğümü kaldır",
    downLabel: "İNDİRME ↓",
    upLabel: "YÜKLEME ↑",
    sessionPrefix: "Oturum",
    standby: "Beklemede",
    mitmTitle: "MEB / SSL Denetimi Tespit Edildi",
    mitmDetails: "Detay",
    mitmHide: "Gizle",
    copyPins: "Pin Kopyala",
    switchXh: "XHTTP Seç",
    privacy: {
      e2e: "Uçtan Uca Şifreli",
      e2eMitm: "MEB Ağı · İç Şifreleme Aktif",
      mitmWarn: "SSL Denetimi · XHTTP Önerilir",
      direct: "Direkt IP · Reality",
      tls: "TLS Korumalı",
      ready: "Bağlanmaya hazır",
    },
    mitm: (issuer, encrypted, hasPins) => {
      const base = encrypted
        ? `Bu ağ HTTPS trafiğini denetliyor (${issuer || "bilinmiyor"}). Seçili hat iç şifreleme kullandığı için hedef siteler ve trafik gizli kalır.`
        : `Bu ağ HTTPS trafiğini denetliyor (${issuer || "bilinmiyor"}). Tam gizlilik için XHTTP (Şifreli) veya VMess seçin.`;
      return hasPins ? `${base} Telefonlarda v2rayNG için parmak izini panele girin:` : base;
    },
    protoShort: { auto: "Otomatik", xh: "XHTTP", direct: "Reality", upg: "Upgrade", ws: "WS", grpc: "gRPC" },
    protoTag:   { auto: "Akıllı", xh: "MEB", direct: "Maks. Hız", upg: "CDN", ws: "0-RTT", grpc: "H2" },
    protoDesc: {
      auto: "Seçili hattan başlar, gerekirse otomatik yedek dener",
      xh: "ML-KEM-768 iç şifreleme · Okul SSL denetimini aşar",
      direct: "Cloudflare'i atlayıp doğrudan VPS'e bağlanır",
      upg: "Düşük gecikmeli Cloudflare TCP tüneli",
      ws: "0-RTT erken verili evrensel yedek hat",
      grpc: "Çoklu akışlı HTTP/2 tüneli",
    },
    nodeTag: { meb: "MEB", direct: "Direkt", enc: "Şifreli" },
  },
  en: {
    go: "Connect",
    busy: "Connecting…",
    up: "Connected",
    touchConnect: "Tap to connect",
    touchStop: "Tap to disconnect",
    touchCancel: "Tap to cancel",
    pick: "No node selected",
    nodesPill: "Nodes",
    drawerTitle: "Nodes & Subscription",
    refreshTip: "Refresh subscription",
    addTip: "Add subscription or link",
    themeTip: "Switch theme",
    langTip: "Switch language",
    closeTip: "Dismiss",
    ipCopyTip: "Copy exit IP",
    copied: "✓ Copied",
    importLabel: "Subscription code or profile links",
    importPlaceholder: "Subscription code, https://…/sub/… or vless:// / trojan:// / vmess:// links",
    importAction: "Import",
    cancelBtn: "Cancel",
    clearSub: "Unlink Subscription",
    clearSubConfirm: "Remove saved subscription and its remote nodes?",
    empty: "No nodes yet. Add your subscription code or profile link to begin.",
    emptyCta: "Enter Subscription Code",
    needSub: "Add your subscription code first (provided by admin).",
    noSubYet: "No subscription linked",
    noNode: "Select a node first.",
    noCore: "Core binary not found. Use the GitHub Release build.",
    fetching: "updating…",
    unlimited: "Unlimited",
    noExpiry: "No expiry",
    expired: "Expired",
    tunBtn: "Full VPN (TUN)",
    proxyBtn: "System Proxy",
    setupTun: "Enable Passwordless TUN",
    setupTunBusy: "Authorizing…",
    switchTun: "Switch to Full VPN (TUN)",
    browser: "↗ Open Isolated Browser",
    elevate: "Restart as Administrator",
    logsBtn: "Copy Logs",
    logsCopied: "✓ Copied",
    removeNode: "Remove node",
    downLabel: "DOWNLOAD ↓",
    upLabel: "UPLOAD ↑",
    sessionPrefix: "Session",
    standby: "Standby",
    mitmTitle: "SSL Inspection Detected",
    mitmDetails: "Details",
    mitmHide: "Hide",
    copyPins: "Copy Pin",
    switchXh: "Use XHTTP",
    privacy: {
      e2e: "End-to-End Encrypted",
      e2eMitm: "SSL Inspected · Inner E2E Active",
      mitmWarn: "SSL Inspected · Use XHTTP",
      direct: "Direct IP · Reality",
      tls: "TLS Protected",
      ready: "Ready to connect",
    },
    mitm: (issuer, encrypted, hasPins) => {
      const base = encrypted
        ? `This network inspects HTTPS (${issuer || "unknown"}). Inner encryption hides targets and traffic from the network.`
        : `This network inspects HTTPS (${issuer || "unknown"}). Switch to XHTTP (Encrypted) or VMess for full privacy.`;
      return hasPins ? `${base} For v2rayNG on phones, enter this fingerprint in the panel:` : base;
    },
    protoShort: { auto: "Auto", xh: "XHTTP", direct: "Reality", upg: "Upgrade", ws: "WS", grpc: "gRPC" },
    protoTag:   { auto: "Smart", xh: "MEB", direct: "Fastest", upg: "CDN", ws: "0-RTT", grpc: "H2" },
    protoDesc: {
      auto: "Starts with selected node and auto-falls back if blocked",
      xh: "ML-KEM-768 inner encryption · bypasses SSL inspection",
      direct: "Bypasses Cloudflare for direct VPS Reality speed",
      upg: "Low-latency Cloudflare TCP tunnel",
      ws: "Universal fallback with 0-RTT early data",
      grpc: "Multiplexed HTTP/2 stream tunnel",
    },
    nodeTag: { meb: "MEB", direct: "Direct", enc: "Encrypted" },
  },
};

let locale = "tr";
let theme = "dark";
let mood = "sage";
let profiles = [];
let selected = null;
let activeId = null;
let running = false;
let busy = false;
let exitIp = "";
let latencyMs = 0;
let connectedAt = 0;
let tunMode = false;
let tunArmed = false;
let tunPasswordless = false;
let canInstallTunService = false;
let selectedProto = "auto";
let network = null;
let systemProxy = null;
let subscription = "";
let subInfo = null;
let remoteAt = null;
let connectingNote = "";
let mitmExpanded = false;
let drawerOpen = false;
let ipCopied = false;
let toggleSeq = 0;

// Live traffic telemetry state
let downBps = 0;
let upBps = 0;
let totalDown = 0;
let totalUp = 0;
const HIST_LEN = 36;
const histDown = new Array(HIST_LEN).fill(0);
const histUp = new Array(HIST_LEN).fill(0);

// Canvas interaction state
let targetMouseX = 0.5;
let targetMouseY = 0.44;
let mouseX = 0.5;
let mouseY = 0.44;
const MOTES = Array.from({ length: 24 }, (_, idx) => ({
  x: Math.random(),
  y: Math.random(),
  r: 0.9 + Math.random() * 1.5,
  vx: (Math.random() - 0.5) * 0.00032,
  vy: -0.00015 - Math.random() * 0.0003,
  bright: idx % 2 === 0,
}));

const _elCache = Object.create(null);
const $ = (id) => _elCache[id] || (_elCache[id] = document.getElementById(id));
const L = () => copy[locale];
const moodDots = Array.from(document.querySelectorAll("#moodPicker .mood-dot"));
const protoBtns = Array.from(document.querySelectorAll("#protoRibbon .proto-btn"));
let lastPaintedLocale = "";
let lastNodesSig = "";
let chartDirty = true;
let chartCtx = null;
let chartW = 0;
let chartH = 0;
let chartDpr = 1;
let silkW = 0;
let silkH = 0;
let rootRect = { left: 0, top: 0, width: 880, height: 620 };

function selectedProfile() {
  return profiles.find((p) => p.id === selected) || profiles[0] || null;
}

function activeProfile() {
  return (activeId && profiles.find((p) => p.id === activeId)) || selectedProfile();
}

function fmtSpeed(bps) {
  const v = Math.max(0, Number(bps) || 0);
  if (!running || v === 0) return "0.0 Mbps";
  const mbps = (v * 8) / 1000000;
  if (mbps < 0.1) return `${Math.max(1, Math.round(v / 1024))} KB/s`;
  return mbps >= 100 ? `${mbps.toFixed(0)} Mbps` : `${mbps.toFixed(1)} Mbps`;
}

function fmtSessionBytes(bytes) {
  const v = Math.max(0, Number(bytes) || 0);
  if (v < 1024 * 1024) return `${Math.round(v / 1024)} KB`;
  const mb = v / (1024 * 1024);
  if (mb < 1024) return `${mb >= 100 ? mb.toFixed(0) : mb.toFixed(1)} MB`;
  return `${(mb / 1024).toFixed(2)} GB`;
}

function fmtQuotaBytes(n) {
  const v = Math.max(0, Number(n) || 0);
  const GB = 1024 * 1024 * 1024;
  if (v === 0) return "0 GB";
  const gb = v / GB;
  if (gb < 0.01) return `${(v / (1024 * 1024)).toFixed(1)} MB`;
  return gb >= 100 ? `${gb.toFixed(0)} GB` : `${gb.toFixed(1)} GB`;
}

function fmtDuration(startMs) {
  if (!running || !startMs) return "00:00:00";
  const sec = Math.max(0, Math.floor((Date.now() - startMs) / 1000));
  const h = String(Math.floor(sec / 3600)).padStart(2, "0");
  const m = String(Math.floor((sec % 3600) / 60)).padStart(2, "0");
  const s = String(sec % 60).padStart(2, "0");
  return `${h}:${m}:${s}`;
}

function formatSyncTime(iso) {
  if (!iso) return "";
  try {
    return new Date(iso).toLocaleTimeString(locale === "en" ? "en-GB" : "tr-TR", { hour: "2-digit", minute: "2-digit" });
  } catch {
    return "";
  }
}

function resetTraffic() {
  downBps = 0;
  upBps = 0;
  totalDown = 0;
  totalUp = 0;
  histDown.fill(0);
  histUp.fill(0);
  chartDirty = true;
  paintTrafficNumbers();
}

function paintTrafficNumbers() {
  const T = L();
  $("downSpeed").textContent = fmtSpeed(downBps);
  $("upSpeed").textContent = fmtSpeed(upBps);
  $("downSession").textContent = running ? `${T.sessionPrefix}: ${fmtSessionBytes(totalDown)}` : T.standby;
  $("upSession").textContent = running ? `${T.sessionPrefix}: ${fmtSessionBytes(totalUp)}` : "—";
  $("sessionTimer").textContent = fmtDuration(connectedAt);
}

function setDrawerOpen(open, focusImport = false) {
  drawerOpen = Boolean(open);
  $("solsticeRoot").classList.toggle("drawer-open", drawerOpen);
  $("drawerBackdrop").setAttribute("aria-hidden", String(!drawerOpen));
  if (drawerOpen && focusImport) setImportOpen(true);
}

function setImportOpen(open) {
  const show = Boolean(open);
  $("manual").hidden = !show;
  $("manualToggle").setAttribute("aria-expanded", String(show));
  if (show) $("paste").focus();
}

function nodeTagInfo(n, T) {
  const net = (n.meta && n.meta.net) || "";
  const enc = Boolean(n.meta && n.meta.encrypted);
  if (net === "xhttp" && enc) return { text: T.nodeTag.meb, accent: true };
  if (net === "reality") return { text: T.nodeTag.direct, accent: true };
  if (enc) return { text: T.nodeTag.enc, accent: true };
  const map = { xhttp: "XHTTP", httpupgrade: "UPG", ws: "WS", grpc: "gRPC" };
  return { text: map[net] || net.toUpperCase() || "TCP", accent: false };
}

function renderQuota(T) {
  const pill = $("quotaPill");
  const card = $("subQuotaBar");
  if (!subscription || !subInfo) {
    pill.hidden = true;
    card.hidden = true;
    return;
  }
  const used = (subInfo.upload || 0) + (subInfo.download || 0);
  const total = subInfo.total || 0;
  const pct = total > 0 ? Math.min(100, Math.round((used / total) * 100)) : 0;
  const quotaStr = total > 0 ? `${fmtQuotaBytes(used)} / ${fmtQuotaBytes(total)}` : `${fmtQuotaBytes(used)} / ${T.unlimited}`;
  let expStr = T.noExpiry;
  if (subInfo.expire > 0) {
    const ms = subInfo.expire * 1000;
    const days = Math.ceil((ms - Date.now()) / 86400000);
    expStr = days < 0 ? T.expired : new Date(ms).toLocaleDateString(locale === "en" ? "en-GB" : "tr-TR");
  }
  $("quotaPillText").textContent = quotaStr;
  $("quotaPillExpire").textContent = expStr;
  $("quotaMiniTrack").hidden = total <= 0;
  $("quotaMiniFill").style.width = `${pct}%`;
  pill.hidden = false;

  $("subQuotaText").textContent = quotaStr;
  $("subExpireText").textContent = expStr;
  $("subQuotaTrack").hidden = total <= 0;
  const fill = $("subQuotaFill");
  fill.style.width = `${pct}%`;
  fill.className = `sub-quota-fill${pct >= 90 ? " danger" : pct >= 75 ? " warn" : ""}`;
  card.hidden = false;
}

function paint() {
  const T = L();
  const p = activeProfile();
  const state = busy ? "busy" : (running ? "up" : "down");

  document.documentElement.lang = locale;
  document.documentElement.dataset.theme = theme;
  document.documentElement.dataset.mood = mood;
  $("solsticeRoot").dataset.state = state;

  // Mood active dot (cached NodeList)
  for (let i = 0; i < moodDots.length; i += 1) {
    moodDots[i].classList.toggle("active", moodDots[i].dataset.mood === mood);
  }

  // Static locale labels & tooltips — only write DOM when locale changes!
  if (locale !== lastPaintedLocale) {
    lastPaintedLocale = locale;
    $("themeToggle").title = T.themeTip;
    $("themeToggle").setAttribute("aria-label", T.themeTip);
    $("nodesPillLabel").textContent = T.nodesPill;
    $("drawerTitle").textContent = T.drawerTitle;
    $("reload").title = T.refreshTip;
    $("manualToggle").title = T.addTip;
    $("closeDrawerBtn").title = T.closeTip;
    $("errClose").title = T.closeTip;
    $("ipBadge").title = T.ipCopyTip;
    $("lang").textContent = locale.toUpperCase();
    $("lang").title = T.langTip;
    $("importLabel").textContent = T.importLabel;
    $("paste").placeholder = T.importPlaceholder;
    $("cancelImport").textContent = T.cancelBtn;
    $("add").textContent = T.importAction;
    $("clearSubBtn").textContent = T.clearSub;
    $("elevateBtn").textContent = T.elevate;
    $("copyLogsText").textContent = T.logsBtn;
    $("downLabel").textContent = T.downLabel;
    $("upLabel").textContent = T.upLabel;
    $("modeTun").textContent = T.tunBtn;
    $("modeProxy").textContent = T.proxyBtn;
    $("setupTunText").textContent = T.setupTun;
    $("launchBrowserText").textContent = T.browser;
    $("emptyHeroCta").textContent = T.emptyCta;
    const protoIds = {
      auto: ["pNameAuto", "pTagAuto"],
      xh: ["pNameXh", "pTagXh"],
      direct: ["pNameDirect", "pTagDirect"],
      upg: ["pNameUpg", "pTagUpg"],
      ws: ["pNameWs", "pTagWs"],
      grpc: ["pNameGrpc", "pTagGrpc"],
    };
    for (let i = 0; i < PROTO_ORDER.length; i += 1) {
      const id = PROTO_ORDER[i];
      $(protoIds[id][0]).textContent = T.protoShort[id];
      $(protoIds[id][1]).textContent = T.protoTag[id];
    }
  }
  $("serverCount").textContent = String(profiles.length);
  $("clearSubBtn").hidden = !subscription;

  // Encryption / MITM Context Capsule
  const mitm = Boolean(network && network.mitm);
  const isEnc = Boolean(p && p.meta && p.meta.encrypted);
  const isReal = Boolean(p && p.meta && p.meta.net === "reality");
  let privText = T.privacy.ready;
  let privTone = "neutral";
  if (busy) {
    privText = connectingNote || T.busy;
  } else if (mitm) {
    privText = isEnc ? T.privacy.e2eMitm : T.privacy.mitmWarn;
    privTone = isEnc ? "safe" : "warn";
  } else if (running) {
    privText = isReal ? T.privacy.direct : (isEnc ? T.privacy.e2e : T.privacy.tls);
    privTone = "safe";
  }
  $("privacyBadge").dataset.tone = privTone;
  $("privacyText").textContent = privText;
  $("timerSep").hidden = !running;
  $("sessionTimer").hidden = !running;
  $("netNoticeToggle").hidden = !mitm;
  if (mitm) {
    $("netNoticeToggle").textContent = mitmExpanded ? T.mitmHide : T.mitmDetails;
    $("netNoticeToggle").setAttribute("aria-expanded", String(mitmExpanded));
  }

  // Expandable MITM details panel
  const notice = $("netNotice");
  const pins = (network && network.pins) || [];
  notice.hidden = !(mitm && mitmExpanded);
  if (mitm) {
    notice.classList.toggle("safe", isEnc);
    $("mitmTitle").textContent = T.mitmTitle;
    $("mitmIssuer").textContent = network.issuer ? `· ${network.issuer}` : "";
    $("netNoticeText").textContent = T.mitm(network.issuer, isEnc, pins.length > 0);
    $("netPins").textContent = pins.join("\n");
    $("netPins").hidden = !pins.length;
    $("copyPins").hidden = !pins.length;
    $("copyPins").textContent = T.copyPins;
    $("switchXhBtn").hidden = isEnc || !profiles.some((x) => x.meta && x.meta.net === "xhttp");
    $("switchXhBtn").textContent = T.switchXh;
  }

  // Living Organic Pebble & Hero
  $("statusWord").textContent = busy ? T.busy : (running ? T.up : T.go);
  $("pebbleSub").textContent = busy ? T.touchCancel : (running ? T.touchStop : T.touchConnect);
  $("activeNode").textContent = p ? p.name : T.pick;

  const showLiveMeta = running && Boolean(exitIp);
  $("ipBadge").hidden = !showLiveMeta;
  if (showLiveMeta) $("ipValue").textContent = ipCopied ? T.copied : exitIp;
  $("pingBadge").hidden = !(running && latencyMs > 0);
  if (running && latencyMs > 0) $("pingValue").textContent = `${latencyMs} ms`;
  $("heroHint").hidden = showLiveMeta || !profiles.length;
  $("heroHint").textContent = busy ? (connectingNote || T.busy) : (T.protoDesc[selectedProto] || "");
  $("emptyHeroCta").hidden = profiles.length > 0;

  paintTrafficNumbers();

  // Liquid Spring-Sliding 6-Protocol Ribbon (cached NodeList)
  const pIdx = Math.max(0, PROTO_ORDER.indexOf(selectedProto));
  $("protoSlider").style.transform = `translate3d(${pIdx * 100}%, 0, 0)`;
  for (let i = 0; i < protoBtns.length; i += 1) {
    const btn = protoBtns[i];
    const act = btn.dataset.proto === selectedProto;
    btn.classList.toggle("active", act);
    btn.setAttribute("aria-checked", String(act));
  }

  // Tunnel Mode Switch + Contextual Assistant Buttons
  $("modeSwitch").dataset.active = tunMode ? "tun" : "proxy";
  $("modeTun").classList.toggle("on", tunMode);
  $("modeProxy").classList.toggle("on", !tunMode);
  $("modeTun").setAttribute("aria-pressed", String(tunMode));
  $("modeProxy").setAttribute("aria-pressed", String(!tunMode));

  const showInstall = canInstallTunService && !tunPasswordless;
  const showProxyBrowser = !tunMode && (running || Boolean(systemProxy && !systemProxy.supported));
  const setupBtn = $("setupTunBtn");
  setupBtn.hidden = !showInstall;
  setupBtn.disabled = busy;

  const browserBtn = $("launchBrowserBtn");
  browserBtn.hidden = !showProxyBrowser;

  // Subscription & Quota
  $("fetchHint").textContent = subscription || T.noSubYet;
  const syncT = formatSyncTime(remoteAt);
  $("remoteTime").textContent = subscription && syncT ? `· ${syncT}` : "";
  renderQuota(T);
  chartDirty = true;

  // Nodes List inside Drawer (memoized + DocumentFragment — zero DOM rebuild on unchanged state)
  const selId = selected || (p && p.id) || "";
  const sig = `${locale}|${running ? 1 : 0}|${activeId || ""}|${selId}|${profiles.map((x) => `${x.id}:${x.name}:${x.source}`).join(",")}`;
  if (sig === lastNodesSig) return;
  lastNodesSig = sig;

  const ul = $("nodes");
  if (!profiles.length) {
    ul.innerHTML = "";
    const empty = document.createElement("div");
    empty.className = "empty-state";
    empty.innerHTML = `<p>${T.empty}</p><button type="button" class="btn-accent-sm" id="emptyDrawerCta">${T.emptyCta}</button>`;
    empty.querySelector("#emptyDrawerCta").addEventListener("click", () => setImportOpen(true));
    ul.appendChild(empty);
    return;
  }

  const frag = document.createDocumentFragment();
  profiles.forEach((n) => {
    const li = document.createElement("li");
    li.className = "node-row";
    if (n.id === selId) li.classList.add("selected");
    if (running && n.id === activeId) li.classList.add("connected");

    const tag = nodeTagInfo(n, T);
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "node-main";
    btn.innerHTML = `
      <span class="node-left">
        <span class="node-dot" aria-hidden="true"></span>
        <span class="node-copy">
          <span class="node-name"></span>
          <span class="node-sub"></span>
        </span>
      </span>
      <span class="node-tag${tag.accent ? " accent" : ""}"></span>`;
    btn.querySelector(".node-name").textContent = n.name;
    btn.querySelector(".node-sub").textContent = `${(n.meta && n.meta.proto) || ""} · ${n.domain}`;
    btn.querySelector(".node-tag").textContent = tag.text;

    btn.addEventListener("click", async () => {
      if (busy) return;
      selected = n.id;
      window.aether.setSelection(selected, selectedProto);
      setDrawerOpen(false);
      paint();
      if (running && n.id !== activeId) {
        await connectNow(n.id, selectedProto);
      }
    });
    li.appendChild(btn);

    if (n.source === "local") {
      const del = document.createElement("button");
      del.type = "button";
      del.className = "node-delete";
      del.title = T.removeNode;
      del.setAttribute("aria-label", T.removeNode);
      del.innerHTML = CLOSE_SVG;
      del.addEventListener("click", async (ev) => {
        ev.stopPropagation();
        profiles = await window.aether.removeProfile(n.id);
        if (selected === n.id) selected = profiles[0] ? profiles[0].id : null;
        window.aether.setSelection(selected, selectedProto);
        paint();
      });
      li.appendChild(del);
    }

    frag.appendChild(li);
  });
  ul.replaceChildren(frag);
}

function showErr(msg) {
  const raw = String(msg || "");
  const needAdmin = raw.includes("NEED_ADMIN:");
  const text = raw.replace(/^Error invoking remote method '[^']+': (Error: )?/, "").replace("NEED_ADMIN:", "");
  $("errBox").hidden = !text;
  $("err").textContent = text;
  $("elevateBtn").hidden = !(needAdmin && document.documentElement.dataset.os === "win32");
}

function applyState(s) {
  if (!s) return;
  const wasRunning = running;
  running = Boolean(s.running);
  activeId = s.activeId || null;
  exitIp = s.exitIp || "";
  latencyMs = s.latencyMs || 0;
  if (s.connectedAt !== undefined) connectedAt = s.connectedAt || 0;
  if (typeof s.tunMode !== "undefined") tunMode = Boolean(s.tunMode);
  if (typeof s.tunArmed !== "undefined") tunArmed = Boolean(s.tunArmed);
  if (typeof s.tunPasswordless !== "undefined") tunPasswordless = Boolean(s.tunPasswordless);
  if (typeof s.canInstallTunService !== "undefined") canInstallTunService = Boolean(s.canInstallTunService);
  if (s.network !== undefined) network = s.network;
  if (s.systemProxy !== undefined) systemProxy = s.systemProxy;
  if (s.subscription !== undefined) subscription = s.subscription;
  if (s.subInfo !== undefined) subInfo = s.subInfo;
  if (s.remoteAt !== undefined) remoteAt = s.remoteAt;
  if (s.connectingNote !== undefined) connectingNote = s.connectingNote || "";
  if (s.activeId) selected = s.activeId;
  if (wasRunning && !running) resetTraffic();
}

async function refresh() {
  const s = await window.aether.state();
  locale = s.locale || locale;
  theme = s.theme || theme;
  mood = s.mood || mood;
  profiles = s.profiles || [];
  if (s.selectedId && profiles.some((p) => p.id === s.selectedId)) selected = s.selectedId;
  if (s.selectedProto) selectedProto = s.selectedProto;
  applyState(s);
  if (s.platform) document.documentElement.dataset.os = s.platform;
  $("versionTag").textContent = s.version ? `v${s.version}` : "";
  if (!selected && profiles[0]) selected = profiles[0].id;
  if (!s.coreOk) showErr(L().noCore);
  paint();
}

async function connectNow(targetId, proto) {
  const mySeq = ++toggleSeq;
  showErr(null);
  connectingNote = "";
  busy = true;
  paint();
  let hadErr = false;
  try {
    const res = await window.aether.connect(targetId, proto);
    if (mySeq !== toggleSeq) return;
    applyState(res);
  } catch (e) {
    if (mySeq !== toggleSeq) return;
    hadErr = true;
    if (!String(e.message || "").includes("iptal edildi")) showErr(e.message || String(e));
    running = false;
  } finally {
    if (mySeq !== toggleSeq) return;
    busy = false;
    connectingNote = "";
    if (hadErr) {
      try {
        const s = await window.aether.state();
        if (mySeq !== toggleSeq) return;
        applyState(s);
      } catch { /* yoksay */ }
    }
    paint();
  }
}

async function toggle() {
  showErr(null);
  if (busy || running) {
    toggleSeq += 1;
    busy = false;
    connectingNote = "";
    paint();
    try { applyState(await window.aether.disconnect()); } catch { /* kapali */ }
    running = false;
    resetTraffic();
    paint();
    return;
  }
  const p = selectedProfile();
  if (!p) {
    setDrawerOpen(true, true);
    return showErr(L().noNode);
  }
  await connectNow(p.id, selectedProto);
}

async function setTun(on) {
  if (busy) return;
  const want = Boolean(on);
  if (want === tunMode && (!running || want === tunArmed)) return;
  const mySeq = ++toggleSeq;
  showErr(null);
  if (running) {
    busy = true;
    paint();
  }
  try {
    const res = await window.aether.setTun(want);
    if (mySeq !== toggleSeq) return;
    applyState(res);
  } catch (e) {
    if (mySeq !== toggleSeq) return;
    showErr(e.message || String(e));
    const s = await window.aether.state();
    applyState(s);
  } finally {
    if (mySeq === toggleSeq) {
      busy = false;
      paint();
    }
  }
}

async function submitImport() {
  showErr(null);
  const btn = $("add");
  if (btn.disabled) return;
  btn.disabled = true;
  $("fetchHint").textContent = L().fetching;
  try {
    profiles = await window.aether.addProfile($("paste").value);
    $("paste").value = "";
    setImportOpen(false);
    const s = await window.aether.state();
    applyState(s);
    if (!profiles.some((x) => x.id === selected)) selected = profiles[0] ? profiles[0].id : null;
    window.aether.setSelection(selected, selectedProto);
  } catch (e) {
    showErr(e.message || String(e));
  } finally {
    btn.disabled = false;
    paint();
  }
}

// ============================================================================
// 60FPS LIVING ATMOSPHERIC SILK CANVAS + EVENT-DRIVEN DUAL-CURVE SPARKLINE
// Pre-baked 128x128 orb sprites, 0.5x internal resolution, batched motes,
// zero per-frame allocations, and true 0%-CPU sleep when hidden/minimized.
// ============================================================================

const ORB_SIZE = 128;
let orbCacheKey = "";
const orbSprites = [null, null, null];

function makeOrbSprite(hex) {
  const oc = document.createElement("canvas");
  oc.width = ORB_SIZE;
  oc.height = ORB_SIZE;
  const octx = oc.getContext("2d");
  const half = ORB_SIZE * 0.5;
  const g = octx.createRadialGradient(half, half, 0, half, half, half);
  g.addColorStop(0, hex);
  g.addColorStop(0.52, `${hex}44`);
  g.addColorStop(1, `${hex}00`);
  octx.fillStyle = g;
  octx.fillRect(0, 0, ORB_SIZE, ORB_SIZE);
  return oc;
}

function ensureOrbSprites(mc) {
  const key = `${mood}|${theme}`;
  if (key === orbCacheKey && orbSprites[0]) return;
  orbCacheKey = key;
  orbSprites[0] = makeOrbSprite(mc.c1);
  orbSprites[1] = makeOrbSprite(mc.c2);
  orbSprites[2] = makeOrbSprite(mc.c3);
}

function drawSpeedChart() {
  const sc = $("speedChart");
  if (!sc || chartW <= 1 || chartH <= 1) return;
  if (!chartCtx) chartCtx = sc.getContext("2d");
  const ctx = chartCtx;
  const w = chartW;
  const h = chartH;
  const dpr = chartDpr;
  ctx.clearRect(0, 0, w, h);

  const mc = MOOD_COLORS[mood] || MOOD_COLORS.sage;
  let maxPeak = 256 * 1024;
  for (let i = 0; i < histDown.length; i += 1) {
    if (histDown[i] > maxPeak) maxPeak = histDown[i];
    if (histUp[i] > maxPeak) maxPeak = histUp[i];
  }
  const maxVal = maxPeak * 1.18;
  const mutedLine = theme === "light" ? "rgba(28,25,22,0.14)" : "rgba(255,255,255,0.14)";

  function plot(arr, strokeCol, fillAlpha, lw) {
    if (arr.length < 2) return;
    const step = w / (arr.length - 1);
    const pad = 4 * dpr;
    const span = h - pad * 2.4;
    ctx.beginPath();
    for (let i = 0; i < arr.length; i += 1) {
      const x = i * step;
      const y = h - pad - (running ? (arr[i] / maxVal) * span : 0);
      if (i === 0) {
        ctx.moveTo(x, y);
      } else {
        const px = (i - 1) * step;
        const py = h - pad - (running ? (arr[i - 1] / maxVal) * span : 0);
        ctx.quadraticCurveTo(px, py, (px + x) * 0.5, (py + y) * 0.5);
      }
    }
    const lastY = h - pad - (running ? (arr[arr.length - 1] / maxVal) * span : 0);
    ctx.lineTo(w, lastY);
    ctx.strokeStyle = running ? strokeCol : mutedLine;
    ctx.lineWidth = lw * dpr;
    ctx.lineCap = "round";
    ctx.stroke();

    if (running && fillAlpha > 0) {
      ctx.lineTo(w, h);
      ctx.lineTo(0, h);
      ctx.closePath();
      const g = ctx.createLinearGradient(0, 0, 0, h);
      g.addColorStop(0, strokeCol + Math.round(fillAlpha * 255).toString(16).padStart(2, "0"));
      g.addColorStop(1, `${strokeCol}00`);
      ctx.fillStyle = g;
      ctx.fill();
    }
  }

  plot(histUp, mc.c2, 0.14, 1.4);
  plot(histDown, mc.c1, 0.22, 2.0);
}

function startSilkEngine() {
  const c = $("silkCanvas");
  const sc = $("speedChart");
  const root = $("solsticeRoot");
  const pebble = $("go");
  const pebbleWrap = pebble ? pebble.parentElement : null;
  if (!c || !root) return;
  const ctx = c.getContext("2d", { alpha: true, desynchronized: true }) || c.getContext("2d");
  const SILK_SCALE = 0.5;
  const TWO_PI = Math.PI * 2;

  function syncCanvasSizes() {
    rootRect = root.getBoundingClientRect();
    // Soft atmospheric aurora renders at 0.5x CSS pixels (4x fewer pixels -> <0.3ms/frame!)
    const nw = Math.max(1, Math.floor((c.clientWidth || rootRect.width || 880) * SILK_SCALE));
    const nh = Math.max(1, Math.floor((c.clientHeight || rootRect.height || 620) * SILK_SCALE));
    if (nw !== silkW || nh !== silkH) {
      silkW = c.width = nw;
      silkH = c.height = nh;
      ctx.imageSmoothingEnabled = true;
    }
    if (sc) {
      chartDpr = Math.min(window.devicePixelRatio || 1, 2);
      const cw = Math.max(1, Math.floor((sc.clientWidth || 300) * chartDpr));
      const ch = Math.max(1, Math.floor((sc.clientHeight || 42) * chartDpr));
      if (cw !== chartW || ch !== chartH) {
        chartW = sc.width = cw;
        chartH = sc.height = ch;
        chartDirty = true;
      }
    }
  }

  syncCanvasSizes();
  if (typeof ResizeObserver === "function") {
    const ro = new ResizeObserver(syncCanvasSizes);
    ro.observe(root);
    if (sc) ro.observe(sc);
  }
  window.addEventListener("resize", syncCanvasSizes, { passive: true });

  root.addEventListener("mousemove", (e) => {
    targetMouseX = (e.clientX - rootRect.left) / Math.max(1, rootRect.width);
    targetMouseY = (e.clientY - rootRect.top) / Math.max(1, rootRect.height);
  }, { passive: true });
  root.addEventListener("mouseleave", () => {
    targetMouseX = 0.5;
    targetMouseY = 0.44;
  }, { passive: true });

  let t = 0;
  let lastTs = performance.now();
  let smoothEnergy = 0.28;
  let smoothIntensity = 0.14;
  let smoothShift = 0;
  let lastPx = 0;
  let lastPy = 0;
  let rafId = 0;

  function frame(now) {
    rafId = 0;
    if (document.hidden) return;
    rafId = requestAnimationFrame(frame);
    if (silkW <= 1 || silkH <= 1) {
      lastTs = now;
      return;
    }

    const dt = Math.min(0.05, Math.max(0.001, (now - lastTs) / 1000));
    lastTs = now;
    const step60 = dt * 60;
    const lerp = Math.min(1, 0.16 * step60);
    const mouseLerp = Math.min(1, 0.28 * step60);

    // Smooth responsive mouse parallax in rAF
    mouseX += (targetMouseX - mouseX) * mouseLerp;
    mouseY += (targetMouseY - mouseY) * mouseLerp;
    if (pebbleWrap) {
      const wantX = (busy || drawerOpen) ? 0 : (mouseX - 0.5) * 9;
      const wantY = (busy || drawerOpen) ? 0 : (mouseY - 0.42) * 9;
      if (Math.abs(wantX - lastPx) > 0.08 || Math.abs(wantY - lastPy) > 0.08) {
        lastPx = wantX;
        lastPy = wantY;
        pebbleWrap.style.transform = `translate3d(${wantX.toFixed(1)}px, ${wantY.toFixed(1)}px, 0)`;
      }
    }

    const w = silkW;
    const h = silkH;
    ctx.clearRect(0, 0, w, h);

    const mc = MOOD_COLORS[mood] || MOOD_COLORS.sage;
    ensureOrbSprites(mc);
    const isLight = theme === "light";
    const mbps = (downBps * 8) / 1000000;
    const targetEnergy = running ? Math.min(2.2, 0.78 + mbps / 55) : (busy ? 1.15 : 0.28);
    const targetIntensity = running
      ? (isLight ? 0.36 : 0.29)
      : (busy ? (isLight ? 0.25 : 0.20) : (isLight ? 0.16 : 0.13));
    const targetShift = (PROTO_SHIFTS[selectedProto] || 0) * 0.03;

    smoothEnergy += (targetEnergy - smoothEnergy) * lerp;
    smoothIntensity += (targetIntensity - smoothIntensity) * lerp;
    smoothShift += (targetShift - smoothShift) * lerp;
    t += 0.0085 * smoothEnergy * step60;

    const cx = w * (0.5 + (mouseX - 0.5) * 0.07);
    const cy = h * (0.39 + (mouseY - 0.42) * 0.07);

    // Blit 3 pre-baked 128x128 radial orb sprites (20x faster than per-frame createRadialGradient)
    ctx.globalCompositeOperation = isLight ? "source-over" : "lighter";
    ctx.globalAlpha = smoothIntensity;

    const r0 = w * 0.44;
    const x0 = cx + Math.cos(t + smoothShift) * w * 0.14;
    const y0 = cy + Math.sin(t * 0.9) * h * 0.10;
    ctx.drawImage(orbSprites[0], x0 - r0, y0 - r0, r0 * 2, r0 * 2);

    const r1 = w * 0.38;
    const x1 = cx + Math.cos(t * 0.7 + 2.2) * w * 0.18;
    const y1 = cy + Math.sin(t * 0.8 + 1.1) * h * 0.12;
    ctx.drawImage(orbSprites[1], x1 - r1, y1 - r1, r1 * 2, r1 * 2);

    const r2 = w * 0.34;
    const x2 = cx + Math.sin(t * 1.1 + 4.1) * w * 0.12;
    const y2 = cy + Math.cos(t * 0.6) * h * 0.11;
    ctx.drawImage(orbSprites[2], x2 - r2, y2 - r2, r2 * 2, r2 * 2);

    ctx.globalCompositeOperation = "source-over";

    // Living silk waves when busy or connected
    if (running || busy) {
      const waveAlpha = running ? (isLight ? 0.26 : 0.19) : (isLight ? 0.15 : 0.11);
      ctx.globalAlpha = waveAlpha;
      ctx.lineWidth = 1.0;
      const amp = (14 + Math.min(26, mbps * 0.26)) * SILK_SCALE;
      const stepX = Math.max(10, w / 28);
      for (let k = 0; k < 2; k += 1) {
        ctx.beginPath();
        const base = h * (0.41 + k * 0.06);
        const phase = t * 1.35 + k * 1.6;
        for (let x = 0; x <= w + stepX; x += stepX) {
          const sx = x > w ? w : x;
          const nx = sx / w;
          const y = base + Math.sin(nx * 3.8 + phase) * amp * Math.sin(nx * Math.PI);
          if (x === 0) ctx.moveTo(sx, y);
          else ctx.lineTo(sx, y);
        }
        ctx.strokeStyle = k === 0 ? mc.c1 : mc.c2;
        ctx.stroke();
      }
    }

    // Batched ambient motes: 2 draw calls instead of 26!
    ctx.fillStyle = isLight ? mc.light : mc.c1;
    const moteBoost = running ? 0.42 : (busy ? 0.28 : 0.15);
    for (let pass = 0; pass < 2; pass += 1) {
      const wantBright = pass === 1;
      ctx.globalAlpha = (wantBright ? 0.65 : 0.32) * moteBoost;
      ctx.beginPath();
      for (let i = 0; i < MOTES.length; i += 1) {
        const mt = MOTES[i];
        if (pass === 0) {
          mt.x = (mt.x + mt.vx * smoothEnergy * step60 + 1) % 1;
          mt.y = (mt.y + mt.vy * smoothEnergy * step60 + 1) % 1;
        }
        if (mt.bright !== wantBright) continue;
        const mx = mt.x * w;
        const my = mt.y * h;
        const mr = mt.r * SILK_SCALE;
        ctx.moveTo(mx + mr, my);
        ctx.arc(mx, my, mr, 0, TWO_PI);
      }
      ctx.fill();
    }
    ctx.globalAlpha = 1;

    if (chartDirty) {
      chartDirty = false;
      drawSpeedChart();
    }
  }

  function kickLoop() {
    if (!document.hidden && !rafId) {
      lastTs = performance.now();
      rafId = requestAnimationFrame(frame);
    }
  }

  document.addEventListener("visibilitychange", () => {
    if (document.hidden) {
      if (rafId) {
        cancelAnimationFrame(rafId);
        rafId = 0;
      }
    } else {
      kickLoop();
    }
  });

  kickLoop();
}

// ============================================================================
// EVENT LISTENERS
// ============================================================================

$("go").addEventListener("click", toggle);
$("modeTun").addEventListener("click", () => setTun(true));
$("modeProxy").addEventListener("click", () => setTun(false));

moodDots.forEach((btn) => {
  btn.addEventListener("click", () => {
    mood = btn.dataset.mood;
    paint();
    window.aether.setMood(mood);
  });
});

$("themeToggle").addEventListener("click", () => {
  theme = theme === "dark" ? "light" : "dark";
  paint();
  window.aether.setTheme(theme);
});

$("lang").addEventListener("click", () => {
  locale = locale === "tr" ? "en" : "tr";
  paint();
  window.aether.setLocale(locale);
});

protoBtns.forEach((btn) => {
  btn.addEventListener("click", async () => {
    const next = btn.dataset.proto;
    if (next === selectedProto) return;
    selectedProto = next;
    paint();
    window.aether.setSelection(selected, selectedProto);
    if (running && selectedProfile()) {
      await connectNow(selectedProfile().id, selectedProto);
    }
  });
});

$("openDrawerBtn").addEventListener("click", () => setDrawerOpen(true));
$("quotaPill").addEventListener("click", () => setDrawerOpen(true));
$("emptyHeroCta").addEventListener("click", () => setDrawerOpen(true, true));
$("closeDrawerBtn").addEventListener("click", () => setDrawerOpen(false));
$("drawerBackdrop").addEventListener("click", (e) => {
  if (e.target === $("drawerBackdrop")) setDrawerOpen(false);
});

document.addEventListener("keydown", (e) => {
  if (e.key === "Escape") {
    if (!$("manual").hidden) setImportOpen(false);
    else if (drawerOpen) setDrawerOpen(false);
  }
});

$("ipBadge").addEventListener("click", async () => {
  if (!running || !exitIp) return;
  await window.aether.copy(exitIp);
  ipCopied = true;
  paint();
  setTimeout(() => { ipCopied = false; paint(); }, 1400);
});

$("setupTunBtn").addEventListener("click", async () => {
  if (busy) return;
  showErr(null);
  busy = true;
  $("setupTunText").textContent = L().setupTunBusy;
  $("setupTunBtn").disabled = true;
  try {
    await window.aether.installTunService();
    const s = await window.aether.state();
    applyState(s);
  } catch (e) {
    showErr(e.message || String(e));
    busy = false;
    $("setupTunText").textContent = L().setupTun;
    paint();
    return;
  }
  busy = false;
  $("setupTunText").textContent = L().setupTun;
  paint();
  if (running && tunPasswordless) await setTun(true);
});

$("launchBrowserBtn").addEventListener("click", async () => {
  const label = $("launchBrowserText");
  try {
    const r = await window.aether.launchBrowser();
    label.textContent = r.ok ? `${r.browser} ✓` : (r.error || "—");
  } catch {
    label.textContent = "—";
  }
  setTimeout(() => { $("launchBrowserText").textContent = L().browser; }, 1800);
});

$("netNoticeToggle").addEventListener("click", () => {
  mitmExpanded = !mitmExpanded;
  paint();
});

$("copyPins").addEventListener("click", async () => {
  await window.aether.copy(((network && network.pins) || []).join("\n"));
  $("copyPins").textContent = L().copied;
  setTimeout(paint, 1400);
});

$("switchXhBtn").addEventListener("click", async () => {
  selectedProto = "xh";
  window.aether.setSelection(selected, selectedProto);
  paint();
  if (running && selectedProfile()) await connectNow(selectedProfile().id, "xh");
});

$("errClose").addEventListener("click", () => showErr(null));

$("elevateBtn").addEventListener("click", async () => {
  const ok = await window.aether.relaunchAdmin();
  if (!ok) showErr(locale === "en" ? "Administrator permission denied." : "Yönetici izni verilmedi.");
});

$("copyLogsBtn").addEventListener("click", async () => {
  await window.aether.copyLogs();
  $("copyLogsText").textContent = L().logsCopied;
  setTimeout(() => { $("copyLogsText").textContent = L().logsBtn; }, 1400);
});

$("manualToggle").addEventListener("click", () => setImportOpen($("manual").hidden));
$("cancelImport").addEventListener("click", () => setImportOpen(false));
$("add").addEventListener("click", submitImport);
$("paste").addEventListener("keydown", (ev) => {
  if ((ev.metaKey || ev.ctrlKey) && ev.key === "Enter") {
    ev.preventDefault();
    submitImport();
  }
});

$("clearSubBtn").addEventListener("click", async () => {
  if (!confirm(L().clearSubConfirm)) return;
  const r = await window.aether.clearSubscription();
  profiles = r.profiles || [];
  subscription = r.subscription || "";
  subInfo = null;
  remoteAt = null;
  if (!profiles.some((x) => x.id === selected)) selected = profiles[0] ? profiles[0].id : null;
  window.aether.setSelection(selected, selectedProto);
  paint();
});

$("reload").addEventListener("click", async () => {
  if (!subscription) {
    setImportOpen(true);
    return showErr(L().needSub);
  }
  const btn = $("reload");
  if (btn.disabled) return;
  btn.disabled = true;
  btn.classList.add("spinning");
  $("fetchHint").textContent = L().fetching;
  showErr(null);
  try {
    const r = await window.aether.refreshVlist();
    profiles = r.profiles || [];
    if (r.network !== undefined) network = r.network;
    if (r.remoteAt !== undefined) remoteAt = r.remoteAt;
    if (r.subInfo !== undefined) subInfo = r.subInfo;
    if (!profiles.some((x) => x.id === selected)) selected = profiles[0] ? profiles[0].id : null;
    window.aether.setSelection(selected, selectedProto);
  } catch (e) {
    showErr(e.message || String(e));
  } finally {
    btn.disabled = false;
    btn.classList.remove("spinning");
    paint();
  }
});

// ============================================================================
// MAIN PROCESS PUSH EVENTS & 1-SECOND SESSION TIMER
// ============================================================================

window.aether.onStatus((s) => {
  applyState(s);
  if (s.lastError) showErr(s.lastError);
  paint();
});

window.aether.onTraffic((t) => {
  if (!running || !t) return;
  downBps = Math.max(0, Number(t.downBps) || 0);
  upBps = Math.max(0, Number(t.upBps) || 0);
  totalDown = Math.max(0, Number(t.totalDown) || 0);
  totalUp = Math.max(0, Number(t.totalUp) || 0);
  if (t.connectedAt) connectedAt = t.connectedAt;
  histDown.push(downBps);
  if (histDown.length > HIST_LEN) histDown.shift();
  histUp.push(upBps);
  if (histUp.length > HIST_LEN) histUp.shift();
  chartDirty = true;
  paintTrafficNumbers();
});

window.aether.onVlist((r) => {
  profiles = r.profiles || [];
  if (r.network !== undefined) network = r.network;
  if (r.remoteAt !== undefined) remoteAt = r.remoteAt;
  if (r.subInfo !== undefined) subInfo = r.subInfo;
  if (!profiles.some((x) => x.id === selected)) selected = profiles[0] ? profiles[0].id : null;
  showErr(null);
  paint();
});

window.aether.onVlistError((e) => showErr(e.message));

setInterval(() => {
  if (running && connectedAt) {
    $("sessionTimer").textContent = fmtDuration(connectedAt);
  }
}, 1000);

startSilkEngine();
refresh();
