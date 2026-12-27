const { contextBridge, ipcRenderer } = require("electron");

contextBridge.exposeInMainWorld("aether", {
  state: () => ipcRenderer.invoke("state"),
  setLocale: (locale) => ipcRenderer.invoke("set-locale", locale),
  setTheme: (theme) => ipcRenderer.invoke("set-theme", theme),
  setMood: (mood) => ipcRenderer.invoke("set-mood", mood),
  setSelection: (selectedId, autoNode) => ipcRenderer.invoke("set-selection", selectedId, autoNode),
  saveSettings: (settings) => ipcRenderer.invoke("save-settings", settings),
  toggleFavorite: (id) => ipcRenderer.invoke("toggle-favorite", id),
  setTun: (on) => ipcRenderer.invoke("set-tun", on),
  addProfile: (text) => ipcRenderer.invoke("add-profile", text),
  removeProfile: (id) => ipcRenderer.invoke("remove-profile", id),
  clearSubscription: () => ipcRenderer.invoke("clear-subscription"),
  connect: (id, transport) => ipcRenderer.invoke("connect", id, transport),
  disconnect: () => ipcRenderer.invoke("disconnect"),
  launchBrowser: () => ipcRenderer.invoke("launch-browser"),
  refreshVlist: () => ipcRenderer.invoke("refresh-vlist"),
  refreshMeta: () => ipcRenderer.invoke("refresh-meta"),
  redeemCoupon: (code) => ipcRenderer.invoke("redeem-coupon", code),
  pingAll: () => ipcRenderer.invoke("ping-all"),
  pingOne: (id) => ipcRenderer.invoke("ping-one", id),
  runDiagnostics: () => ipcRenderer.invoke("run-diagnostics"),
  repairNetwork: () => ipcRenderer.invoke("repair-network"),
  getLogs: () => ipcRenderer.invoke("get-logs"),
  clearLogs: () => ipcRenderer.invoke("clear-logs"),
  copy: (text) => ipcRenderer.invoke("copy", text),
  copyLogs: () => ipcRenderer.invoke("copy-logs"),
  installTunService: () => ipcRenderer.invoke("install-tun-service"),
  relaunchAdmin: () => ipcRenderer.invoke("relaunch-admin"),
  onStatus: (fn) => {
    const h = (_e, payload) => fn(payload);
    ipcRenderer.on("status", h);
    return () => ipcRenderer.removeListener("status", h);
  },
  onTraffic: (fn) => {
    const h = (_e, payload) => fn(payload);
    ipcRenderer.on("traffic", h);
    return () => ipcRenderer.removeListener("traffic", h);
  },
  onVlist: (fn) => {
    const h = (_e, payload) => fn(payload);
    ipcRenderer.on("vlist", h);
    return () => ipcRenderer.removeListener("vlist", h);
  },
  onVlistError: (fn) => {
    const h = (_e, payload) => fn(payload);
    ipcRenderer.on("vlist-error", h);
    return () => ipcRenderer.removeListener("vlist-error", h);
  },
});
