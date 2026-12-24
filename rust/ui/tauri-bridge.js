"use strict";
// Tauri v2 <-> Solstice UI bridge: exposes the exact window.aether API expected by app.js
(function () {
  const tauri = window.__TAURI__;
  if (!tauri || !tauri.core) {
    console.error("Tauri API not available");
    return;
  }
  const invoke = tauri.core.invoke;
  const listen = tauri.event.listen;

  window.aether = {
    state: () => invoke("state"),
    setLocale: (locale) => invoke("set_locale", { locale }),
    setTheme: (theme) => invoke("set_theme", { theme }),
    setMood: (mood) => invoke("set_mood", { mood }),
    setSelection: (selectedId, selectedProto) => invoke("set_selection", { selectedId, selectedProto }),
    setTun: (on) => invoke("set_tun", { on }),
    addProfile: (text) => invoke("add_profile", { text }),
    removeProfile: (id) => invoke("remove_profile", { id }),
    clearSubscription: () => invoke("clear_subscription"),
    connect: (id, transport) => invoke("connect", { id, transport }),
    disconnect: () => invoke("disconnect"),
    launchBrowser: () => invoke("launch_browser"),
    refreshVlist: () => invoke("refresh_vlist"),
    copy: (text) => invoke("copy_text", { text }),
    copyLogs: () => invoke("copy_logs"),
    installTunService: () => invoke("install_tun_service"),
    relaunchAdmin: () => invoke("relaunch_admin"),
    onStatus: (fn) => {
      listen("status", (ev) => fn(ev.payload));
    },
    onTraffic: (fn) => {
      listen("traffic", (ev) => fn(ev.payload));
    },
    onVlist: (fn) => {
      listen("vlist", (ev) => fn(ev.payload));
    },
    onVlistError: (fn) => {
      listen("vlist-error", (ev) => fn(ev.payload));
    },
  };
})();
