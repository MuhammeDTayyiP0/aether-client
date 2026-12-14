"use strict";

const ICONS = {
  lock: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3" y="7.5" width="10" height="6.5" rx="1.5"/><path d="M5.2 7.5V5.3a2.8 2.8 0 0 1 5.6 0v2.2"/></svg>',
  shieldCheck: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M8 1.8L2.8 4.2v3.9c0 3.4 2.2 6.3 5.2 7.2 3-.9 5.2-3.8 5.2-7.2V4.2L8 1.8z"/><path d="M5.8 8.1l1.5 1.5 3-3.1"/></svg>',
  shieldAlert: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M8 1.8L2.8 4.2v3.9c0 3.4 2.2 6.3 5.2 7.2 3-.9 5.2-3.8 5.2-7.2V4.2L8 1.8z"/><line x1="8" y1="5.8" x2="8" y2="8.6"/><line x1="8" y1="11.1" x2="8.01" y2="11.1"/></svg>',
  bolt: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><polygon points="8.8 1.8 2.8 9.1 8 9.1 7.2 14.2 13.2 6.9 8 6.9 8.8 1.8"/></svg>',
  shield: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M8 1.8L2.8 4.2v3.9c0 3.4 2.2 6.3 5.2 7.2 3-.9 5.2-3.8 5.2-7.2V4.2L8 1.8z"/></svg>',
  close: '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><line x1="4" y1="4" x2="12" y2="12"/><line x1="12" y1="4" x2="4" y2="12"/></svg>',
};

const copy = {
  tr: {
    down: "Bağlı Değil",
    busy: "Bağlanıyor…",
    up: "Bağlandı",
    upMitm: "Bağlandı · SSL Denetimli",
    pick: "Düğüm seçilmedi",
    go: "Bağlan",
    stop: "Bağlantıyı Kes",
    cancel: "Bağlanıyor · İptal",
    ipLabel: "Dış IP",
    ipCopyTip: "IP adresini kopyala",
    pingLabel: "Gecikme",
    nodes: "Düğümler",
    refreshTip: "Aboneliği yenile",
    addTip: "Abonelik veya profil linki ekle",
    themeTip: "Tema değiştir",
    langTip: "Dili değiştir",
    closeTip: "Kapat",
    importAction: "İçe Aktar",
    cancelBtn: "İptal",
    clearSubTip: "Aboneliği kaldır",
    clearSubConfirm: "Kayıtlı abonelik ve sunucudan gelen düğümler kaldırılsın mı?",
    importLabel: "Abonelik kodu veya profil linki",
    importPlaceholder: "Abonelik kodu, https://…/sub/… veya vless:// / trojan:// / vmess:// linkleri",
    empty: "Henüz düğüm yok. Başlamak için abonelik kodunuzu veya profil linkinizi ekleyin.",
    emptyCta: "Abonelik Kodu Gir",
    needSub: "Önce abonelik kodunuzu ekleyin (yöneticiden alınır).",
    noSubYet: "Abonelik eklenmedi",
    proxy: "127.0.0.1:17890",
    noNode: "Önce listeden bir düğüm seçin.",
    noCore: "Çekirdek bulunamadı. GitHub Release paketini kullanın.",
    fetching: "güncelleniyor…",
    modeTitle: "Tünel Modu",
    protoTitle: "Hat / Protokol",
    tunOn: "Tüm sistem trafiği",
    tunOnReady: "Tüm sistem · Şifresiz",
    tunOff: "Sistem proxy'si",
    setupTun: "Şifresiz TUN Kur (1 kez)",
    setupTunBusy: "Yetkilendiriliyor…",
    switchTun: "Tam VPN'e (TUN) Geç",
    netOk: "Ağ: Normal",
    netMitm: "Ağ: SSL Denetimli",
    netUnknown: "Yerel Proxy",
    mitmTitle: "SSL Denetimi Tespit Edildi",
    mitmDetails: "Detay",
    mitmHide: "Gizle",
    copyPins: "Pin Kopyala",
    copied: "Kopyalandı",
    switchXh: "XHTTP Seç",
    elevate: "Yönetici Olarak Yeniden Başlat",
    logsBtn: "Log Kopyala",
    logsCopied: "Kopyalandı",
    browser: "İzole Tarayıcıyı Aç",
    browserTag: "Proxy",
    removeNode: "Düğümü kaldır",
    privacy: {
      e2e: "Uçtan Uca Şifreli",
      e2eMitm: "Uçtan Uca Şifreli · MEB Ağı",
      mitmWarn: "SSL Denetimli Ağ · XHTTP Önerilir",
      direct: "Direkt IP · Reality",
      tls: "TLS Korumalı",
    },
    mitm: (issuer, encrypted, hasPins) => {
      const base = encrypted
        ? `Bu ağ HTTPS trafiğini denetliyor (${issuer || "bilinmiyor"}). Seçili hat iç şifreleme (VLESS Encryption / VMess AEAD) kullandığı için ağ yöneticisi hedef siteleri ve içeriği göremez.`
        : `Bu ağ HTTPS trafiğini denetliyor (${issuer || "bilinmiyor"}). Tam gizlilik için XHTTP (Şifreli) veya VMess hatlarını seçin.`;
      return hasPins ? `${base} Telefonlarda v2rayNG için parmak izini panele girin:` : base;
    },
    protoName: {
      auto: "Otomatik",
      xh: "XHTTP · MEB",
      direct: "Direkt IP · Reality",
      upg: "HTTPUpgrade",
      ws: "WebSocket",
      grpc: "gRPC",
    },
    protoShortHint: {
      auto: "Akıllı yedekleme",
      xh: "İç şifreli hat",
      direct: "Doğrudan VPS",
      upg: "Cloudflare TCP",
      ws: "0-RTT yedek",
      grpc: "HTTP/2 akış",
    },
    protoBadge: {
      auto: "Akıllı",
      xh: "MEB Önerilen",
      direct: "Maks. Hız",
      upg: "CDN Hızlı",
      ws: "",
      grpc: "",
    },
    protoDesc: {
      auto: "Seçili hattan başlar, gerekirse yedek hatları dener",
      xh: "SSL denetimine karşı uçtan uca iç şifreleme",
      direct: "Cloudflare'i atlayıp sunucu IP'sine doğrudan bağlanır",
      upg: "Düşük gecikmeli Cloudflare TCP tüneli",
      ws: "0-RTT erken verili evrensel yedek hat",
      grpc: "Çoklu akışlı HTTP/2 tüneli",
    },
    nodeTag: {
      meb: "MEB",
      direct: "Direkt",
      enc: "Şifreli",
    },
  },
  en: {
    down: "Disconnected",
    busy: "Connecting…",
    up: "Connected",
    upMitm: "Connected · SSL Inspected",
    pick: "No node selected",
    go: "Connect",
    stop: "Disconnect",
    cancel: "Connecting · Cancel",
    ipLabel: "Exit IP",
    ipCopyTip: "Copy exit IP",
    pingLabel: "Latency",
    nodes: "Nodes",
    refreshTip: "Refresh subscription",
    addTip: "Add subscription or profile link",
    themeTip: "Switch theme",
    langTip: "Switch language",
    closeTip: "Dismiss",
    importAction: "Import",
    cancelBtn: "Cancel",
    clearSubTip: "Unlink subscription",
    clearSubConfirm: "Remove saved subscription and its remote nodes?",
    importLabel: "Subscription code or profile links",
    importPlaceholder: "Subscription code, https://…/sub/… or vless:// / trojan:// / vmess:// links",
    empty: "No nodes yet. Add your subscription code or profile link to get started.",
    emptyCta: "Enter Subscription Code",
    needSub: "Add your subscription code first (provided by admin).",
    noSubYet: "No subscription linked",
    proxy: "127.0.0.1:17890",
    noNode: "Select a node first.",
    noCore: "Core binary not found. Use the GitHub Release build.",
    fetching: "updating…",
    modeTitle: "Tunnel Mode",
    protoTitle: "Line / Protocol",
    tunOn: "All system traffic",
    tunOnReady: "All system · Ready",
    tunOff: "System proxy",
    setupTun: "Enable Passwordless TUN",
    setupTunBusy: "Authorizing…",
    switchTun: "Switch to Full VPN (TUN)",
    netOk: "Network: Normal",
    netMitm: "Network: SSL Inspected",
    netUnknown: "Local Proxy",
    mitmTitle: "SSL Inspection Detected",
    mitmDetails: "Details",
    mitmHide: "Hide",
    copyPins: "Copy Pin",
    copied: "Copied",
    switchXh: "Use XHTTP",
    elevate: "Restart as Administrator",
    logsBtn: "Copy Logs",
    logsCopied: "Copied",
    browser: "Open Isolated Browser",
    browserTag: "Proxy",
    removeNode: "Remove node",
    privacy: {
      e2e: "End-to-End Encrypted",
      e2eMitm: "End-to-End Encrypted · SSL Inspected",
      mitmWarn: "SSL Inspected · Use XHTTP",
      direct: "Direct IP · Reality",
      tls: "TLS Protected",
    },
    mitm: (issuer, encrypted, hasPins) => {
      const base = encrypted
        ? `This network inspects HTTPS (${issuer || "unknown"}). Your selected line uses inner end-to-end encryption (VLESS Encryption / VMess AEAD), hiding targets and traffic from the network.`
        : `This network inspects HTTPS (${issuer || "unknown"}). For full privacy, switch to XHTTP (Encrypted) or VMess.`;
      return hasPins ? `${base} For v2rayNG on phones, enter this fingerprint in the panel:` : base;
    },
    protoName: {
      auto: "Automatic",
      xh: "XHTTP · MEB",
      direct: "Direct IP · Reality",
      upg: "HTTPUpgrade",
      ws: "WebSocket",
      grpc: "gRPC",
    },
    protoShortHint: {
      auto: "Smart fallback",
      xh: "Inner encrypted",
      direct: "Direct VPS",
      upg: "Cloudflare TCP",
      ws: "0-RTT fallback",
      grpc: "HTTP/2 stream",
    },
    protoBadge: {
      auto: "Smart",
      xh: "MEB Best",
      direct: "Max Speed",
      upg: "CDN Fast",
      ws: "",
      grpc: "",
    },
    protoDesc: {
      auto: "Starts with selected node and auto-falls back if blocked",
      xh: "Inner post-quantum encryption resistant to SSL inspection",
      direct: "Bypasses Cloudflare for direct VPS Reality speed",
      upg: "Low-overhead Cloudflare TCP tunnel",
      ws: "Universal fallback with 0-RTT early data",
      grpc: "Multiplexed HTTP/2 stream tunnel",
    },
    nodeTag: {
      meb: "MEB",
      direct: "Direct",
      enc: "Encrypted",
    },
  },
};

let locale = "tr";
let theme = "dark";
let profiles = [];
let selected = null;
let activeId = null;
let running = false;
let busy = false;
let exitIp = "";
let latencyMs = 0;
let tunMode = false;
let tunArmed = false;
let tunPasswordless = false;
let canInstallTunService = false;
let selectedProto = "auto";
let network = null;
let systemProxy = null;
let subscription = "";
let remoteAt = null;
let connectingNote = "";
let mitmExpanded = false;
let protoOpen = false;
let toggleSeq = 0;

const $ = (id) => document.getElementById(id);
const L = () => copy[locale];

function selectedProfile() {
  return profiles.find((p) => p.id === selected) || profiles[0] || null;
}

function activeProfile() {
  return (activeId && profiles.find((p) => p.id === activeId)) || selectedProfile();
}

function formatSyncTime(iso) {
  if (!iso) return "";
  try {
    const d = new Date(iso);
    return d.toLocaleTimeString(locale === "en" ? "en-US" : "tr-TR", { hour: "2-digit", minute: "2-digit" });
  } catch {
    return "";
  }
}

function effectiveEncrypted(p) {
  if (selectedProto === "xh" || selectedProto === "direct") return true;
  return Boolean(p && p.meta && p.meta.encrypted);
}

function effectiveReality(p) {
  if (selectedProto === "direct") return true;
  return Boolean(selectedProto === "auto" && p && p.meta && p.meta.net === "reality");
}

function nodeTagHtml(p, T) {
  const net = (p.meta && p.meta.net) || "";
  const enc = Boolean(p.meta && p.meta.encrypted);
  if (net === "reality") {
    return `<span class="node-tag">${ICONS.bolt}<span>${T.nodeTag.direct}</span></span>`;
  }
  if (net === "xhttp" && enc) {
    return `<span class="node-tag sage">${ICONS.lock}<span>${T.nodeTag.meb}</span></span>`;
  }
  if (enc) {
    return `<span class="node-tag sage">${ICONS.lock}<span>${T.nodeTag.enc}</span></span>`;
  }
  const netLabel = { xhttp: "XHTTP", httpupgrade: "UPG", ws: "WS", grpc: "gRPC" }[net] || net.toUpperCase() || "TCP";
  return `<span class="node-tag">${netLabel}</span>`;
}

function setProtoMenuOpen(open) {
  protoOpen = Boolean(open);
  $("protoMenu").hidden = !protoOpen;
  $("protoTrigger").setAttribute("aria-expanded", String(protoOpen));
}

function setImportOpen(open) {
  const show = Boolean(open);
  $("manual").hidden = !show;
  $("manualToggle").setAttribute("aria-expanded", String(show));
  if (show) $("paste").focus();
}

function paint() {
  const T = L();
  document.documentElement.lang = locale;
  document.documentElement.dataset.theme = theme;

  // Topbar & Chrome tooltips
  $("lang").textContent = locale.toUpperCase();
  $("lang").title = T.langTip;
  $("lang").setAttribute("aria-label", T.langTip);
  $("themeToggle").title = T.themeTip;
  $("themeToggle").setAttribute("aria-label", T.themeTip);
  $("reload").title = T.refreshTip;
  $("reload").setAttribute("aria-label", T.refreshTip);
  $("manualToggle").title = T.addTip;
  $("manualToggle").setAttribute("aria-label", T.addTip);
  $("clearSubBtn").title = T.clearSubTip;
  $("clearSubBtn").setAttribute("aria-label", T.clearSubTip);
  $("clearSubBtn").hidden = !subscription;
  $("errClose").title = T.closeTip;
  $("errClose").setAttribute("aria-label", T.closeTip);
  $("ipBadge").title = T.ipCopyTip;

  // Static labels
  $("nodesTitle").textContent = T.nodes;
  $("modeTitle").textContent = T.modeTitle;
  $("protoTitle").textContent = T.protoTitle;
  $("ipLabel").textContent = T.ipLabel;
  $("pingLabel").textContent = T.pingLabel;
  $("importLabel").textContent = T.importLabel;
  $("paste").placeholder = T.importPlaceholder;
  $("cancelImport").textContent = T.cancelBtn;
  $("add").textContent = T.importAction;
  $("launchBrowserText").textContent = T.browser;
  $("browserTag").textContent = T.browserTag;
  $("elevateBtn").textContent = T.elevate;
  $("copyLogsText").textContent = T.logsBtn;

  // Sliding Segmented Mode Toggle
  $("modeHint").textContent = tunMode ? (tunPasswordless ? T.tunOnReady : T.tunOn) : T.tunOff;
  $("modeSwitch").dataset.active = tunMode ? "tun" : "proxy";
  $("modeTun").classList.toggle("on", tunMode);
  $("modeProxy").classList.toggle("on", !tunMode);
  $("modeTun").setAttribute("aria-pressed", String(tunMode));
  $("modeProxy").setAttribute("aria-pressed", String(!tunMode));

  // Protocol Picker
  $("protoTriggerName").textContent = T.protoName[selectedProto] || T.protoName.auto;
  $("protoHint").textContent = T.protoShortHint[selectedProto] || "";
  const pBadge = T.protoBadge[selectedProto] || "";
  const triggerBadge = $("protoTriggerBadge");
  triggerBadge.hidden = !pBadge;
  triggerBadge.textContent = pBadge;
  triggerBadge.className = `proto-trigger-badge${selectedProto === "xh" ? " sage" : ""}`;

  document.querySelectorAll("#protoMenu .proto-option").forEach((btn) => {
    const key = btn.dataset.proto;
    const isSelected = key === selectedProto;
    btn.classList.toggle("on", isSelected);
    btn.setAttribute("aria-selected", String(isSelected));
    const titleEl = btn.querySelector(".proto-opt-title");
    const descEl = btn.querySelector(".proto-opt-desc");
    const badgeEl = btn.querySelector(".proto-opt-badge");
    if (titleEl) titleEl.textContent = T.protoName[key] || key;
    if (descEl) descEl.textContent = T.protoDesc[key] || "";
    if (badgeEl) badgeEl.textContent = T.protoBadge[key] || "";
  });

  // Hero State & Context Pill
  const p = running ? activeProfile() : selectedProfile();
  const mitm = Boolean(network && network.mitm);
  const isEnc = effectiveEncrypted(p);
  const isReal = effectiveReality(p);

  const privBadge = $("privacyBadge");
  if (isReal && !mitm) {
    privBadge.dataset.tone = "neutral";
    $("privacyIcon").innerHTML = ICONS.bolt;
    $("privacyText").textContent = T.privacy.direct;
  } else if (mitm && isEnc) {
    privBadge.dataset.tone = "success";
    $("privacyIcon").innerHTML = ICONS.shieldCheck;
    $("privacyText").textContent = T.privacy.e2eMitm;
  } else if (mitm && !isEnc) {
    privBadge.dataset.tone = "warning";
    $("privacyIcon").innerHTML = ICONS.shieldAlert;
    $("privacyText").textContent = T.privacy.mitmWarn;
  } else if (isEnc) {
    privBadge.dataset.tone = "success";
    $("privacyIcon").innerHTML = ICONS.lock;
    $("privacyText").textContent = T.privacy.e2e;
  } else {
    privBadge.dataset.tone = "neutral";
    $("privacyIcon").innerHTML = ICONS.shield;
    $("privacyText").textContent = T.privacy.tls;
  }

  const hero = $("heroPane");
  const goBtn = $("go");
  const goText = $("goText");
  if (busy) {
    hero.dataset.state = "busy";
    goBtn.dataset.state = "busy";
    goBtn.disabled = false;
    goBtn.setAttribute("aria-label", T.cancel);
    goText.textContent = T.cancel;
    $("stateLabel").textContent = T.busy;
  } else if (running) {
    hero.dataset.state = mitm && !isEnc ? "up-warn" : "up";
    goBtn.dataset.state = "up";
    goBtn.disabled = false;
    goBtn.setAttribute("aria-label", T.stop);
    goText.textContent = T.stop;
    $("stateLabel").textContent = mitm ? T.upMitm : T.up;
  } else {
    hero.dataset.state = "down";
    goBtn.dataset.state = "down";
    goBtn.disabled = !p;
    goBtn.setAttribute("aria-label", T.go);
    goText.textContent = T.go;
    $("stateLabel").textContent = T.down;
  }

  $("nodeName").textContent = p ? p.name : T.pick;
  const noteEl = $("connectingNote");
  noteEl.hidden = !busy || !connectingNote;
  noteEl.textContent = connectingNote;

  // Telemetry & Active Route Readout (strictly uses tunArmed so UI never lies)
  $("ipValue").textContent = running && exitIp ? exitIp : "—";
  $("pingValue").textContent = running && latencyMs ? `${latencyMs} ms` : "—";
  $("liveDot").classList.toggle("on", running);
  $("proxyHint").textContent = running
    ? (tunArmed ? "TUN" : `Proxy · 17890`)
    : T.proxy;
  $("netValue").textContent = network ? (mitm ? T.netMitm : T.netOk) : T.netUnknown;

  // Isolated Browser & System Proxy Guidance (only in Proxy mode when connected)
  const showProxyAssist = running && !tunArmed;
  $("browserRow").hidden = !showProxyAssist;
  const assistNote = $("proxyAssistNote");
  const proxyReason = systemProxy && systemProxy.reason ? systemProxy.reason : "";
  assistNote.hidden = !showProxyAssist || !proxyReason;
  assistNote.textContent = proxyReason;
  const setupBtn = $("setupTunBtn");
  const showInstall = showProxyAssist && canInstallTunService;
  const showQuickTun = showProxyAssist && !showInstall && tunPasswordless;
  setupBtn.hidden = !(showInstall || showQuickTun);
  setupBtn.disabled = busy;
  $("setupTunText").textContent = showInstall ? T.setupTun : T.switchTun;

  // Collapsible MITM notice
  const notice = $("netNotice");
  const pins = (network && network.pins) || [];
  notice.hidden = !mitm;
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
    $("netNoticeBody").hidden = !mitmExpanded;
    $("netNoticeToggle").textContent = mitmExpanded ? T.mitmHide : T.mitmDetails;
    $("netNoticeToggle").setAttribute("aria-expanded", String(mitmExpanded));
  }

  // Subscription strip & Node list
  $("serverCount").textContent = String(profiles.length);
  $("fetchHint").textContent = subscription || T.noSubYet;
  const syncT = formatSyncTime(remoteAt);
  $("remoteTime").textContent = subscription && syncT ? `· ${syncT}` : "";

  const ul = $("nodes");
  ul.innerHTML = "";
  if (!profiles.length) {
    const empty = document.createElement("div");
    empty.className = "empty-state";
    empty.innerHTML = `
      ${ICONS.shield}
      <p>${T.empty}</p>
      <button type="button" class="btn-ink" id="emptyCtaBtn">${T.emptyCta}</button>
    `;
    empty.querySelector("#emptyCtaBtn").addEventListener("click", () => {
      setImportOpen(true);
    });
    ul.appendChild(empty);
    return;
  }

  const selId = selected || (p && p.id);
  profiles.forEach((n) => {
    const li = document.createElement("li");
    li.className = "node-row";
    if (n.id === selId) li.classList.add("selected");
    if (running && n.id === activeId) li.classList.add("connected");

    const mainBtn = document.createElement("button");
    mainBtn.type = "button";
    mainBtn.className = "node-main";
    mainBtn.setAttribute("aria-pressed", String(n.id === selId));
    mainBtn.innerHTML = `
      <span class="node-dot" aria-hidden="true"></span>
      <span class="node-copy">
        <span class="node-top-line">
          <span class="node-name"></span>
          ${nodeTagHtml(n, T)}
        </span>
        <span class="node-sub"></span>
      </span>
    `;
    mainBtn.querySelector(".node-name").textContent = n.name;
    mainBtn.querySelector(".node-sub").textContent = `${(n.meta && n.meta.proto) || ""} · ${n.domain}`;

    mainBtn.addEventListener("click", async () => {
      if (busy) return;
      selected = n.id;
      window.aether.setSelection(selected, selectedProto);
      paint();
      if (running && n.id !== activeId) {
        await connectNow(n.id, selectedProto);
      }
    });

    li.appendChild(mainBtn);

    if (n.source === "local") {
      const del = document.createElement("button");
      del.type = "button";
      del.className = "node-delete";
      del.title = T.removeNode;
      del.setAttribute("aria-label", T.removeNode);
      del.innerHTML = ICONS.close;
      del.addEventListener("click", async (ev) => {
        ev.stopPropagation();
        profiles = await window.aether.removeProfile(n.id);
        if (selected === n.id) selected = profiles[0] ? profiles[0].id : null;
        window.aether.setSelection(selected, selectedProto);
        paint();
      });
      li.appendChild(del);
    }

    ul.appendChild(li);
  });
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
  running = Boolean(s.running);
  activeId = s.activeId || null;
  exitIp = s.exitIp || "";
  latencyMs = s.latencyMs || 0;
  if (typeof s.tunMode !== "undefined") tunMode = Boolean(s.tunMode);
  if (typeof s.tunArmed !== "undefined") tunArmed = Boolean(s.tunArmed);
  if (typeof s.tunPasswordless !== "undefined") tunPasswordless = Boolean(s.tunPasswordless);
  if (typeof s.canInstallTunService !== "undefined") canInstallTunService = Boolean(s.canInstallTunService);
  if (s.network !== undefined) network = s.network;
  if (s.systemProxy !== undefined) systemProxy = s.systemProxy;
  if (s.subscription !== undefined) subscription = s.subscription;
  if (s.remoteAt !== undefined) remoteAt = s.remoteAt;
  if (s.connectingNote !== undefined) connectingNote = s.connectingNote || "";
  if (s.activeId) selected = s.activeId;
}

async function refresh() {
  const s = await window.aether.state();
  locale = s.locale || locale;
  theme = s.theme || theme;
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
  try {
    const res = await window.aether.connect(targetId, proto);
    if (mySeq !== toggleSeq) return;
    applyState(res);
  } catch (e) {
    if (mySeq !== toggleSeq) return;
    if (!String(e.message || "").includes("iptal edildi")) showErr(e.message || String(e));
    running = false;
  } finally {
    if (mySeq !== toggleSeq) return;
    busy = false;
    connectingNote = "";
    const s = await window.aether.state();
    if (mySeq !== toggleSeq) return;
    applyState(s);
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
    paint();
    return;
  }
  const p = selectedProfile();
  if (!p) return showErr(L().noNode);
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

// --- Event Listeners ---

$("go").addEventListener("click", toggle);
$("modeTun").addEventListener("click", () => setTun(true));
$("modeProxy").addEventListener("click", () => setTun(false));

$("themeToggle").addEventListener("click", async () => {
  theme = theme === "dark" ? "light" : "dark";
  await window.aether.setTheme(theme);
  paint();
});

$("lang").addEventListener("click", async () => {
  locale = locale === "tr" ? "en" : "tr";
  await window.aether.setLocale(locale);
  paint();
});

$("protoTrigger").addEventListener("click", (ev) => {
  ev.stopPropagation();
  setProtoMenuOpen(!protoOpen);
});

document.querySelectorAll("#protoMenu .proto-option").forEach((btn) => {
  btn.addEventListener("click", async () => {
    const next = btn.dataset.proto;
    selectedProto = next;
    setProtoMenuOpen(false);
    window.aether.setSelection(selected, selectedProto);
    paint();
    if (running && selectedProfile()) {
      await connectNow(selectedProfile().id, selectedProto);
    }
  });
});

document.addEventListener("click", (ev) => {
  if (protoOpen && !ev.target.closest(".proto-picker-wrap")) setProtoMenuOpen(false);
});

document.addEventListener("keydown", (ev) => {
  if (ev.key === "Escape") {
    if (protoOpen) {
      setProtoMenuOpen(false);
      $("protoTrigger").focus();
    } else if (!$("manual").hidden) {
      setImportOpen(false);
      $("manualToggle").focus();
    }
  }
});

$("ipBadge").addEventListener("click", async () => {
  if (!running || !exitIp) return;
  await window.aether.copy(exitIp);
  $("ipValue").textContent = L().copied;
  setTimeout(paint, 1400);
});

$("setupTunBtn").addEventListener("click", async () => {
  if (busy) return;
  showErr(null);
  if (canInstallTunService && !tunPasswordless) {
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
      paint();
      return;
    }
    busy = false;
    paint();
    if (running && tunPasswordless) {
      await setTun(true);
    }
    return;
  }
  await setTun(true);
});

$("launchBrowserBtn").addEventListener("click", async () => {
  const label = $("launchBrowserText");
  try {
    const r = await window.aether.launchBrowser();
    label.textContent = r.ok ? `${r.browser} ✓` : r.error || "—";
  } catch {
    label.textContent = "—";
  }
  setTimeout(paint, 1800);
});

$("netNoticeToggle").addEventListener("click", () => {
  mitmExpanded = !mitmExpanded;
  paint();
});

$("copyPins").addEventListener("click", async () => {
  await window.aether.copy(((network && network.pins) || []).join("\n"));
  $("copyPins").textContent = L().copied;
  setTimeout(paint, 1500);
});

$("switchXhBtn").addEventListener("click", async () => {
  selectedProto = "xh";
  window.aether.setSelection(selected, selectedProto);
  paint();
  if (running && selectedProfile()) {
    await connectNow(selectedProfile().id, "xh");
  }
});

$("errClose").addEventListener("click", () => showErr(null));

$("elevateBtn").addEventListener("click", async () => {
  const ok = await window.aether.relaunchAdmin();
  if (!ok) showErr(locale === "en" ? "Administrator permission denied." : "Yönetici izni verilmedi.");
});

$("copyLogsBtn").addEventListener("click", async () => {
  await window.aether.copyLogs();
  $("copyLogsText").textContent = L().logsCopied;
  setTimeout(paint, 1500);
});

$("manualToggle").addEventListener("click", () => {
  setImportOpen($("manual").hidden);
});

$("cancelImport").addEventListener("click", () => {
  setImportOpen(false);
});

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

// --- Main Process Push Events ---

window.aether.onStatus((s) => {
  applyState(s);
  if (s.lastError) showErr(s.lastError);
  paint();
});

window.aether.onVlist((r) => {
  profiles = r.profiles || [];
  if (r.network !== undefined) network = r.network;
  if (r.remoteAt !== undefined) remoteAt = r.remoteAt;
  if (!profiles.some((x) => x.id === selected)) selected = profiles[0] ? profiles[0].id : null;
  showErr(null);
  paint();
});

window.aether.onVlistError((e) => {
  showErr(e.message);
});

refresh();
