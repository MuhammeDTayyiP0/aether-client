"use strict";

const ICONS = {
  lock: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3" y="11" width="18" height="11" rx="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/></svg>',
  shieldCheck: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 2L4 6v6c0 5.25 3.4 10.1 8 11.5 4.6-1.4 8-6.25 8-11.5V6l-8-4z"/><path d="M9 12l2 2 4-4"/></svg>',
  shieldAlert: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 2L4 6v6c0 5.25 3.4 10.1 8 11.5 4.6-1.4 8-6.25 8-11.5V6l-8-4z"/><line x1="12" y1="8" x2="12" y2="12"/><line x1="12" y1="16" x2="12.01" y2="16"/></svg>',
  bolt: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><polygon points="13 2 3 14 12 14 11 22 21 10 12 10 13 2"/></svg>',
  shield: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 2L4 6v6c0 5.25 3.4 10.1 8 11.5 4.6-1.4 8-6.25 8-11.5V6l-8-4z"/></svg>',
  close: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/></svg>',
};

const copy = {
  tr: {
    down: "BAĞLI DEĞİL",
    busy: "BAĞLANIYOR…",
    up: "BAĞLANDI",
    upMitm: "BAĞLANDI · SSL DENETİMLİ AĞ",
    pick: "Düğüm seçilmedi",
    go: "Bağlan",
    stop: "Kes",
    cancel: "İptal",
    ipLabel: "DIŞ IP",
    pingLabel: "GECİKME",
    nodes: "Düğümler",
    refresh: "Yenile",
    addBtn: "Ekle",
    importAction: "İçe Aktar",
    cancelBtn: "İptal",
    clearSub: "Aboneliği Kaldır",
    clearSubConfirm: "Kayıtlı abonelik ve sunucudan gelen düğümler kaldırılsın mı?",
    importLabel: "Abonelik kodu veya profil linki",
    importPlaceholder: "Abonelik kodu, https://…/sub/… veya vless:// / trojan:// / vmess:// linkleri",
    empty: "Henüz düğüm yok. Başlamak için abonelik kodunuzu veya profil linkinizi ekleyin.",
    emptyCta: "Abonelik Kodu Gir",
    needSub: "Önce abonelik kodunuzu ekleyin (yöneticiden alınır).",
    noSubYet: "Abonelik eklenmedi",
    proxy: "Proxy: 127.0.0.1:17890",
    noNode: "Önce listeden bir düğüm seçin.",
    noCore: "Çekirdek bulunamadı. GitHub Release paketini kullanın.",
    fetching: "güncelleniyor…",
    modeTitle: "Tünel Modu",
    protoTitle: "Hat / Protokol",
    tunOn: "Tüm sistem trafiği",
    tunOff: "Sistem proxy'si",
    netOk: "Ağ: Normal",
    netMitm: "Ağ: SSL Denetimli",
    netUnknown: "Ağ: —",
    mitmTitle: "SSL Denetimi Tespit Edildi",
    mitmDetails: "Detay",
    mitmHide: "Gizle",
    copyPins: "Pin Kopyala",
    copied: "Kopyalandı ✓",
    switchXh: "XHTTP Seç",
    elevate: "Yönetici Olarak Yeniden Başlat",
    logsBtn: "Log Kopyala",
    logsCopied: "Log Kopyalandı ✓",
    browser: "İzole Tarayıcıyı Aç",
    browserTag: "Proxy",
    removeNode: "Düğümü kaldır",
    syncedAt: (t) => `Güncelleme: ${t}`,
    privacy: {
      e2e: "Uçtan Uca Şifreli",
      e2eMitm: "Uçtan Uca Şifreli · SSL Denetimli Ağ",
      mitmWarn: "SSL Denetimli Ağ · XHTTP Önerilir",
      direct: "Direkt IP · Reality Şifreli",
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
      xh: "XHTTP (Şifreli)",
      direct: "Direkt IP (Reality)",
      upg: "HTTPUpgrade",
      ws: "WebSocket",
      grpc: "gRPC (HTTP/2)",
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
    nodeBadge: {
      meb: "MEB · Şifreli",
      direct: "Direkt IP",
      enc: "Şifreli",
    },
  },
  en: {
    down: "DISCONNECTED",
    busy: "CONNECTING…",
    up: "CONNECTED",
    upMitm: "CONNECTED · SSL INSPECTED",
    pick: "No node selected",
    go: "Connect",
    stop: "Stop",
    cancel: "Cancel",
    ipLabel: "EXIT IP",
    pingLabel: "LATENCY",
    nodes: "Nodes",
    refresh: "Refresh",
    addBtn: "Add",
    importAction: "Import",
    cancelBtn: "Cancel",
    clearSub: "Remove Sub",
    clearSubConfirm: "Remove saved subscription and its remote nodes?",
    importLabel: "Subscription code or profile links",
    importPlaceholder: "Subscription code, https://…/sub/… or vless:// / trojan:// / vmess:// links",
    empty: "No nodes yet. Add your subscription code or profile link to get started.",
    emptyCta: "Enter Subscription Code",
    needSub: "Add your subscription code first (provided by admin).",
    noSubYet: "No subscription linked",
    proxy: "Proxy: 127.0.0.1:17890",
    noNode: "Select a node first.",
    noCore: "Core binary not found. Use the GitHub Release build.",
    fetching: "updating…",
    modeTitle: "Tunnel Mode",
    protoTitle: "Line / Protocol",
    tunOn: "All system traffic",
    tunOff: "System proxy",
    netOk: "Network: Normal",
    netMitm: "Network: SSL Inspected",
    netUnknown: "Network: —",
    mitmTitle: "SSL Inspection Detected",
    mitmDetails: "Details",
    mitmHide: "Hide",
    copyPins: "Copy Pin",
    copied: "Copied ✓",
    switchXh: "Use XHTTP",
    elevate: "Restart as Administrator",
    logsBtn: "Copy Logs",
    logsCopied: "Logs Copied ✓",
    browser: "Open Isolated Browser",
    browserTag: "Proxy",
    removeNode: "Remove node",
    syncedAt: (t) => `Synced: ${t}`,
    privacy: {
      e2e: "End-to-End Encrypted",
      e2eMitm: "End-to-End Encrypted · SSL Inspected",
      mitmWarn: "SSL Inspected · Use XHTTP",
      direct: "Direct IP · Reality Encrypted",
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
      xh: "XHTTP (Encrypted)",
      direct: "Direct IP (Reality)",
      upg: "HTTPUpgrade",
      ws: "WebSocket",
      grpc: "gRPC (HTTP/2)",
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
    nodeBadge: {
      meb: "MEB · Encrypted",
      direct: "Direct IP",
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

function nodeBadgesHtml(p, T) {
  const net = (p.meta && p.meta.net) || "";
  const enc = Boolean(p.meta && p.meta.encrypted);
  if (net === "reality") {
    return `<span class="node-badge sky">${ICONS.bolt}<span>${T.nodeBadge.direct}</span></span>`;
  }
  if (net === "xhttp" && enc) {
    return `<span class="node-badge emerald">${ICONS.lock}<span>${T.nodeBadge.meb}</span></span>`;
  }
  const netLabel = { xhttp: "XHTTP", httpupgrade: "UPG", ws: "WS", grpc: "gRPC" }[net] || net.toUpperCase() || "TCP";
  const encPill = enc ? `<span class="node-badge emerald">${ICONS.lock}<span>${T.nodeBadge.enc}</span></span>` : "";
  return `${encPill}<span class="node-badge">${netLabel}</span>`;
}

function setProtoMenuOpen(open) {
  protoOpen = Boolean(open);
  $("protoMenu").hidden = !protoOpen;
  $("protoTrigger").setAttribute("aria-expanded", String(protoOpen));
}

function paint() {
  const T = L();
  document.documentElement.lang = locale;
  document.documentElement.dataset.theme = theme;

  $("lang").textContent = locale.toUpperCase();
  $("modeTitle").textContent = T.modeTitle;
  $("protoTitle").textContent = T.protoTitle;
  $("ipLabel").textContent = T.ipLabel;
  $("pingLabel").textContent = T.pingLabel;
  $("nodesTitle").textContent = T.nodes;
  $("reloadText").textContent = T.refresh;
  $("manualTitle").textContent = T.addBtn;
  $("importLabel").textContent = T.importLabel;
  $("paste").placeholder = T.importPlaceholder;
  $("cancelImport").textContent = T.cancelBtn;
  $("add").textContent = T.importAction;
  $("clearSubBtn").textContent = T.clearSub;
  $("clearSubBtn").hidden = !subscription;
  $("launchBrowserText").textContent = T.browser;
  $("browserTag").textContent = T.browserTag;
  $("elevateBtn").textContent = T.elevate;
  $("copyLogsBtn").textContent = T.logsBtn;

  // Mode toggle
  $("modeHint").textContent = tunMode ? T.tunOn : T.tunOff;
  $("modeTun").classList.toggle("on", tunMode);
  $("modeProxy").classList.toggle("on", !tunMode);
  $("modeTun").setAttribute("aria-pressed", String(tunMode));
  $("modeProxy").setAttribute("aria-pressed", String(!tunMode));

  // Protocol picker
  $("protoTriggerName").textContent = T.protoName[selectedProto] || T.protoName.auto;
  $("protoHint").textContent = T.protoDesc[selectedProto] || "";
  const pBadge = T.protoBadge[selectedProto] || "";
  const triggerBadge = $("protoTriggerBadge");
  triggerBadge.hidden = !pBadge;
  triggerBadge.textContent = pBadge;
  triggerBadge.className = `proto-trigger-badge${selectedProto === "xh" ? " emerald" : selectedProto === "direct" || selectedProto === "auto" ? " sky" : ""}`;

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

  // Hero state & Privacy Pill
  const p = running ? activeProfile() : selectedProfile();
  const mitm = Boolean(network && network.mitm);
  const isEnc = effectiveEncrypted(p);
  const isReal = effectiveReality(p);

  const privBadge = $("privacyBadge");
  if (isReal && !mitm) {
    privBadge.dataset.tone = "sky";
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

  // Telemetry & Statusbar (use tunArmed so UI never lies about active mode!)
  $("ipValue").textContent = running && exitIp ? exitIp : "—";
  $("pingValue").textContent = running && latencyMs ? `${latencyMs} ms` : "—";
  $("liveDot").classList.toggle("on", running);
  $("proxyHint").textContent = running
    ? `${tunArmed ? "TUN" : "Proxy"} · ${exitIp || "127.0.0.1:17890"}`
    : T.proxy;
  $("netValue").textContent = network ? (mitm ? T.netMitm : T.netOk) : T.netUnknown;

  // Isolated Browser & System Proxy Guidance (only in Proxy mode when connected)
  const showProxyAssist = running && !tunArmed;
  $("browserRow").hidden = !showProxyAssist;
  const assistNote = $("proxyAssistNote");
  const proxyReason = systemProxy && systemProxy.reason ? systemProxy.reason : "";
  assistNote.hidden = !showProxyAssist || !proxyReason;
  assistNote.textContent = proxyReason;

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

  // Subscription info & Node list
  $("serverCount").textContent = String(profiles.length);
  $("fetchHint").textContent = subscription || T.noSubYet;
  const syncT = formatSyncTime(remoteAt);
  $("remoteTime").textContent = subscription && syncT ? `· ${T.syncedAt(syncT)}` : "";

  const ul = $("nodes");
  ul.innerHTML = "";
  if (!profiles.length) {
    const empty = document.createElement("div");
    empty.className = "empty-state";
    empty.innerHTML = `
      ${ICONS.shield}
      <p>${T.empty}</p>
      <button type="button" class="btn-solid" id="emptyCtaBtn">${T.emptyCta}</button>
    `;
    empty.querySelector("#emptyCtaBtn").addEventListener("click", () => {
      $("manual").hidden = false;
      $("paste").focus();
    });
    ul.appendChild(empty);
    return;
  }

  const selId = selected || (p && p.id);
  profiles.forEach((n) => {
    const li = document.createElement("li");
    li.className = "node-card";
    if (n.id === selId) li.classList.add("selected");
    if (running && n.id === activeId) li.classList.add("connected");
    li.innerHTML = `
      <span class="node-indicator" aria-hidden="true"></span>
      <div class="node-body">
        <div class="node-title-line">
          <span class="node-name"></span>
          <div class="node-badges">${nodeBadgesHtml(n, T)}</div>
        </div>
        <span class="node-meta"></span>
      </div>
      ${n.source === "local" ? `<button type="button" class="node-delete" aria-label="${T.removeNode}">${ICONS.close}</button>` : ""}
    `;
    li.querySelector(".node-name").textContent = n.name;
    li.querySelector(".node-meta").textContent = `${(n.meta && n.meta.proto) || ""} · ${n.domain}`;

    li.addEventListener("click", async (ev) => {
      if (ev.target.closest(".node-delete") || busy) return;
      selected = n.id;
      window.aether.setSelection(selected, selectedProto);
      paint();
      if (running && n.id !== activeId) {
        await connectNow(n.id, selectedProto);
      }
    });

    const del = li.querySelector(".node-delete");
    if (del) {
      del.addEventListener("click", async (ev) => {
        ev.stopPropagation();
        profiles = await window.aether.removeProfile(n.id);
        if (selected === n.id) selected = profiles[0] ? profiles[0].id : null;
        window.aether.setSelection(selected, selectedProto);
        paint();
      });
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
  if (ev.key === "Escape" && protoOpen) {
    setProtoMenuOpen(false);
    $("protoTrigger").focus();
  }
});

$("ipBadge").addEventListener("click", async () => {
  if (!running || !exitIp) return;
  await window.aether.copy(exitIp);
  const el = $("ipValue");
  el.textContent = L().copied;
  setTimeout(paint, 1400);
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
  $("copyLogsBtn").textContent = L().logsCopied;
  setTimeout(paint, 1500);
});

$("manualToggle").addEventListener("click", () => {
  $("manual").hidden = !$("manual").hidden;
  if (!$("manual").hidden) $("paste").focus();
});

$("cancelImport").addEventListener("click", () => {
  $("manual").hidden = true;
});

$("add").addEventListener("click", async () => {
  showErr(null);
  const btn = $("add");
  btn.disabled = true;
  $("fetchHint").textContent = L().fetching;
  try {
    profiles = await window.aether.addProfile($("paste").value);
    $("paste").value = "";
    $("manual").hidden = true;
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
    $("manual").hidden = false;
    $("paste").focus();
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
