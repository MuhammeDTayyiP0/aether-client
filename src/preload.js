const { contextBridge, ipcRenderer } = require("electron");

contextBridge.exposeInMainWorld("aether", {
  state: () => ipcRenderer.invoke("state"),
  setLocale: (locale) => ipcRenderer.invoke("set-locale", locale),
  setTheme: (theme) => ipcRenderer.invoke("set-theme", theme),
  setMood: (mood) => ipcRenderer.invoke("set-mood", mood),
  setSelection: (selectedId, selectedProto) => ipcRenderer.invoke("set-selection", selectedId, selectedProto),
  setTun: (on) => ipcRenderer.invoke("set-tun", on),
  addProfile: (text) => ipcRenderer.invoke("add-profile", text),
  removeProfile: (id) => ipcRenderer.invoke("remove-profile", id),
  clearSubscription: () => ipcRenderer.invoke("clear-subscription"),
  connect: (id, transport) => ipcRenderer.invoke("connect", id, transport),
  disconnect: () => ipcRenderer.invoke("disconnect"),
  launchBrowser: () => ipcRenderer.invoke("launch-browser"),
  refreshVlist: () => ipcRenderer.invoke("refresh-vlist"),
  copy: (text) => ipcRenderer.invoke("copy", text),
  copyLogs: () => ipcRenderer.invoke("copy-logs"),
  installTunService: () => ipcRenderer.invoke("install-tun-service"),
  relaunchAdmin: () => ipcRenderer.invoke("relaunch-admin"),
  onStatus: (fn) => {
    ipcRenderer.on("status", (_e, payload) => fn(payload));
  },
  onTraffic: (fn) => {
    ipcRenderer.on("traffic", (_e, payload) => fn(payload));
  },
  onVlist: (fn) => {
    ipcRenderer.on("vlist", (_e, payload) => fn(payload));
  },
  onVlistError: (fn) => {
    ipcRenderer.on("vlist-error", (_e, payload) => fn(payload));
  },
});
