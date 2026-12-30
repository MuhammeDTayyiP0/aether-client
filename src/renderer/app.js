"use strict";

const copy = {
  tr: {
    navConnect: "Bağlantı",
    navServers: "Sunucular",
    navAccount: "Hesabım",
    navSettings: "Ayarlar",
    navDiagnostics: "Tanılama",
    accountTitle: "Hesabım",
    accountSub: "Aether hesabı, cihaz oturumları, kupon ve mobil bağlantı",
    accountEmptyCta: "Aether Hesabına Giriş Yap",
    authTabLogin: "Giriş Yap",
    authTabRegister: "Hesap Oluştur",
    authTabRecover: "Şifre Kurtar",
    authUserLbl: "Kullanıcı Adı",
    authPassLbl: "Şifre",
    authNewPassLbl: "Yeni Şifre (en az 6 karakter)",
    authCurPassLbl: "Mevcut Şifre",
    authEmailLbl: "E-posta (isteğe bağlı)",
    authCouponLbl: "Aktivasyon / Kupon Kodu",
    authRecLbl: "Kurtarma Kodu (REC-XXXX-XXXX-XXXX)",
    authServerLbl: "Aether Sunucu Adresi",
    authServerToggle: "Sunucu adresini değiştir",
    authShowPw: "Göster",
    authHidePw: "Gizle",
    authLoginBtn: "Giriş Yap",
    authRegisterBtn: "Hesap Oluştur",
    authRecoverBtn: "Şifreyi Sıfırla & Giriş Yap",
    authBusy: "İşleniyor…",
    acctNotSignedIn: "Giriş yapılmadı",
    authModeInvite: "Davet modu etkin — hesap oluşturmak için aktivasyon kodu (AETH-XXXX-XXXX) gerekir.",
    authModeOpen: "Açık kayıt etkin — yeni hesaplar otomatik deneme paketiyle başlar (kupon isteğe bağlı).",
    authModeClosed: "Yeni hesap kaydı şu anda kapalı. Yalnızca yönetici hesaplarıyla giriş yapılabilir.",
    acctRecTitle: "Kurtarma kodunuzu güvenli bir yere kaydedin",
    acctRecDesc: "Şifrenizi unutursanız hesabınızı yalnızca bu kodla kurtarabilirsiniz. Sadece 1 kez gösterilir.",
    acctRecSaved: "Kaydettim",
    acctSignOut: "Çıkış yap",
    acctDevicesLbl: "Cihaz",
    acctCouponTitle: "Kupon ve paket yükseltme",
    acctSessionsTitle: "Aktif cihazlar ve oturumlar",
    acctThisDevice: "Bu cihaz",
    acctKick: "Çıkar",
    acctLogoutOthers: "Diğer oturumları kapat",
    acctMobileTitle: "Mobil uygulama köprüsü",
    acctMobileDesc: "Android (v2rayNG / Hiddify) veya iOS (Shadowrocket / Streisand) için mobil linki kopyalayın. Link yenileme veya çıkış, eklenmiş VPN profillerini iptal etmez. Bunun için yönetici UUID’yi yenilemelidir.",
    acctCopyMobile: "Mobil linki kopyala",
    acctRotateMobile: "Linki yenile",
    acctPwTitle: "Şifre değiştir",
    acctRevokeOthers: "Diğer cihazlardaki oturumları kapat",
    acctPwSubmit: "Şifreyi güncelle",
    acctExpiredMsg: "Oturumunuz sonlandırıldı veya süresi doldu. Lütfen tekrar giriş yapın.",
    acctStActive: "Aktif",
    acctStAkk: "AKK · Hız Düşük",
    acctStQuota: "Kota Doldu",
    acctStExpired: "Süresi Doldu",
    acctStSuspended: "Askıda",
    warpTitle: "Cloudflare WARP çıkışı",
    warpLbl: "Bu hesap için WARP kullan",
    warpDescOn: "Trafiğiniz sunucunun WARP hattından çıkıyor. Doğrudan VPS IP'sine geçmek için kapatın.",
    warpDescOff: "Bu hesap için kapalı — trafiğiniz doğrudan VPS IP'sinden çıkıyor.",
    warpDescUnavail: "Cloudflare WARP şu anda sunucu genelinde kapalı.",
    warpPillOn: "WARP: Açık",
    warpPillOff: "WARP: Kapalı",
    warpPillBusy: "WARP…",
    go: "Bağlan",
    busy: "Bağlanıyor…",
    up: "Bağlandı",
    disconnect: "Bağlantıyı Kes",
    cancel: "İptal Et",
    protected: "Korunuyor",
    unprotected: "Koruma Kapalı",
    autoTitle: "Otomatik (En İyi Hat)",
    autoDesc: "Ağ durumuna göre MEB/Direkt en uygun hattı otomatik seçer",
    change: "Değiştir ›",
    pick: "Düğüm seçilmedi",
    serversTitle: "Sunucular",
    serversSub: "Sunucu, abonelik ve hat seçimi",
    settingsTitle: "Ayarlar",
    settingsSub: "Görünüm, tünel, yönlendirme ve gizlilik",
    diagTitle: "Tanılama",
    diagSub: "DNS çözümleme, IPv6 erişimi ve canlı günlükler",
    refresh: "Yenile",
    addBtn: "+ Özel düğüm",
    fetching: "güncelleniyor…",
    importLabel: "Özel düğüm linki (vless / trojan / vmess / ss)",
    importPlaceholder: "vless://, trojan://, vmess:// veya ss:// — Aether hesabınız için Hesabım sekmesini kullanın",
    importAction: "İçe Aktar",
    cancelBtn: "İptal",
    clearSub: "Eski aboneliği kaldır",
    clearSubConfirm: "Emin misin? Tekrar tıkla",
    empty: "Henüz sunucu yok. Başlamak için Aether hesabınıza giriş yapın.",
    emptyCta: "Aether Hesabına Giriş Yap",
    noMatch: "Aramayla eşleşen düğüm bulunamadı.",
    searchHint: "Düğüm ara…",
    pingAll: "Ping testi",
    pinging: "Ölçülüyor…",
    fastest: "En hızlı",
    fltAll: "Tümü",
    fltFav: "Favoriler",
    fltMeb: "MEB / Şifreli",
    fltDirect: "Direkt",
    tunBtn: "Tam VPN (TUN)",
    proxyBtn: "Sistem Proxy",
    setupTun: "Şifresiz TUN Kur",
    browser: "İzole tarayıcıyı aç",
    elevate: "Yönetici olarak yeniden başlat",
    downLabel: "İndirme",
    upLabel: "Yükleme",
    copied: "Kopyalandı",
    unlimited: "Sınırsız",
    noExpiry: "Süresiz",
    expired: "Süresi doldu",
    pkgQuota: "Kota",
    pkgSpeed: "Hız limiti",
    pkgExpiry: "Geçerlilik",
    pkgSpeedUnlimited: "Limitsiz",
    pkgAkk: "AKK",
    pkgResetDaily: "Her gün sıfırlanır",
    pkgResetMonthly: "Her ay sıfırlanır",
    pkgDevicesUnit: "cihaz",
    couponBtn: "Kupon Kullan",
    couponBusy: "Uygulanıyor…",
    alertQuota: "Kota doldu — bağlantı kapalı. Kupon yükleyebilir veya yöneticiyle iletişime geçebilirsiniz.",
    alertExpired: "Abonelik süresi doldu — devam etmek için kupon kullanın veya yenileyin.",
    alertSuspended: "Hesap yönetici tarafından askıya alınmış.",
    alertDeviceLimit: (u, m) => `Cihaz limiti doldu (${u}/${m}). Web portalından eski bir cihazı kaldırın.`,
    alertAkk: (sp) => `Kota doldu · AKK aktif${sp ? ` (${sp} Mbps)` : ""}.`,
    alertQuotaNear: (pct) => `Kota kullanımınız %${pct} seviyesine ulaştı.`,
    alertExpiryNear: (days) => (days <= 1 ? "Aboneliğinizin bitmesine 1 günden az kaldı." : `Aboneliğinizin bitmesine ${days} gün kaldı.`),
    serverWarpDomains: "WARP · Bölgesel",
    serverWarpAll: "WARP · Tüm Trafik",
    serverNoticeLabel: "Sunucu Duyurusu",
    killSwitchActive: "Yeniden bağlantı sırasında yalnızca sistem proxy’sini kullanan uygulamalar etkilenir",
    releaseKillSwitch: "Durdur & İnterneti Aç",
    localPortLabel: "Yerel Proxy Portu",
    subRefreshLabel: "Abonelik yenileme",
    subRefreshOff: "Kapalı",
    diagOff: "Kapalı",
    diagFail: "Hata",
    diagLeak: "Erişilebilir",
    diagSafe: "Yanıt yok",
    mitmDetails: "Detay",
    mitmHide: "Gizle",
    copyPins: "Pin Kopyala",
    switchXh: "XHTTP Seç",
    privE2e: "Uçtan Uca Şifreli",
    privDirect: "Direkt IP · Reality",
    privTls: "TLS Korumalı",
    privMitmSafe: "MEB Ağı · İç Şifreleme Aktif",
    privMitmWarn: "SSL Denetimi · XHTTP Önerilir",
    applyNote: "Değişiklikler aktif tünel için yeniden bağlanınca uygulanır.",
    reconnectNow: "Şimdi Yeniden Bağlan",
    secGeneral: "Genel ve görünüm",
    secTunnel: "Tünel ve ağ",
    secRouting: "Yönlendirme",
    secDns: "DNS ve gizlilik",
    secUpdate: "Güncelleme ve hakkında",
    secRecovery: "Acil kurtarma",
    updateChecking: "Güncellemeler kontrol ediliyor…",
    updateLatestOk: "Güncel sürüm kullanılıyor",
    updateOpenPage: "Sürüm sayfası",
    updateDownloadBtn: "İndir ve güncelle",
    updateCheckNow: "Güncellemeleri kontrol et",
    updateRetry: "Tekrar dene",
    updateLastCheck: "Son kontrol",
    updateFoundBadge: "Yeni sürüm",
    updateOkBadge: "Güncel",
    updateErrBadge: "Kontrol hatası",
    updateSidebarNew: "Yeni sürüm",
    langLabel: "Dil",
    themeLabel: "Tema",
    themeDark: "Koyu",
    themeLight: "Açık",
    accentLabel: "Vurgu Rengi",
    autostartLabel: "Sistem başlangıcında çalıştır",
    autoconnectLabel: "Açılışta otomatik bağlan",
    autoreconnectLabel: "Kopmada otomatik yeniden bağlan",
    killSwitchLabel: "Kopunca proxy ayarını koru",
    killSwitchDesc: "Yalnızca sistem proxy’sini kullanan uygulamaları etkiler. Tüm cihaz trafiğini engellemez.",
    allowLanLabel: "Yerel Ağ Paylaşımı (Allow LAN)",
    allowLanDesc: "Aynı Wi-Fi'deki cihazların bu PC üzerinden proxy kullanmasına izin verir",
    routeGlobal: "Global",
    routeSmartTr: "TR Direkt",
    routeBypass: "Özel Bypass",
    routeHintGlobal: "Tüm internet trafiği VPN tünelinden geçer.",
    routeHintSmartTr: "Türkiye (.tr) ve yerel ağlar direkt, diğerleri VPN ile gider.",
    routeHintBypass: "Aşağıdaki alan adları ve yerel ağlar VPN'i atlar.",
    bypassDomainsLabel: "Direkt gidecek alan adları / IP'ler",
    bypassAppsLabel: "VPN dışı bırakılacak uygulamalar (TUN)",
    dnsSystem: "Sistem",
    dnsCustom: "Özel",
    adblockLabel: "Reklam & İzleyici Engelle",
    adblockDesc: "Bilinen reklam ve takipçi alan adlarını DNS düzeyinde engeller",
    ipv6Label: "IPv6 Tüneli",
    repairDesc: "Takılı kalan sistem proxy veya TUN ayarlarını normal interneti bozmadan temizler.",
    repairBtn: "Ağı Onar / Sıfırla",
    diagBtn: "Bağlantı testi",
    diagBusy: "Test Ediliyor…",
    diagTunnel: "Tünel",
    diagExit: "Çıkış IP",
    diagDns: "DNS · Ayar",
    diagIpv6: "IPv6",
    logsEmpty: "Henüz log kaydı yok.",
    logsFilter: "Loglarda ara…",
    logsClear: "Temizle",
    logsCopy: "Log Kopyala",
    applyBtn: "Uygula",
    nodeTag: { meb: "MEB", direct: "Direkt", enc: "Şifreli" },
    mitm: (issuer, encrypted, hasPins) => {
      const base = encrypted
        ? `Bu ağ HTTPS trafiğini denetliyor (${issuer || "bilinmiyor"}). İç şifreleme sayesinde hedef siteler gizli kalır.`
        : `Bu ağ HTTPS trafiğini denetliyor (${issuer || "bilinmiyor"}). Tam gizlilik için XHTTP (Şifreli) seçin.`;
      return hasPins ? `${base} Telefonlarda v2rayNG için parmak izini panele girin:` : base;
    },
  },
  en: {
    navConnect: "Connect",
    navServers: "Servers",
    navAccount: "Account",
    navSettings: "Settings",
    navDiagnostics: "Diagnostics",
    accountTitle: "Account",
    accountSub: "Aether account, active devices, coupons & mobile bridge",
    accountEmptyCta: "Sign in to Aether Account",
    authTabLogin: "Sign In",
    authTabRegister: "Create Account",
    authTabRecover: "Recover",
    authUserLbl: "Username",
    authPassLbl: "Password",
    authNewPassLbl: "New Password (min 6 chars)",
    authCurPassLbl: "Current Password",
    authEmailLbl: "Email (optional)",
    authCouponLbl: "Activation / Coupon Code",
    authRecLbl: "Recovery Code (REC-XXXX-XXXX-XXXX)",
    authServerLbl: "Aether Server Host",
    authServerToggle: "Change server host",
    authShowPw: "Show",
    authHidePw: "Hide",
    authLoginBtn: "Sign In",
    authRegisterBtn: "Create Account",
    authRecoverBtn: "Reset Password & Sign In",
    authBusy: "Working…",
    acctNotSignedIn: "Not signed in",
    authModeInvite: "Invite-only mode — an activation coupon (AETH-XXXX-XXXX) is required to register.",
    authModeOpen: "Open registration — new accounts start with a trial plan automatically (coupon optional).",
    authModeClosed: "Registration is currently closed. Sign in with an existing account.",
    acctRecTitle: "Save your recovery code somewhere safe",
    acctRecDesc: "This is the only way to recover your account if you forget your password. Shown only once.",
    acctRecSaved: "I saved it",
    acctSignOut: "Sign out",
    acctDevicesLbl: "Devices",
    acctCouponTitle: "Coupon & plan upgrade",
    acctSessionsTitle: "Active devices & sessions",
    acctThisDevice: "This device",
    acctKick: "Revoke",
    acctLogoutOthers: "End other sessions",
    acctMobileTitle: "Mobile app bridge",
    acctMobileDesc: "Copy the mobile link for v2rayNG, Hiddify, or Shadowrocket. Signing out or rotating the link leaves existing VPN profiles valid. Ask the administrator to rotate the UUID to revoke them.",
    acctCopyMobile: "Copy mobile link",
    acctRotateMobile: "Rotate link",
    acctPwTitle: "Change password",
    acctRevokeOthers: "End other account sessions",
    acctPwSubmit: "Update password",
    acctExpiredMsg: "Your session was revoked or expired. Please sign in again.",
    acctStActive: "Active",
    acctStAkk: "FUP · Throttled",
    acctStQuota: "Quota Full",
    acctStExpired: "Expired",
    acctStSuspended: "Suspended",
    warpTitle: "Cloudflare WARP exit",
    warpLbl: "Use WARP for this account",
    warpDescOn: "Traffic routes via the server's WARP exit. Turn off for direct VPS IP.",
    warpDescOff: "Off for this account — traffic exits directly through the VPS IP.",
    warpDescUnavail: "Cloudflare WARP is currently disabled on the server.",
    warpPillOn: "WARP: On",
    warpPillOff: "WARP: Off",
    warpPillBusy: "WARP…",
    go: "Connect",
    busy: "Connecting…",
    up: "Connected",
    disconnect: "Disconnect",
    cancel: "Cancel",
    protected: "Protected",
    unprotected: "Not Protected",
    autoTitle: "Automatic (Best Route)",
    autoDesc: "Automatically picks the best route for your network with fallback",
    change: "Change ›",
    pick: "No node selected",
    serversTitle: "Servers",
    serversSub: "Servers, subscriptions & latency",
    settingsTitle: "Settings",
    settingsSub: "Appearance, tunnel, routing & privacy",
    diagTitle: "Diagnostics",
    diagSub: "DNS resolution, IPv6 connectivity and live logs",
    refresh: "Refresh",
    addBtn: "+ Custom node",
    fetching: "updating…",
    importLabel: "Custom node URI (vless / trojan / vmess / ss)",
    importPlaceholder: "vless://, trojan://, vmess:// or ss:// — use the Account tab for your Aether account",
    importAction: "Import",
    cancelBtn: "Cancel",
    clearSub: "Unlink legacy sub",
    clearSubConfirm: "Sure? Click again",
    empty: "No servers yet. Sign in to your Aether account to get started.",
    emptyCta: "Sign in to Aether Account",
    noMatch: "No nodes match your search.",
    searchHint: "Search nodes…",
    pingAll: "Ping all",
    pinging: "Testing…",
    fastest: "Fastest",
    fltAll: "All",
    fltFav: "Favorites",
    fltMeb: "MEB / E2E",
    fltDirect: "Direct",
    tunBtn: "Full VPN (TUN)",
    proxyBtn: "System Proxy",
    setupTun: "Enable Passwordless TUN",
    browser: "Open isolated browser",
    elevate: "Restart as Administrator",
    downLabel: "Download",
    upLabel: "Upload",
    copied: "Copied",
    unlimited: "Unlimited",
    noExpiry: "No expiry",
    expired: "Expired",
    pkgQuota: "Quota",
    pkgSpeed: "Speed limit",
    pkgExpiry: "Expires",
    pkgSpeedUnlimited: "Unlimited",
    pkgAkk: "FUP",
    pkgResetDaily: "Resets daily",
    pkgResetMonthly: "Resets monthly",
    pkgDevicesUnit: "devices",
    couponBtn: "Redeem",
    couponBusy: "Redeeming…",
    alertQuota: "Quota exhausted — access paused. Redeem a coupon or contact your admin.",
    alertExpired: "Subscription expired — redeem a coupon or renew to continue.",
    alertSuspended: "Account has been suspended by the administrator.",
    alertDeviceLimit: (u, m) => `Device limit reached (${u}/${m}). Remove an old device from the web portal.`,
    alertAkk: (sp) => `Quota reached · FUP active${sp ? ` (${sp} Mbps)` : ""}.`,
    alertQuotaNear: (pct) => `Quota usage reached ${pct}%.`,
    alertExpiryNear: (days) => (days <= 1 ? "Subscription expires in less than 1 day." : `Subscription expires in ${days} days.`),
    serverWarpDomains: "WARP · Selective",
    serverWarpAll: "WARP · All Traffic",
    serverNoticeLabel: "Server Notice",
    killSwitchActive: "Reconnecting · Only apps using the system proxy are affected",
    releaseKillSwitch: "Stop & Restore Internet",
    localPortLabel: "Local Proxy Port",
    subRefreshLabel: "Auto-refresh subscription",
    subRefreshOff: "Off",
    diagOff: "Off",
    diagFail: "Failed",
    diagLeak: "Reachable",
    diagSafe: "No response",
    mitmDetails: "Details",
    mitmHide: "Hide",
    copyPins: "Copy Pin",
    switchXh: "Use XHTTP",
    privE2e: "End-to-End Encrypted",
    privDirect: "Direct IP · Reality",
    privTls: "TLS Protected",
    privMitmSafe: "SSL Inspected · Inner E2E Active",
    privMitmWarn: "SSL Inspected · Use XHTTP",
    applyNote: "Changes apply on reconnect for an active tunnel.",
    reconnectNow: "Reconnect Now",
    secGeneral: "General & appearance",
    secTunnel: "Tunnel & network",
    secRouting: "Routing",
    secDns: "DNS & privacy",
    secUpdate: "Updates & about",
    secRecovery: "Network recovery",
    updateChecking: "Checking for updates…",
    updateLatestOk: "You're on the latest version",
    updateOpenPage: "Release page",
    updateDownloadBtn: "Download update",
    updateCheckNow: "Check for updates",
    updateRetry: "Try again",
    updateLastCheck: "Last checked",
    updateFoundBadge: "Update available",
    updateOkBadge: "Up to date",
    updateErrBadge: "Check failed",
    updateSidebarNew: "New version",
    langLabel: "Language",
    themeLabel: "Theme",
    themeDark: "Dark",
    themeLight: "Light",
    accentLabel: "Accent Color",
    autostartLabel: "Launch at system startup",
    autoconnectLabel: "Auto-connect on launch",
    autoreconnectLabel: "Auto-reconnect when dropped",
    killSwitchLabel: "Keep proxy during reconnect",
    killSwitchDesc: "Only affects apps using the system proxy. Other traffic can continue.",
    allowLanLabel: "Allow LAN Sharing",
    allowLanDesc: "Allows devices on the same Wi-Fi to use this PC as a VPN proxy",
    routeGlobal: "Global",
    routeSmartTr: "Smart TR",
    routeBypass: "Custom Bypass",
    routeHintGlobal: "All internet traffic routes through the VPN tunnel.",
    routeHintSmartTr: "Turkish (.tr) & local networks go direct; everything else uses VPN.",
    routeHintBypass: "Listed domains and local networks bypass the VPN tunnel.",
    bypassDomainsLabel: "Bypass domains / IPs",
    bypassAppsLabel: "Bypass apps (TUN process names)",
    dnsSystem: "System",
    dnsCustom: "Custom",
    adblockLabel: "Block Ads & Trackers",
    adblockDesc: "Blocks known ad and tracker domains at the DNS layer",
    ipv6Label: "IPv6 Tunnel",
    repairDesc: "Clears stuck system proxy or TUN state without disrupting normal internet.",
    repairBtn: "Repair / Reset Network",
    diagBtn: "Connection test",
    diagBusy: "Testing…",
    diagTunnel: "Tunnel",
    diagExit: "Exit IP",
    diagDns: "DNS · Setting",
    diagIpv6: "IPv6",
    logsEmpty: "No log entries yet.",
    logsFilter: "Filter logs…",
    logsClear: "Clear",
    logsCopy: "Copy Logs",
    applyBtn: "Apply",
    nodeTag: { meb: "MEB", direct: "Direct", enc: "Encrypted" },
    mitm: (issuer, encrypted, hasPins) => {
      const base = encrypted
        ? `This network inspects HTTPS (${issuer || "unknown"}). Inner encryption keeps targets private.`
        : `This network inspects HTTPS (${issuer || "unknown"}). Switch to XHTTP (Encrypted) for full privacy.`;
      return hasPins ? `${base} For v2rayNG on phones, enter this fingerprint in the panel:` : base;
    },
  },
};

const $ = (id) => document.getElementById(id);
const L = () => copy[locale];

let page = "connect";
let locale = "tr";
let theme = "dark";
const systemTheme = window.matchMedia("(prefers-color-scheme: light)");
let followSystem = localStorage.getItem("followSystem")==="1";
function resolvedTheme(){return systemTheme.matches ? "light" : "dark";}
systemTheme.addEventListener("change",()=>{ if(followSystem){theme=resolvedTheme();paint();} });
let mood = "sage";
let profiles = [];
let autoNode = true;
let selectedId = null;
let activeId = null;
let favorites = [];
let settings = {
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
  localPort: 17890,
  subRefreshHours: 12,
};
let settingsDirtyWhileRunning = false;
let killSwitchActive = false;
let cachedSparkColors = { key: "", c1: "#5eead4", c2: "#fbbf24" };

let running = false;
let busy = false;
let exitIp = "";
let latencyMs = 0;
let connectedAt = 0;
let tunMode = false;
let tunArmed = false;
let tunPasswordless = false;
let canInstallTunService = false;
let network = null;
let subscription = "";
let auth = null;
let authConfig = null;
let authSessions = [];
let authTab = "login";
let authShowPw = false;
let authBusy = false;
let warpBusy = false;
let recoveryBanner = "";
let subInfo = null;
let remoteAt = null;
let connectingNote = "";
let mitmExpanded = false;
let ipCopied = false;
let toggleSeq = 0;
let confirmClearAt = 0;
let appVersionStr = "";
let initialRouted = false;
let updateInfo = null;
let updateReleaseUrl = "";
let checkingUpdate = false;
let updateError = "";
let updateCheckedAt = "";

let nodeSearch = "";
let serverFilter = "all";
let sortByPing = false;
let pingingAll = false;
const nodePings = new Map();
let cachedLogs = [];

let downBps = 0;
let upBps = 0;
let totalDown = 0;
let totalUp = 0;
const HIST_LEN = 36;
const histDown = new Array(HIST_LEN).fill(0);
const histUp = new Array(HIST_LEN).fill(0);

function selectedProfile() {
  return profiles.find((p) => p.id === selectedId) || profiles[0] || null;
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

function fmtBytes(bytes) {
  const v = Math.max(0, Number(bytes) || 0);
  if (v < 1024 * 1024) return `${Math.round(v / 1024)} KB`;
  const mb = v / (1024 * 1024);
  if (mb < 1024) return `${mb >= 100 ? mb.toFixed(0) : mb.toFixed(1)} MB`;
  return `${(mb / 1024).toFixed(2)} GB`;
}

function fmtQuota(n) {
  const v = Math.max(0, Number(n) || 0);
  if (v === 0) return "0 GB";
  const gb = v / (1024 * 1024 * 1024);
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

// Section changes keep the existing form controls and listeners mounted.
function workspace(nav, groups, labels) {
  const container = nav.closest(".settings-scroll") || nav.nextElementSibling;
  const buttons = groups.map((cards, index) => {
    const button = document.createElement("button");
    button.type = "button";
    button.setAttribute("aria-controls", cards.map((card, n) => {
      card.id ||= nav.id + "-" + index + "-" + n;
      return card.id;
    }).join(" "));
    button.addEventListener("click", () => {
      select(index);
      container.scrollTop = 0;
    });
    nav.append(button);
    return button;
  });
  function select(index) {
    groups.forEach((cards, i) => {
      buttons[i].setAttribute("aria-pressed", String(i === index));
      for (const card of cards) card.hidden = i !== index;
    });
  }
  select(0);
  return { select, translate() {
    buttons.forEach((button, i) => {
      const text = labels[locale === "en" ? 1 : 0][i];
      if (button.textContent !== text) button.textContent = text;
    });
  }};
}

const settingsSections = workspace($("settingsSections"),
  ["secGeneral", "secTunnel", "secRouting", "secDns", "secUpdate", "secRecovery"]
    .map(id => [$(id).closest(".settings-card")]),
  [["Genel", "Tünel", "Yönlendirme", "DNS", "Güncelleme", "Onarım"],
   ["General", "Tunnel", "Routing", "DNS", "Updates", "Recovery"]]);
const accountSections = workspace($("accountSections"), [
  [document.querySelector(".acct-passport"), $("acctWarpCard"), $("acctCouponTitle").closest(".settings-card")],
  ...["acctSessionsTitle","acctMobileTitle","acctPwTitle"].map(id => [$(id).closest(".settings-card")])
], [["Genel bakış","Cihazlar","Mobil","Şifre"],["Overview","Devices","Mobile","Password"]]);

function setPage(next) {
  page = next;
  $("appShell").dataset.page = page;
  document.querySelectorAll(".nav-btn").forEach((btn) => {
    const act = btn.dataset.page === page;
    btn.classList.toggle("active", act);
    btn.setAttribute("aria-selected", String(act));
  });
  ["connect", "servers", "account", "settings", "diagnostics"].forEach((p) => {
    $(`page-${p}`).hidden = p !== page;
  });
  if (page === "diagnostics") loadLogs();
  if (page === "servers") renderServers(L());
  if (page === "account") {
    paintAccount(L());
    if (auth) loadAccountMe().catch(() => {});
    else if (!authConfig) loadAuthConfig().catch(() => {});
  }
  if (page === "connect" && running) paintTraffic();
}

function showErr(msg) {
  const raw = String(msg || "");
  const needAdmin = raw.includes("NEED_ADMIN:");
  const text = raw.replace(/^Error invoking remote method '[^']+': (Error: )?/, "").replace("NEED_ADMIN:", "");
  $("errBox").hidden = !text;
  $("err").textContent = text;
  $("elevateBtn").hidden = !(needAdmin && document.documentElement.dataset.os === "win32");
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

function drawSparkline() {
  const canvas = $("speedChart");
  if (!canvas || !running) return;
  const rect = canvas.getBoundingClientRect();
  if (rect.width <= 1 || rect.height <= 1) return;
  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  const w = Math.round(rect.width * dpr);
  const h = Math.round(rect.height * dpr);
  if (canvas.width !== w || canvas.height !== h) {
    canvas.width = w;
    canvas.height = h;
  }
  const ctx = canvas.getContext("2d");
  ctx.clearRect(0, 0, w, h);

  const colorKey = `${theme}:${mood}`;
  if (cachedSparkColors.key !== colorKey) {
    const cs = getComputedStyle(document.documentElement);
    cachedSparkColors = {
      key: colorKey,
      c1: cs.getPropertyValue("--c1").trim() || "#5eead4",
      c2: cs.getPropertyValue("--c2").trim() || "#fbbf24",
    };
  }
  const { c1, c2 } = cachedSparkColors;
  const maxVal = Math.max(256 * 1024, ...histDown, ...histUp) * 1.15;

  const plot = (arr, color, lw) => {
    const step = w / (arr.length - 1);
    ctx.beginPath();
    arr.forEach((val, i) => {
      const x = i * step;
      const y = h - 3 * dpr - (val / maxVal) * (h - 8 * dpr);
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    });
    ctx.strokeStyle = color;
    ctx.lineWidth = lw * dpr;
    ctx.stroke();
  };
  plot(histUp, c2, 1.3);
  plot(histDown, c1, 1.8);
}

function fmtSpeedLimit(info, T) {
  const spd = Number(info && info.speedLimitMbps) || 0;
  const isAkk = String((info && info.status) || "").toLowerCase() === "akk";
  if (spd > 0) {
    return {
      text: isAkk ? `${T.pkgAkk} · ${spd} Mbps` : `${spd} Mbps`,
      capText: isAkk ? `${T.pkgAkk} · ${spd} Mbps` : `≤ ${spd} Mbps`,
      limited: true,
    };
  }
  return { text: T.pkgSpeedUnlimited, capText: "", limited: false };
}

function fmtQuotaReset(info, T) {
  const r = String((info && info.quotaReset) || "").toLowerCase();
  if (r === "daily") return T.pkgResetDaily;
  if (r === "monthly") return T.pkgResetMonthly;
  return "";
}

function computePackageAlert(info, T) {
  if (!info) return null;
  const st = String(info.status || "").toLowerCase();
  if (st === "device_limit") {
    return { tone: "err", text: T.alertDeviceLimit(info.devicesUsed || 0, info.maxDevices || 0) };
  }
  if (st === "suspended") return { tone: "err", text: T.alertSuspended };
  if (st === "expired") return { tone: "err", text: T.alertExpired };
  if (st === "quota") return { tone: "err", text: T.alertQuota };
  if (st === "akk") return { tone: "warn", text: T.alertAkk(info.speedLimitMbps || 0) };

  const used = (info.upload || 0) + (info.download || 0);
  const total = info.total || 0;
  if (total > 0) {
    const pct = Math.min(100, Math.round((used / total) * 100));
    if (pct >= 85) return { tone: "warn", text: T.alertQuotaNear(pct) };
  }
  if (info.expire > 0) {
    const remMs = info.expire * 1000 - Date.now();
    if (remMs <= 0) return { tone: "err", text: T.alertExpired };
    const remDays = Math.ceil(remMs / 86400000);
    if (remDays <= 3) return { tone: "warn", text: T.alertExpiryNear(remDays) };
  }
  return null;
}

function renderQuota(T) {
  const sq = $("sidebarQuota");
  const strip = $("subStrip");
  const grid = $("pkgGrid");
  const metaWrap = $("serverMetaWrap");
  const alertBanner = $("pkgAlertBanner");
  const hasSource = Boolean(auth || subscription);
  if (!hasSource) {
    sq.hidden = true;
    strip.hidden = true;
    metaWrap.hidden = true;
    if (alertBanner) alertBanner.hidden = true;
    return;
  }
  strip.hidden = Boolean(auth) || !subscription;
  if ($("couponBtn") && !$("couponBtn").disabled) $("couponBtn").textContent = T.couponBtn;
  if (!subInfo) {
    sq.hidden = true;
    grid.hidden = true;
    metaWrap.hidden = true;
    if (alertBanner) alertBanner.hidden = true;
    if ($("pkgPlanBadge")) $("pkgPlanBadge").hidden = true;
    if ($("pkgDevicesBadge")) $("pkgDevicesBadge").hidden = true;
    $("subStripInfo").textContent = `${subscription} · ${profiles.length}`;
    return;
  }
  const used = (subInfo.upload || 0) + (subInfo.download || 0);
  const total = subInfo.total || 0;
  const pct = total > 0 ? Math.min(100, Math.round((used / total) * 100)) : 0;
  const qStr = total > 0 ? `${fmtQuota(used)} / ${fmtQuota(total)}` : `${fmtQuota(used)} / ${T.unlimited}`;
  let eStr = T.noExpiry;
  let isExpired = false;
  if (subInfo.expire > 0) {
    const ms = subInfo.expire * 1000;
    isExpired = ms < Date.now();
    eStr = isExpired ? T.expired : new Date(ms).toLocaleDateString(locale === "en" ? "en-GB" : "tr-TR");
  }
  const spd = fmtSpeedLimit(subInfo, T);
  const resetTxt = fmtQuotaReset(subInfo, T);
  const userName = String(subInfo.userName || "").trim();
  const planName = String(subInfo.plan || "").trim();
  const devUsed = Number(subInfo.devicesUsed) || 0;
  const maxDev = Number(subInfo.maxDevices) || 0;
  const barCls = pct >= 90 ? "err" : (pct >= 75 ? "warn" : "");

  // Smart package alert banner
  if (alertBanner) {
    const alert = computePackageAlert(subInfo, T);
    alertBanner.hidden = !alert;
    if (alert) {
      alertBanner.className = `banner ${alert.tone === "err" ? "err-banner" : "warn-banner"}`;
      $("pkgAlertText").textContent = alert.text;
    }
  }

  // Sidebar compact package card
  sq.hidden = false;
  const sideName = auth && auth.username ? `@${auth.username}` : userName;
  const sideLabel = [sideName, planName].filter(Boolean).join(" · ");
  $("sqUser").hidden = !sideLabel;
  $("sqUser").textContent = sideLabel;
  $("sqText").textContent = qStr;
  $("sqTrack").hidden = total <= 0;
  $("sqFill").style.width = `${pct}%`;
  $("sqFill").className = `sq-fill${barCls ? ` ${barCls}` : ""}`;
  $("sqSpeed").textContent = spd.text;
  $("sqSpeed").classList.toggle("limited", spd.limited);
  $("sqExpire").textContent = eStr;

  // Servers page package summary card
  $("subStripInfo").textContent = userName || subscription;
  if ($("pkgPlanBadge")) {
    $("pkgPlanBadge").hidden = !planName;
    $("pkgPlanBadge").textContent = planName;
  }
  if ($("pkgDevicesBadge")) {
    const showDev = maxDev > 0 || devUsed > 0;
    $("pkgDevicesBadge").hidden = !showDev;
    if (showDev) {
      $("pkgDevicesBadge").textContent = maxDev > 0
        ? `${devUsed}/${maxDev} ${T.pkgDevicesUnit}`
        : `${devUsed} ${T.pkgDevicesUnit}`;
      $("pkgDevicesBadge").classList.toggle("err", maxDev > 0 && devUsed >= maxDev);
    }
  }
  grid.hidden = false;
  $("pkgQuotaLbl").textContent = T.pkgQuota;
  $("pkgQuotaVal").textContent = qStr;
  $("pkgQuotaTrack").hidden = total <= 0;
  $("pkgQuotaFill").style.width = `${pct}%`;
  $("pkgQuotaFill").className = `pkg-fill${barCls ? ` ${barCls}` : ""}`;
  $("pkgQuotaReset").hidden = !resetTxt;
  $("pkgQuotaReset").textContent = resetTxt;

  $("pkgSpeedLbl").textContent = T.pkgSpeed;
  $("pkgSpeedVal").textContent = spd.text;
  $("pkgSpeedVal").className = `pkg-v ${spd.limited ? "warn" : "ok"}`;

  $("pkgExpiryLbl").textContent = T.pkgExpiry;
  $("pkgExpiryVal").textContent = eStr;
  $("pkgExpiryVal").className = `pkg-v${isExpired ? " err" : ""}`;

  // WARP badge + Admin notice
  const warpMode = String(subInfo.warpMode || "").toLowerCase();
  const warpTxt = (warpMode === "domains" || warpMode === "cloudflare") ? T.serverWarpDomains : (warpMode === "all" ? T.serverWarpAll : "");
  const noticeTxt = String(subInfo.notice || "").trim();
  $("serverWarpBadge").hidden = !warpTxt;
  $("serverWarpBadge").textContent = warpTxt;
  $("serverNoticeCard").hidden = !noticeTxt;
  $("serverNoticeLbl").textContent = T.serverNoticeLabel;
  $("serverNoticeTxt").textContent = noticeTxt;
  metaWrap.hidden = !warpTxt && !noticeTxt;
}

function renderServers(T) {
  const ul = $("nodes");
  ul.innerHTML = "";

  if (!profiles.length) {
    const empty = document.createElement("div");
    empty.className = "empty-state first-route";
    empty.innerHTML = `<p>${T.empty}</p><button type="button" class="btn-accent-sm">${auth ? T.addBtn : T.emptyCta}</button>`;
    empty.querySelector("button").addEventListener("click", () => {
      if (!auth) {
        setPage("account");
        return;
      }
      $("manual").hidden = false;
      $("paste").focus();
    });
    ul.appendChild(empty);
    return;
  }

  const q = nodeSearch.trim().toLowerCase();
  const favSet = new Set(favorites);

  // Pinned top AUTO card when All filter & empty search
  if (serverFilter === "all" && !q) {
    const li = document.createElement("li");
    li.className = `node-row auto-route${autoNode ? " selected" : ""}${autoNode && running ? " connected" : ""}`;
    li.innerHTML = `
      <button type="button" class="node-main">
        <span class="node-left">
          <span class="node-dot"></span>
          <span class="node-copy">
            <span class="node-name"></span>
            <span class="node-sub"></span>
          </span>
        </span>
        <span class="node-right"><span class="node-tag accent mono">AUTO</span></span>
      </button>`;
    li.querySelector(".node-name").textContent = T.autoTitle;
    li.querySelector(".node-sub").textContent = T.autoDesc;
    li.querySelector(".node-main").addEventListener("click", async () => {
      if (busy) return;
      autoNode = true;
      await window.aether.setSelection(selectedId, true);
      setPage("connect");
      paint();
      if (running) await connectCurrent();
    });
    ul.appendChild(li);
  }

  let list = profiles.filter((p) => {
    if (serverFilter === "fav" && !favSet.has(p.id)) return false;
    if (serverFilter === "meb" && !((p.meta && p.meta.net === "xhttp") || (p.meta && p.meta.encrypted))) return false;
    if (serverFilter === "direct" && !(p.meta && p.meta.net === "reality")) return false;
    if (q) {
      const hay = `${p.name} ${p.domain} ${(p.meta && p.meta.proto) || ""} ${(p.meta && p.meta.net) || ""}`.toLowerCase();
      if (!hay.includes(q)) return false;
    }
    return true;
  });

  list = list.slice().sort((a, b) => {
    const af = favSet.has(a.id) ? 0 : 1;
    const bf = favSet.has(b.id) ? 0 : 1;
    if (af !== bf) return af - bf;
    if (sortByPing) {
      const ap = nodePings.has(a.id) ? (nodePings.get(a.id) ?? 999999) : 888888;
      const bp = nodePings.has(b.id) ? (nodePings.get(b.id) ?? 999999) : 888888;
      return ap - bp;
    }
    return 0;
  });

  if (!list.length) {
    const empty = document.createElement("div");
    empty.className = "empty-state";
    empty.textContent = T.noMatch;
    ul.appendChild(empty);
    return;
  }

  const sel = selectedId || (profiles[0] && profiles[0].id);
  for (const n of list) {
    const isSel = !autoNode && n.id === sel;
    const isConn = running && n.id === activeId;
    const isFav = favSet.has(n.id);
    const tag = nodeTagInfo(n, T);
    const li = document.createElement("li");
    li.className = `node-row${isSel ? " selected" : ""}${isConn ? " connected" : ""}`;

    const mainBtn = document.createElement("button");
    mainBtn.type = "button";
    mainBtn.className = "node-main";

    let pingHtml = "";
    if (nodePings.has(n.id)) {
      const ms = nodePings.get(n.id);
      if (ms == null) pingHtml = `<span class="ping-pill err mono">×</span>`;
      else {
        const cls = ms < 90 ? "ok" : (ms < 200 ? "warn" : "err");
        pingHtml = `<span class="ping-pill ${cls} mono">${ms}ms</span>`;
      }
    } else if (pingingAll) {
      pingHtml = `<span class="ping-pill mono">…</span>`;
    }

    mainBtn.innerHTML = `
      <span class="node-left">
        <span class="node-dot"></span>
        <span class="node-copy">
          <span class="node-name"></span>
          <span class="node-sub mono"></span>
        </span>
      </span>
      <span class="node-right">
        ${pingHtml}
        <span class="node-tag${tag.accent ? " accent" : ""} mono"></span>
      </span>`;
    mainBtn.querySelector(".node-name").textContent = n.name;
    mainBtn.querySelector(".node-sub").textContent = `${(n.meta && n.meta.proto) || ""} · ${n.domain}`;
    mainBtn.querySelector(".node-tag").textContent = tag.text;

    mainBtn.addEventListener("click", async () => {
      if (busy) return;
      autoNode = false;
      selectedId = n.id;
      await window.aether.setSelection(selectedId, false);
      setPage("connect");
      paint();
      if (running && n.id !== activeId) {
        await connectNow(n.id, "exact");
      }
    });
    mainBtn.addEventListener("contextmenu", async (ev) => {
      ev.preventDefault();
      const r = await window.aether.pingOne(n.id);
      if (r) nodePings.set(r.profileId, r.latencyMs);
      renderServers(L());
    });
    li.appendChild(mainBtn);

    const favBtn = document.createElement("button");
    favBtn.type = "button";
    favBtn.className = `node-action${isFav ? " fav" : ""}`;
    favBtn.textContent = isFav ? "★" : "☆";
    favBtn.addEventListener("click", async () => {
      favorites = await window.aether.toggleFavorite(n.id);
      paint();
    });
    li.appendChild(favBtn);

    if (n.source === "local") {
      const delBtn = document.createElement("button");
      delBtn.type = "button";
      delBtn.className = "node-action del";
      delBtn.textContent = "×";
      delBtn.addEventListener("click", async () => {
        profiles = await window.aether.removeProfile(n.id);
        if (selectedId === n.id) selectedId = profiles[0] ? profiles[0].id : null;
        await window.aether.setSelection(selectedId, autoNode);
        paint();
      });
      li.appendChild(delBtn);
    }

    ul.appendChild(li);
  }
}

function paintSettings(T) {
  $("settingsTitle").textContent = T.settingsTitle;
  $("settingsSub").textContent = T.settingsSub;
  $("settingsApplyNote").textContent = T.applyNote;
  $("reconnectNowBtn").textContent = T.reconnectNow;
  $("reconnectBar").hidden = !(running && settingsDirtyWhileRunning);
  $("settingsDirtyDot").hidden = !(running && settingsDirtyWhileRunning);

  $("secGeneral").textContent = T.secGeneral;
  $("secTunnel").textContent = T.secTunnel;
  $("secRouting").textContent = T.secRouting;
  $("secDns").textContent = T.secDns;
  $("secRecovery").textContent = T.secRecovery;

  $("langLabel").textContent = T.langLabel;
  $("themeLabel").textContent = T.themeLabel;
  $("themeDark").textContent = T.themeDark;
  $("themeLight").textContent = T.themeLight;
  $("accentLabel").textContent = T.accentLabel;
  $("autostartLabel").textContent = T.autostartLabel;
  $("autoconnectLabel").textContent = T.autoconnectLabel;
  $("autoreconnectLabel").textContent = T.autoreconnectLabel;
  $("killSwitchLabel").textContent = T.killSwitchLabel;
  $("killSwitchDesc").textContent = T.killSwitchDesc;
  $("allowLanLabel").textContent = T.allowLanLabel;
  $("allowLanDesc").textContent = T.allowLanDesc;
  $("routeGlobal").textContent = T.routeGlobal;
  $("routeSmartTr").textContent = T.routeSmartTr;
  $("routeBypass").textContent = T.routeBypass;
  $("bypassDomainsLabel").textContent = T.bypassDomainsLabel;
  $("bypassAppsLabel").textContent = T.bypassAppsLabel;
  $("dnsSystem").textContent = T.dnsSystem;
  $("dnsCustom").textContent = T.dnsCustom;
  $("adblockLabel").textContent = T.adblockLabel;
  $("adblockDesc").textContent = T.adblockDesc;
  $("ipv6Label").textContent = T.ipv6Label;
  $("repairDesc").textContent = T.repairDesc;
  $("repairBtn").textContent = T.repairBtn;
  $("applyRoutingBtn").textContent = T.applyBtn;
  $("applyDnsBtn").textContent = T.applyBtn;

  $("langTr").classList.toggle("active", locale !== "en");
  $("langEn").classList.toggle("active", locale === "en");
  $("themeSystem").textContent=locale==="en"?"System":"Sistem";
  $("themeSystem").classList.toggle("active",followSystem);
  $("themeDark").classList.toggle("active", !followSystem && theme !== "light");
  $("settingsTransfer").textContent=locale==="en"?"Portable settings":"Ayar aktarımı";
  $("exportPrefs").textContent=locale==="en"?"Export":"Dışa aktar";
  $("importPrefs").textContent=locale==="en"?"Import":"İçe aktar";
  $("themeLight").classList.toggle("active", !followSystem && theme === "light");
  document.querySelectorAll("#moodPicker .swatch").forEach((s) => s.classList.toggle("active", s.dataset.mood === mood));

  $("setAutostart").checked = Boolean(settings.autostart);
  $("setAutoConnect").checked = Boolean(settings.autoConnect);
  $("setAutoReconnect").checked = settings.autoReconnect !== false;
  $("setKillSwitch").checked = Boolean(settings.killSwitch);
  $("setAllowLan").checked = Boolean(settings.allowLan);
  $("setBlockAds").checked = Boolean(settings.blockAds);
  $("setIpv6").checked = Boolean(settings.ipv6Enabled);
  $("localPortLabel").textContent = T.localPortLabel;
  $("applyPortBtn").textContent = T.applyBtn;
  if (document.activeElement !== $("setLocalPort")) $("setLocalPort").value = String(settings.localPort || 17890);
  $("subRefreshLabel").textContent = T.subRefreshLabel;
  $("subRefreshOff").textContent = T.subRefreshOff;
  document.querySelectorAll("#subRefreshGroup .seg-chip").forEach((b) => {
    b.classList.toggle("active", Number(b.dataset.hrs) === Number(settings.subRefreshHours ?? 12));
  });

  document.querySelectorAll("#mtuGroup .seg-chip").forEach((b) => {
    b.classList.toggle("active", Number(b.dataset.mtu) === Number(settings.tunMtu || 1400));
  });
  document.querySelectorAll("#routingGroup .seg-bar-btn").forEach((b) => {
    b.classList.toggle("active", b.dataset.route === (settings.routingMode || "global"));
  });
  $("routeHint").textContent = settings.routingMode === "smart_tr"
    ? T.routeHintSmartTr
    : (settings.routingMode === "bypass" ? T.routeHintBypass : T.routeHintGlobal);
  $("bypassDomainsWrap").hidden = !(settings.routingMode === "smart_tr" || settings.routingMode === "bypass");
  if (document.activeElement !== $("setBypassDomains")) $("setBypassDomains").value = settings.bypassDomains || "";
  if (document.activeElement !== $("setBypassApps")) $("setBypassApps").value = settings.bypassApps || "";

  document.querySelectorAll("#dnsGroup .seg-chip").forEach((b) => {
    b.classList.toggle("active", b.dataset.dns === (settings.dnsPreset || "cloudflare"));
  });
  $("customDnsWrap").hidden = settings.dnsPreset !== "custom";
  if (document.activeElement !== $("setCustomDns")) $("setCustomDns").value = settings.customDns || "";
}

function showAcctMsg(text, ok) {
  const el = $("acctMsg");
  if (!el) return;
  if (!text) { el.hidden = true; el.textContent = ""; return; }
  el.hidden = false;
  el.className = `acct-feedback ${ok ? "ok" : "err"}`;
  el.textContent = String(text).replace(/^Error invoking remote method '[^']+': (Error: )?/, "");
}

function paintAccount(T) {
  $("accountTitle").textContent = T.accountTitle;
  $("accountSub").textContent = T.accountSub;
  $("accountSignedDot").hidden = !auth;

  // One-time recovery code banner
  $("acctRecBanner").hidden = !recoveryBanner;
  if (recoveryBanner) {
    $("acctRecTitle").textContent = T.acctRecTitle;
    $("acctRecDesc").textContent = T.acctRecDesc;
    $("acctRecCode").textContent = recoveryBanner;
    $("acctDismissRecBtn").textContent = T.acctRecSaved;
  }

  const loggedIn = Boolean(auth && auth.username);
  if (!loggedIn) accountSections.select(0);
  $("authHeading").textContent = authTab === "login"
    ? (locale === "en" ? "Welcome back" : "Tekrar hoş geldin")
    : (authTab === "register" ? T.authTabRegister : T.authTabRecover);
  $("acctAuthCard").hidden = loggedIn;
  $("acctDashWrap").hidden = !loggedIn;

  if (!loggedIn) {
    $("authTabLogin").textContent = T.authTabLogin;
    $("authTabRegister").textContent = T.authTabRegister;
    $("authTabRecover").textContent = T.authTabRecover;
    document.querySelectorAll("#authTabs .seg-bar-btn").forEach((b) => {
      b.classList.toggle("active", b.dataset.authTab === authTab);
    });
    const mode = (authConfig && authConfig.registrationMode) || "invite";
    const regClosed = authTab === "register" && mode === "closed";
    $("acctModeNote").hidden = authTab !== "register";
    if (authTab === "register") {
      if (mode === "closed") {
        $("acctModeNote").textContent = T.authModeClosed;
        $("acctModeNote").className = "acct-mode-note err";
      } else if (mode === "open") {
        const tp = authConfig && authConfig.trialPlan;
        $("acctModeNote").textContent = tp
          ? `${T.authModeOpen} (${tp.name} · ${tp.quotaGb ? `${tp.quotaGb} GB` : T.unlimited})`
          : T.authModeOpen;
        $("acctModeNote").className = "acct-mode-note ok";
      } else {
        $("acctModeNote").textContent = T.authModeInvite;
        $("acctModeNote").className = "acct-mode-note";
      }
    }
    $("authCouponField").hidden = authTab !== "register" || regClosed;
    $("authEmailField").hidden = authTab !== "register" || regClosed;
    $("authRecField").hidden = authTab !== "recover";
    $("authCouponLbl").textContent = T.authCouponLbl;
    $("authUserLbl").textContent = T.authUserLbl;
    $("authRecLbl").textContent = T.authRecLbl;
    $("authPassLbl").textContent = authTab === "recover" ? T.authNewPassLbl : T.authPassLbl;
    $("authEmailLbl").textContent = T.authEmailLbl;
    $("authServerLbl").textContent = T.authServerLbl;
    $("authServerToggleBtn").textContent = T.authServerToggle;
    $("authTogglePwBtn").textContent = authShowPw ? T.authHidePw : T.authShowPw;
    $("authPassIn").type = authShowPw ? "text" : "password";
    $("authSubmitBtn").disabled = authBusy || regClosed;
    $("authSubmitBtn").textContent = authBusy
      ? T.authBusy
      : (authTab === "register" ? T.authRegisterBtn : (authTab === "recover" ? T.authRecoverBtn : T.authLoginBtn));
    return;
  }

  const displayName = auth.name || auth.username;
  $("acctName").textContent = displayName;
  if ($("acctAvatar")) {
    const parts = String(displayName || "A").trim().split(/\s+/).filter(Boolean);
    $("acctAvatar").textContent = parts.length >= 2
      ? (parts[0][0] + parts[1][0]).toUpperCase()
      : String(parts[0] || "A").slice(0, 2).toUpperCase();
  }
  $("acctHandle").textContent = `@${auth.username}`;
  $("acctServerMeta").textContent = auth.email ? `${auth.server} · ${auth.email}` : auth.server;
  $("acctRefreshBtn").textContent = authBusy ? T.fetching : T.refresh;
  $("acctLogoutBtn").textContent = T.acctSignOut;

  const info = subInfo || {};
  const planName = String(info.plan || "").trim();
  $("acctPlanPill").hidden = !planName;
  $("acctPlanPill").textContent = planName;

  const st = String(info.status || "active").toLowerCase();
  const stMap = {
    active: [T.acctStActive, ""],
    akk: [T.acctStAkk, "warn"],
    quota: [T.acctStQuota, "err"],
    expired: [T.acctStExpired, "err"],
    suspended: [T.acctStSuspended, "err"],
  };
  const [stLbl, stCls] = stMap[st] || [st || T.acctStActive, ""];
  $("acctStatusPill").textContent = stLbl;
  $("acctStatusPill").className = `acct-status-pill${stCls ? ` ${stCls}` : ""}`;

  const used = (info.upload || 0) + (info.download || 0);
  const total = info.total || 0;
  const pct = total > 0 ? Math.min(100, Math.round((used / total) * 100)) : 0;
  $("acctQuotaVal").textContent = total > 0
    ? `${fmtQuota(used)} / ${fmtQuota(total)} (%${pct})`
    : `${fmtQuota(used)} / ${T.unlimited}`;
  $("acctQuotaReset").textContent = fmtQuotaReset(info, T);
  $("acctQuotaTrack").hidden = total <= 0;
  $("acctQuotaFill").style.width = `${pct}%`;
  $("acctQuotaFill").className = `pkg-fill${pct >= 90 ? " err" : (pct >= 75 ? " warn" : "")}`;

  const spd = fmtSpeedLimit(info, T);
  $("acctSpeedLbl").textContent = T.pkgSpeed;
  $("acctSpeedVal").textContent = spd.text;
  $("acctSpeedVal").className = `acct-metric-v mono ${spd.limited ? "warn" : "ok"}`;

  let eStr = T.noExpiry;
  let isExpired = false;
  if (info.expire > 0) {
    const ms = info.expire * 1000;
    isExpired = ms < Date.now();
    eStr = isExpired ? T.expired : new Date(ms).toLocaleDateString(locale === "en" ? "en-GB" : "tr-TR");
  }
  $("acctExpiryLbl").textContent = T.pkgExpiry;
  $("acctExpiryVal").textContent = eStr;
  $("acctExpiryVal").className = `acct-metric-v mono${isExpired ? " err" : ""}`;

  const devUsed = Number(info.devicesUsed) || authSessions.length || 0;
  const maxDev = Number(info.maxDevices) || 0;
  $("acctDevicesLbl").textContent = T.acctDevicesLbl;
  $("acctDevicesVal").textContent = maxDev > 0 ? `${devUsed} / ${maxDev}` : `${devUsed} / ∞`;
  $("acctDevicesVal").className = `acct-metric-v mono${maxDev > 0 && devUsed >= maxDev ? " err" : ""}`;

  $("acctCouponTitle").textContent = T.acctCouponTitle;
  $("acctCouponBtn").textContent = T.couponBtn;

  const warpAvail = Boolean(
    (info.serverWarpMode && info.serverWarpMode !== "off")
    || (info.warpMode && info.warpMode !== "off"),
  );
  const warpUserOn = info.warpEnabled !== false;
  const warpEffOn = warpAvail && warpUserOn;
  $("acctWarpTitle").textContent = T.warpTitle;
  $("acctWarpLbl").textContent = T.warpLbl;
  $("acctWarpToggle").checked = warpUserOn;
  $("acctWarpToggle").disabled = !warpAvail || warpBusy;
  if (!warpAvail) {
    $("acctWarpBadge").textContent = T.warpPillOff;
    $("acctWarpBadge").className = "acct-status-pill warn";
    $("acctWarpDesc").textContent = T.warpDescUnavail;
  } else if (warpBusy) {
    $("acctWarpBadge").textContent = T.warpPillBusy;
    $("acctWarpBadge").className = "acct-status-pill warn";
  } else if (warpEffOn) {
    $("acctWarpBadge").textContent = T.warpPillOn;
    $("acctWarpBadge").className = "acct-status-pill";
    $("acctWarpDesc").textContent = T.warpDescOn;
  } else {
    $("acctWarpBadge").textContent = T.warpPillOff;
    $("acctWarpBadge").className = "acct-status-pill warn";
    $("acctWarpDesc").textContent = T.warpDescOff;
  }
  $("acctSessionsTitle").textContent = `${T.acctSessionsTitle} (${authSessions.length})`;
  $("acctLogoutOthersBtn").textContent = T.acctLogoutOthers;
  $("acctLogoutOthersBtn").hidden = !authSessions.some((s) => !s.current);

  const list = $("acctSessionsList");
  list.innerHTML = "";
  if (!authSessions.length) {
    const d = document.createElement("div");
    d.className = "set-desc";
    d.textContent = "—";
    list.appendChild(d);
  } else {
    const devSvg = (client) => {
      const c = String(client || "").toLowerCase();
      if (c.includes("web")) return '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><circle cx="10" cy="10" r="7.5"/><line x1="2.8" y1="10" x2="17.2" y2="10"/><path d="M10 2.5a11 11 0 0 1 0 15M10 2.5a11 11 0 0 0 0 15"/></svg>';
      if (c.includes("mobile") || c.includes("android") || c.includes("ios")) return '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><rect x="5.5" y="2.5" width="9" height="15" rx="2"/><line x1="9" y1="14.5" x2="11" y2="14.5"/></svg>';
      return '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><rect x="2.5" y="3.5" width="15" height="10" rx="1.8"/><line x1="7" y1="16.5" x2="13" y2="16.5"/><line x1="10" y1="13.5" x2="10" y2="16.5"/></svg>';
    };
    for (const s of authSessions) {
      const row = document.createElement("div");
      row.className = `acct-ses-row${s.current ? " current" : ""}`;
      const left = document.createElement("div");
      left.className = "acct-ses-left";
      const ico = document.createElement("div");
      ico.className = "acct-ses-ico";
      ico.setAttribute("aria-hidden", "true");
      ico.innerHTML = devSvg(s.client);
      const copyWrap = document.createElement("div");
      const nameDiv = document.createElement("div");
      nameDiv.className = "acct-ses-name";
      nameDiv.textContent = s.deviceName || "Cihaz";
      if (s.current) {
        const pill = document.createElement("span");
        pill.className = "acct-status-pill";
        pill.textContent = T.acctThisDevice;
        nameDiv.appendChild(pill);
      }
      const subDiv = document.createElement("div");
      subDiv.className = "acct-ses-sub mono";
      const ts = String(s.lastUsedAt || "").slice(0, 16).replace("T", " ");
      subDiv.textContent = [s.client || "", ts].filter(Boolean).join("  ");
      copyWrap.appendChild(nameDiv);
      copyWrap.appendChild(subDiv);
      left.appendChild(ico);
      left.appendChild(copyWrap);
      row.appendChild(left);
      if (!s.current) {
        const btn = document.createElement("button");
        btn.type = "button";
        btn.className = "btn-danger-sm";
        btn.textContent = T.acctKick;
        btn.addEventListener("click", async () => {
          try {
            const res = await window.aether.accountRevokeSession(s.id);
            authSessions = (res && res.sessions) || [];
            showAcctMsg("Oturum sonlandırıldı.", true);
            paint();
          } catch (e) {
            showAcctMsg(e.message || String(e), false);
          }
        });
        row.appendChild(btn);
      }
      list.appendChild(row);
    }
  }

  $("acctMobileTitle").textContent = T.acctMobileTitle;
  $("acctMobileDesc").textContent = T.acctMobileDesc;
  $("acctMobileUrl").textContent = auth.mobileSubUrl || "—";
  $("acctCopyMobileBtn").textContent = T.acctCopyMobile;
  $("acctRotateMobileBtn").textContent = T.acctRotateMobile;

  $("acctPwTitle").textContent = T.acctPwTitle;
  $("acctCurPwLbl").textContent = T.authCurPassLbl;
  $("acctNewPwLbl").textContent = T.authNewPassLbl;
  $("acctRevokeOthersLbl").textContent = T.acctRevokeOthers;
  $("acctPwSubmitBtn").textContent = T.acctPwSubmit;
}

async function loadAuthConfig() {
  try {
    authConfig = await window.aether.authConfig($("authServerIn").value);
    paintAccount(L());
  } catch { /* sessiz */ }
}

async function loadAccountMe() {
  if (!auth) return;
  try {
    const res = await window.aether.accountMe();
    if (res) {
      if (res.auth) auth = res.auth;
      if (res.subInfo) subInfo = res.subInfo;
      if (Array.isArray(res.sessions)) authSessions = res.sessions;
      paint();
    }
  } catch { /* sessiz */ }
}

async function runCheckUpdate() {
  if (checkingUpdate) return;
  checkingUpdate = true;
  updateError = "";
  paint();
  try {
    const res = await window.aether.checkUpdate();
    if (res && res.current) appVersionStr = res.current;
    if (res && res.releaseUrl) updateReleaseUrl = res.releaseUrl;
    if (res && res.ok) {
      updateInfo = res.update || null;
      updateError = "";
    } else {
      updateInfo = null;
      updateError = (res && res.error) || "Güncelleme sunucusuna ulaşılamadı";
    }
    updateCheckedAt = new Date().toLocaleTimeString(locale === "en" ? "en-GB" : "tr-TR", {
      hour: "2-digit",
      minute: "2-digit",
    });
  } catch (e) {
    updateInfo = null;
    updateError = String((e && e.message) || e).replace(/^Error invoking remote method '[^']+': (Error: )?/, "");
  } finally {
    checkingUpdate = false;
    paint();
  }
}

function paintUpdate(T) {
  const sbBtn = $("sidebarUpdateBtn");
  if (sbBtn) {
    sbBtn.hidden = !updateInfo;
    if (updateInfo) sbBtn.textContent = `${T.updateSidebarNew} · v${updateInfo.latest}`;
  }

  $("secUpdate").textContent = T.secUpdate;
  $("updVerBadge").textContent = appVersionStr ? `v${appVersionStr}` : "";

  const pill = $("updStatePill");
  if (checkingUpdate) {
    pill.textContent = T.updateChecking;
    pill.className = "acct-status-pill warn";
  } else if (updateInfo) {
    pill.textContent = T.updateFoundBadge;
    pill.className = "acct-status-pill";
  } else if (updateError) {
    pill.textContent = T.updateErrBadge;
    pill.className = "acct-status-pill err";
  } else {
    pill.textContent = T.updateOkBadge;
    pill.className = "acct-status-pill";
  }

  $("updNewWrap").hidden = !updateInfo;
  $("updIdleWrap").hidden = Boolean(updateInfo);

  if (updateInfo) {
    $("updVerDiff").textContent = `v${updateInfo.current || appVersionStr} → v${updateInfo.latest}`;
    const hasAsset = Boolean(updateInfo.assetName);
    $("updAssetBadge").hidden = !hasAsset;
    if (hasAsset) $("updAssetBadge").textContent = updateInfo.assetName;
    const notes = String(updateInfo.notes || "").trim();
    $("updNotesBox").hidden = !notes;
    $("updNotesBox").textContent = notes;
    $("updDownloadBtn").textContent = T.updateDownloadBtn;
    $("updReleaseBtn").textContent = T.updateOpenPage;
  } else {
    $("updErrBox").hidden = !updateError;
    $("updErrBox").textContent = updateError;
    $("updStatusText").hidden = Boolean(updateError);
    $("updStatusText").textContent = checkingUpdate
      ? T.updateChecking
      : (updateCheckedAt ? `${T.updateLatestOk} · ${T.updateLastCheck}: ${updateCheckedAt}` : T.updateLatestOk);
    $("updCheckBtn").disabled = checkingUpdate;
    $("updCheckBtn").textContent = checkingUpdate
      ? T.updateChecking
      : (updateError ? T.updateRetry : T.updateCheckNow);
    $("updOpenPageBtn").textContent = T.updateOpenPage;
  }
}

function paintTraffic() {
  if (page !== "connect") return;
  $("downSpeed").textContent = fmtSpeed(downBps);
  $("upSpeed").textContent = fmtSpeed(upBps);
  $("downSession").textContent = fmtBytes(totalDown);
  $("upSession").textContent = fmtBytes(totalUp);
  drawSparkline();
}

function paint() {
  const T = L();
  settingsSections.translate();
  accountSections.translate();
  $("logsHeading").textContent = locale === "en" ? "Logs" : "Loglar";
  const ap = activeProfile();
  const state = busy ? "busy" : (running ? "up" : "down");

  document.documentElement.lang = locale;
  document.documentElement.dataset.theme = theme;
  document.documentElement.dataset.mood = mood;
  $("appShell").dataset.state = state;

  // Sidebar labels & counts
  $("navConnect").textContent = T.navConnect;
  $("navServers").textContent = T.navServers;
  $("navAccount").textContent = T.navAccount;
  $("navSettings").textContent = T.navSettings;
  $("navDiagnostics").textContent = T.navDiagnostics;
  $("accountSignedDot").hidden = !auth;
  $("sidebarSigninBtn").hidden = Boolean(auth || subscription);
  $("sidebarSigninTxt").textContent = T.acctNotSignedIn;
  $("serverCount").textContent = String(profiles.length);
  $("serverCount").hidden = profiles.length === 0;
  $("sidebarStatusTxt").textContent = busy ? T.busy : (running ? T.protected : T.unprotected);

  // Kill Switch banner
  $("killSwitchBanner").hidden = !killSwitchActive;
  if (killSwitchActive) {
    $("killSwitchText").textContent = T.killSwitchActive;
    $("releaseKsBtn").textContent = T.releaseKillSwitch;
  }

  // MITM notice
  const mitm = Boolean(network && network.mitm);
  const isEnc = Boolean(ap && ap.meta && ap.meta.encrypted);
  $("netNotice").hidden = !mitm;
  if (mitm) {
    const pins = (network && network.pins) || [];
    $("mitmSummary").textContent = isEnc ? T.privMitmSafe : T.privMitmWarn;
    $("netNoticeToggle").textContent = mitmExpanded ? T.mitmHide : T.mitmDetails;
    $("mitmDetails").hidden = !mitmExpanded;
    $("netNoticeText").textContent = T.mitm(network.issuer, isEnc, pins.length > 0);
    $("mitmPinRow").hidden = !pins.length;
    $("netPins").textContent = pins.join("\n");
    $("copyPins").textContent = T.copyPins;
    $("switchXhBtn").hidden = isEnc || !profiles.some((x) => x.meta && x.meta.net === "xhttp");
    $("switchXhBtn").textContent = T.switchXh;
  }

  // Page 1: Connect
  let statusLine = T.unprotected;
  if (busy) statusLine = connectingNote || T.busy;
  else if (running) {
    const isReal = Boolean(ap && ap.meta && ap.meta.net === "reality");
    const enc = isReal ? T.privDirect : (isEnc ? T.privE2e : T.privTls);
    statusLine = `${T.protected} · ${enc} · ${fmtDuration(connectedAt)}`;
  }
  $("statusPillText").textContent = statusLine;
  $("statusWord").textContent = busy ? T.busy : (running ? T.up : T.go);
  $("go").setAttribute("aria-label", busy ? T.cancel : (running ? T.disconnect : T.go));
  $("powerSub").hidden = !busy;
  $("powerSub").textContent = T.cancel;

  const hasProfiles = profiles.length > 0;
  $("activeServerCard").hidden = !hasProfiles;
  $("emptyHeroCta").hidden = hasProfiles;
  $("emptyHeroCta").textContent = auth ? T.emptyCta : T.accountEmptyCta;
  $("changeServerLabel").textContent = T.change;

  if (hasProfiles) {
    if (autoNode) {
      $("activeNode").textContent = T.autoTitle;
      $("activeNodeSub").textContent = running && ap ? `${ap.name} · ${ap.meta.proto}` : T.autoDesc;
      $("activeNodeBadge").textContent = "AUTO";
    } else {
      const sp = selectedProfile();
      $("activeNode").textContent = sp ? sp.name : T.pick;
      $("activeNodeSub").textContent = sp ? `${sp.meta.proto} · ${sp.domain}` : "";
      const ms = sp && nodePings.get(sp.id);
      $("activeNodeBadge").textContent = ms ? `${ms}ms` : (sp ? nodeTagInfo(sp, T).text : "");
    }
  }

  $("modeTun").textContent = T.tunBtn;
  $("modeProxy").textContent = T.proxyBtn;
  $("modeTun").classList.toggle("on", tunMode);
  $("modeProxy").classList.toggle("on", !tunMode);
  $("modeTun").setAttribute("aria-pressed", String(tunMode));
  $("modeProxy").setAttribute("aria-pressed", String(!tunMode));
  $("modeSwitch").dataset.active = tunMode ? "tun" : "proxy";
  $("setupTunBtn").hidden = !(canInstallTunService && !tunPasswordless);
  $("setupTunBtn").textContent = T.setupTun;
  $("launchBrowserBtn").hidden = !(!tunMode && running);
  $("launchBrowserBtn").textContent = T.browser;

  const cwAvail = Boolean(
    auth && subInfo && (
      (subInfo.serverWarpMode && subInfo.serverWarpMode !== "off")
      || (subInfo.warpMode && subInfo.warpMode !== "off")
    ),
  );
  const cwBtn = $("connectWarpBtn");
  if (cwBtn) {
    cwBtn.hidden = !cwAvail;
    if (cwAvail) {
      const cwOn = subInfo.warpEnabled !== false;
      cwBtn.classList.toggle("on", cwOn);
      cwBtn.setAttribute("aria-pressed", String(cwOn));
      cwBtn.disabled = warpBusy;
      $("connectWarpLabel").textContent = warpBusy
        ? T.warpPillBusy
        : (cwOn ? T.warpPillOn : T.warpPillOff);
    }
  }

  // Connected telemetry (ONLY visible while running!)
  $("telemetryCard").hidden = !running;
  if (running) {
    $("ipValue").textContent = ipCopied ? T.copied : (exitIp || "—");
    $("pingValue").textContent = latencyMs > 0 ? `${latencyMs} ms` : "—";
    const cap = subInfo ? fmtSpeedLimit(subInfo, T) : { limited: false, capText: "" };
    $("speedCapBadge").hidden = !cap.limited;
    $("speedCapBadge").textContent = cap.capText;
    $("downLabel").textContent = T.downLabel;
    $("upLabel").textContent = T.upLabel;
    paintTraffic();
  }

  // Page 2: Servers
  $("serversTitle").textContent = T.serversTitle;
  $("fetchHint").textContent = (auth && auth.username ? `@${auth.username} · ${auth.server}` : "") || subscription || T.serversSub;
  $("reload").textContent = T.refresh;
  $("manualToggle").textContent = T.addBtn;
  $("importLabel").textContent = T.importLabel;
  $("paste").placeholder = T.importPlaceholder;
  $("cancelImport").textContent = T.cancelBtn;
  $("add").textContent = T.importAction;
  $("clearSubBtn").textContent = Date.now() < confirmClearAt ? T.clearSubConfirm : T.clearSub;
  $("nodeSearch").placeholder = T.searchHint;
  $("pingAllBtn").textContent = pingingAll ? T.pinging : T.pingAll;
  $("fastestBtn").textContent = T.fastest;
  $("sortPingBtn").classList.toggle("active", sortByPing);
  $("fltAll").textContent = T.fltAll;
  $("fltFav").textContent = favorites.length ? `${T.fltFav} (${favorites.length})` : T.fltFav;
  $("fltMeb").textContent = T.fltMeb;
  $("fltDirect").textContent = T.fltDirect;
  document.querySelectorAll("#filterRow .seg-chip").forEach((b) => {
    b.classList.toggle("active", b.dataset.filter === serverFilter);
  });
  $("serversControls").hidden = !hasProfiles;

  renderQuota(T);
  if (page === "servers") renderServers(T);
  if (page === "account") paintAccount(T);
  paintSettings(T);
  paintUpdate(T);

  // Page 4: Diagnostics
  $("diagTitle").textContent = T.diagTitle;
  $("diagSub").textContent = T.diagSub;
  $("runDiagBtn").textContent = T.diagBtn;
  $("diagTunnelLbl").textContent = T.diagTunnel;
  $("diagExitLbl").textContent = T.diagExit;
  $("diagDnsLbl").textContent = T.diagDns;
  $("diagIpv6Lbl").textContent = T.diagIpv6;
  $("logFilter").placeholder = T.logsFilter;
  $("clearLogsBtn").textContent = T.logsClear;
  $("copyLogsBtn").textContent = T.logsCopy;
}

function renderLogs() {
  const box = $("logsBox");
  const q = $("logFilter").value.trim().toLowerCase();
  const lines = q ? cachedLogs.filter((l) => l.toLowerCase().includes(q)) : cachedLogs;
  box.innerHTML = "";
  if (!lines.length) {
    box.textContent = L().logsEmpty;
    return;
  }
  const frag = document.createDocumentFragment();
  for (const line of lines.slice(-300)) {
    const div = document.createElement("div");
    const low = line.toLowerCase();
    div.className = `log-line${/error|fatal|failed|err\]/.test(low) ? " err" : (/warn|timeout|retry/.test(low) ? " warn" : "")}`;
    div.textContent = line;
    frag.appendChild(div);
  }
  box.appendChild(frag);
  box.scrollTop = box.scrollHeight;
}

async function loadLogs() {
  try {
    cachedLogs = await window.aether.getLogs();
  } catch {
    cachedLogs = [];
  }
  renderLogs();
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
  if (typeof s.killSwitchActive !== "undefined") killSwitchActive = Boolean(s.killSwitchActive);
  if (typeof s.tunPasswordless !== "undefined") tunPasswordless = Boolean(s.tunPasswordless);
  if (typeof s.canInstallTunService !== "undefined") canInstallTunService = Boolean(s.canInstallTunService);
  if (s.network !== undefined) network = s.network;
  if (s.subscription !== undefined) subscription = s.subscription;
  if (s.auth !== undefined) auth = s.auth;
  if (s.subInfo !== undefined) subInfo = s.subInfo;
  if (s.remoteAt !== undefined) remoteAt = s.remoteAt;
  if (s.connectingNote !== undefined) connectingNote = s.connectingNote || "";
  if (!wasRunning && running) settingsDirtyWhileRunning = false;
  if (wasRunning && !running) {
    downBps = 0; upBps = 0; totalDown = 0; totalUp = 0;
    histDown.fill(0); histUp.fill(0);
  }
}

async function connectNow(targetId, mode) {
  const mySeq = ++toggleSeq;
  showErr(null);
  connectingNote = "";
  busy = true;
  settingsDirtyWhileRunning = false;
  paint();
  try {
    const res = await window.aether.connect(targetId, mode);
    if (mySeq !== toggleSeq) return;
    applyState(res);
  } catch (e) {
    if (mySeq !== toggleSeq) return;
    if (!String(e.message || "").includes("iptal edildi")) showErr(e.message || String(e));
    running = false;
  } finally {
    if (mySeq === toggleSeq) {
      busy = false;
      connectingNote = "";
      paint();
    }
  }
}

async function connectCurrent() {
  if (!profiles.length) {
    setPage("servers");
    $("manual").hidden = false;
    return;
  }
  if (autoNode) {
    await connectNow("__auto__", "auto");
  } else {
    const sp = selectedProfile();
    await connectNow(sp ? sp.id : "__auto__", sp ? "exact" : "auto");
  }
}

async function toggleConnect() {
  showErr(null);
  if (busy || running) {
    toggleSeq += 1;
    busy = false;
    running = false;
    paint();
    try { applyState(await window.aether.disconnect()); } catch { /* ok */ }
    paint();
    return;
  }
  await connectCurrent();
}

async function updateSettings(patch, affectsCore = true) {
  settings = await window.aether.saveSettings(Object.assign({}, settings, patch));
  if (running && affectsCore) settingsDirtyWhileRunning = true;
  paint();
}

async function refresh() {
  const s = await window.aether.state();
  locale = s.locale || locale;
  theme = followSystem ? resolvedTheme() : s.theme || theme;
  mood = s.mood || mood;
  profiles = s.profiles || [];
  autoNode = s.autoNode !== false;
  favorites = Array.isArray(s.favorites) ? s.favorites : [];
  if (s.settings) settings = Object.assign({}, settings, s.settings);
  if (s.selectedId && profiles.some((p) => p.id === s.selectedId)) selectedId = s.selectedId;
  else if (!selectedId && profiles[0]) selectedId = profiles[0].id;
  applyState(s);
  if (s.platform) document.documentElement.dataset.os = s.platform;
  if (s.version) appVersionStr = s.version;
  $("versionTag").textContent = appVersionStr ? `v${appVersionStr}` : "";
  if (!initialRouted) {
    initialRouted = true;
    if (!auth && !profiles.length) setPage("account");
  }
  paint();
}

// Navigation
document.querySelectorAll(".nav-btn").forEach((btn) => {
  btn.addEventListener("click", () => setPage(btn.dataset.page));
});

// Connect page bindings
$("go").addEventListener("click", toggleConnect);
$("activeServerCard").addEventListener("click", () => setPage("servers"));
$("emptyHeroCta").addEventListener("click", () => {
  if (!auth) {
    setPage("account");
    return;
  }
  setPage("servers");
  $("manual").hidden = false;
  $("paste").focus();
});
$("modeTun").addEventListener("click", async () => {
  if (busy) return;
  if (running) { busy = true; paint(); }
  try { applyState(await window.aether.setTun(true)); } catch (e) { showErr(e.message); }
  finally { busy = false; paint(); }
});
$("modeProxy").addEventListener("click", async () => {
  if (busy) return;
  if (running) { busy = true; paint(); }
  try { applyState(await window.aether.setTun(false)); } catch (e) { showErr(e.message); }
  finally { busy = false; paint(); }
});
async function toggleUserWarp(nextEnabled) {
  if (warpBusy || !auth) return;
  warpBusy = true;
  if (subInfo) subInfo.warpEnabled = Boolean(nextEnabled);
  paint();
  try {
    const res = await window.aether.accountSetWarp(Boolean(nextEnabled));
    if (res) {
      if (res.auth) auth = res.auth;
      if (res.subInfo) subInfo = res.subInfo;
      if (Array.isArray(res.sessions)) authSessions = res.sessions;
    }
    showAcctMsg(
      nextEnabled ? "Cloudflare WARP açıldı." : "Cloudflare WARP kapatıldı (direkt VPS çıkışı).",
      true,
    );
  } catch (e) {
    if (subInfo) subInfo.warpEnabled = !nextEnabled;
    showAcctMsg(e.message || String(e), false);
    if (page === "connect") showErr(e.message || String(e));
  } finally {
    warpBusy = false;
    paint();
  }
}
$("connectWarpBtn").addEventListener("click", () => {
  const cur = subInfo ? subInfo.warpEnabled !== false : true;
  toggleUserWarp(!cur);
});
$("acctWarpToggle").addEventListener("change", (e) => {
  toggleUserWarp(e.target.checked);
});
$("setupTunBtn").addEventListener("click", async () => {
  try { applyState(await window.aether.installTunService()); } catch (e) { showErr(e.message); }
  paint();
});
$("launchBrowserBtn").addEventListener("click", async () => {
  const r = await window.aether.launchBrowser();
  if (r && !r.ok && r.error) showErr(r.error);
});
$("ipBadge").addEventListener("click", async () => {
  if (!exitIp) return;
  await window.aether.copy(exitIp);
  ipCopied = true;
  $("ipValue").textContent = L().copied;
  setTimeout(() => { ipCopied = false; $("ipValue").textContent = exitIp || "—"; }, 1300);
});
$("sidebarQuota").addEventListener("click", () => { accountSections.select(0); setPage(auth ? "account" : "servers"); });
$("sidebarSigninBtn").addEventListener("click", () => setPage("account"));
$("sidebarUpdateBtn").addEventListener("click", () => {
  setPage("settings");
  $("settingsSections").children[4].click();
});
$("updCheckBtn").addEventListener("click", () => runCheckUpdate());
$("updDownloadBtn").addEventListener("click", () => {
  const url = (updateInfo && (updateInfo.downloadUrl || updateInfo.releaseUrl)) || updateReleaseUrl;
  window.aether.openReleasePage(url);
});
$("updReleaseBtn").addEventListener("click", () => {
  window.aether.openReleasePage((updateInfo && updateInfo.releaseUrl) || updateReleaseUrl);
});
$("updOpenPageBtn").addEventListener("click", () => {
  window.aether.openReleasePage((updateInfo && updateInfo.releaseUrl) || updateReleaseUrl);
});

// Banners
$("releaseKsBtn").addEventListener("click", async () => {
  showErr(null);
  try { applyState(await window.aether.disconnect()); } catch { /* ok */ }
  paint();
});
$("errClose").addEventListener("click", () => showErr(null));
$("elevateBtn").addEventListener("click", () => window.aether.relaunchAdmin());
$("netNoticeToggle").addEventListener("click", () => { mitmExpanded = !mitmExpanded; paint(); });
$("copyPins").addEventListener("click", () => {
  if (network && network.pins) window.aether.copy(network.pins.join("\n"));
});
$("switchXhBtn").addEventListener("click", async () => {
  const xh = profiles.find((p) => p.meta && p.meta.net === "xhttp");
  if (!xh || busy) return;
  autoNode = false;
  selectedId = xh.id;
  await window.aether.setSelection(selectedId, false);
  paint();
  if (running) await connectNow(xh.id, "exact");
});

// Servers page bindings
$("manualToggle").addEventListener("click", () => {
  $("manual").hidden = !$("manual").hidden;
  if (!$("manual").hidden) $("paste").focus();
});
$("cancelImport").addEventListener("click", () => { $("manual").hidden = true; });
$("add").addEventListener("click", async () => {
  showErr(null);
  const raw = ($("paste").value || "").trim();
  if (!auth && /^AETH-[A-Z0-9]{4}-[A-Z0-9]{4}$/i.test(raw)) {
    $("paste").value = "";
    $("manual").hidden = true;
    authTab = "register";
    $("authCouponIn").value = raw.toUpperCase();
    setPage("account");
    showAcctMsg("Kupon kodu kayıt formuna aktarıldı — kullanıcı adı ve şifre belirleyerek hesabınızı oluşturun.", true);
    return;
  }
  try {
    profiles = await window.aether.addProfile(raw);
    $("paste").value = "";
    $("manual").hidden = true;
    await refresh();
  } catch (e) {
    showErr(e.message || String(e));
  }
});
$("reload").addEventListener("click", async () => {
  showErr(null);
  try {
    const r = await window.aether.refreshVlist();
    if (r && r.profiles) profiles = r.profiles;
    await refresh();
  } catch (e) {
    showErr(e.message || String(e));
  }
});
$("clearSubBtn").addEventListener("click", async () => {
  if (Date.now() >= confirmClearAt) {
    confirmClearAt = Date.now() + 3000;
    paint();
    setTimeout(() => { if (Date.now() >= confirmClearAt) paint(); }, 3050);
    return;
  }
  confirmClearAt = 0;
  const r = await window.aether.clearSubscription();
  profiles = r.profiles || [];
  subscription = "";
  subInfo = null;
  paint();
});
const runCouponRedeem = async () => {
  const input = $("couponInput");
  const btn = $("couponBtn");
  const msg = $("couponMsg");
  const code = (input.value || "").trim().toUpperCase();
  if (!code) return;
  btn.disabled = true;
  btn.textContent = L().couponBusy;
  msg.hidden = false;
  msg.className = "coupon-msg";
  msg.textContent = "…";
  try {
    const res = await window.aether.redeemCoupon(code);
    input.value = "";
    msg.className = "coupon-msg ok";
    msg.textContent = (res && res.message) || "OK";
    await refresh();
  } catch (e) {
    msg.className = "coupon-msg err";
    msg.textContent = String((e && e.message) || e).replace(/^Error invoking remote method '[^']+': (Error: )?/, "");
  } finally {
    btn.disabled = false;
    btn.textContent = L().couponBtn;
  }
};
if ($("couponBtn")) $("couponBtn").addEventListener("click", runCouponRedeem);
if ($("couponInput")) {
  $("couponInput").addEventListener("keydown", (e) => {
    if (e.key === "Enter") { e.preventDefault(); runCouponRedeem(); }
  });
}
$("nodeSearch").addEventListener("input", (e) => { nodeSearch = e.target.value; renderServers(L()); });
$("pingAllBtn").addEventListener("click", async () => {
  if (pingingAll || !profiles.length) return;
  pingingAll = true;
  paint();
  try {
    const res = await window.aether.pingAll();
    for (const r of res || []) nodePings.set(r.profileId, r.latencyMs);
  } finally {
    pingingAll = false;
    paint();
  }
});
$("fastestBtn").addEventListener("click", async () => {
  if (!profiles.length || busy) return;
  if (nodePings.size === 0) {
    pingingAll = true;
    paint();
    try {
      const res = await window.aether.pingAll();
      for (const r of res || []) nodePings.set(r.profileId, r.latencyMs);
    } finally {
      pingingAll = false;
      paint();
    }
  }
  let best = null;
  for (const p of profiles) {
    const ms = nodePings.get(p.id);
    if (ms != null && (!best || ms < best.ms)) best = { id: p.id, ms };
  }
  if (best) {
    autoNode = false;
    selectedId = best.id;
    await window.aether.setSelection(selectedId, false);
    setPage("connect");
    paint();
    await connectNow(best.id, "exact");
  }
});
$("sortPingBtn").addEventListener("click", () => { sortByPing = !sortByPing; paint(); });
document.querySelectorAll("#filterRow .seg-chip").forEach((b) => {
  b.addEventListener("click", () => { serverFilter = b.dataset.filter; paint(); });
});

// Settings page bindings
$("reconnectNowBtn").addEventListener("click", () => { if (running && !busy) connectCurrent(); });
$("langTr").addEventListener("click", async () => { locale = await window.aether.setLocale("tr"); paint(); });
$("langEn").addEventListener("click", async () => { locale = await window.aether.setLocale("en"); paint(); });
for(const [id,mode] of [["themeDark","dark"],["themeLight","light"],["themeSystem","system"]]){
  $(id).addEventListener("click",async()=>{
    followSystem=mode==="system";
    localStorage.setItem("followSystem",followSystem?"1":"0");
    theme=followSystem?resolvedTheme():await window.aether.setTheme(mode);
    paint();
  });
}
$("exportPrefs").onclick=()=>{
  try {
    const data=JSON.stringify(portablePreferences({version:1,settings}),null,2);
    const a=document.createElement("a");
    a.href=URL.createObjectURL(new Blob([data],{type:"application/json"}));
    a.download="aether-preferences.json";
    a.click();
    setTimeout(()=>URL.revokeObjectURL(a.href),2000);
  } catch(e){showErr(e.message);}
};
$("importPrefs").onclick=()=>{$("prefsFile").value="";$("prefsFile").click();};
$("prefsFile").onchange=async()=>{
  const file=$("prefsFile").files[0];
  if(!file)return;
  try {
    if(file.size>16384)throw Error("16 KiB");
    const prefs=portablePreferences(JSON.parse(await file.text()));
    if(window.confirm(locale==="en"?"Replace reconnect, proxy protection, ad blocking, background, MTU and refresh settings?":"Yeniden bağlanma, proxy koruması, reklam engelleme, arka plan, MTU ve yenileme ayarları değiştirilsin mi?"))
      await updateSettings(prefs.settings);
  } catch(e){showErr(locale==="en"?"Invalid settings file":"Ayar dosyası geçersiz.");}
};
document.querySelectorAll("#moodPicker .swatch").forEach((sw) => {
  sw.addEventListener("click", async () => { mood = await window.aether.setMood(sw.dataset.mood); paint(); });
});
$("setAutostart").addEventListener("change", (e) => updateSettings({ autostart: e.target.checked }, false));
$("setAutoConnect").addEventListener("change", (e) => updateSettings({ autoConnect: e.target.checked }, false));
$("setAutoReconnect").addEventListener("change", (e) => updateSettings({ autoReconnect: e.target.checked }, false));
$("setKillSwitch").addEventListener("change", (e) => updateSettings({ killSwitch: e.target.checked }, false));
$("setAllowLan").addEventListener("change", (e) => updateSettings({ allowLan: e.target.checked }, true));
$("setBlockAds").addEventListener("change", (e) => updateSettings({ blockAds: e.target.checked }, true));
$("setIpv6").addEventListener("change", (e) => updateSettings({ ipv6Enabled: e.target.checked }, true));
document.querySelectorAll("#mtuGroup .seg-chip").forEach((b) => {
  b.addEventListener("click", () => updateSettings({ tunMtu: Number(b.dataset.mtu) }, true));
});
document.querySelectorAll("#routingGroup .seg-bar-btn").forEach((b) => {
  b.addEventListener("click", () => updateSettings({ routingMode: b.dataset.route }, true));
});
document.querySelectorAll("#subRefreshGroup .seg-chip").forEach((b) => {
  b.addEventListener("click", () => updateSettings({ subRefreshHours: Number(b.dataset.hrs) }, false));
});
const applyPort = () => {
  const p = Number($("setLocalPort").value);
  if (Number.isInteger(p) && p >= 1024 && p <= 65535) {
    if (p !== Number(settings.localPort || 17890)) updateSettings({ localPort: p }, true);
  } else {
    $("setLocalPort").value = String(settings.localPort || 17890);
  }
};
$("applyPortBtn").addEventListener("click", applyPort);
$("setLocalPort").addEventListener("blur", applyPort);
$("setBypassDomains").addEventListener("blur", () => {
  if ($("setBypassDomains").value !== (settings.bypassDomains || "")) {
    updateSettings({ bypassDomains: $("setBypassDomains").value }, true);
  }
});
$("setBypassApps").addEventListener("blur", () => {
  if ($("setBypassApps").value !== (settings.bypassApps || "")) {
    updateSettings({ bypassApps: $("setBypassApps").value }, true);
  }
});
$("applyRoutingBtn").addEventListener("click", () => {
  updateSettings({ bypassDomains: $("setBypassDomains").value, bypassApps: $("setBypassApps").value }, true);
});
document.querySelectorAll("#dnsGroup .seg-chip").forEach((b) => {
  b.addEventListener("click", () => updateSettings({ dnsPreset: b.dataset.dns }, true));
});
$("applyDnsBtn").addEventListener("click", () => {
  updateSettings({ customDns: $("setCustomDns").value }, true);
});
$("repairBtn").addEventListener("click", async () => {
  $("repairMsg").textContent = "…";
  const msg = await window.aether.repairNetwork();
  $("repairMsg").textContent = msg || "";
  await refresh();
});

// Diagnostics page bindings
$("runDiagBtn").addEventListener("click", async () => {
  const btn = $("runDiagBtn");
  btn.textContent = L().diagBusy;
  btn.disabled = true;
  try {
    const rep = await window.aether.runDiagnostics();
    const T = L();
    $("diagGrid").hidden = false;
    $("diagTunnelVal").textContent = rep.tunnelOk ? `OK · ${rep.latencyMs || 0} ms` : T.diagOff;
    $("diagTunnelVal").className = `diag-v mono ${rep.tunnelOk ? "ok" : "err"}`;
    $("diagExitVal").textContent = rep.exitIp || "—";
    $("diagDnsVal").textContent = rep.dnsOk ? `OK · ${rep.dnsResolver}` : T.diagFail;
    $("diagDnsVal").className = `diag-v mono ${rep.dnsOk ? "ok" : "err"}`;
    $("diagIpv6Val").textContent = !rep.ipv6Checked ? "—" : rep.ipv6Leak ? T.diagLeak : T.diagSafe;
    $("diagIpv6Val").className = "diag-v mono";
  } finally {
    btn.disabled = false;
    btn.textContent = L().diagBtn;
  }
});
$("logFilter").addEventListener("input", renderLogs);
$("clearLogsBtn").addEventListener("click", async () => {
  await window.aether.clearLogs();
  cachedLogs = [];
  renderLogs();
});
$("copyLogsBtn").addEventListener("click", async () => {
  await window.aether.copyLogs();
  $("copyLogsBtn").textContent = L().copied;
  setTimeout(() => { $("copyLogsBtn").textContent = L().logsCopy; }, 1300);
});

// Account page bindings
document.querySelectorAll("#authTabs .seg-bar-btn").forEach((b) => {
  b.addEventListener("click", () => {
    authTab = b.dataset.authTab || "login";
    showAcctMsg("", true);
    if (authTab === "register" && !authConfig) loadAuthConfig();
    paintAccount(L());
  });
});
$("authTogglePwBtn").addEventListener("click", () => {
  authShowPw = !authShowPw;
  paintAccount(L());
});
$("authServerToggleBtn").addEventListener("click", () => {
  $("authServerWrap").hidden = !$("authServerWrap").hidden;
});
$("authRefreshCfgBtn").addEventListener("click", () => loadAuthConfig());
$("acctAuthForm").addEventListener("submit", async (e) => {
  e.preventDefault();
  if (authBusy) return;
  showAcctMsg("", true);
  authBusy = true;
  paintAccount(L());
  const server = $("authServerIn").value.trim();
  const username = $("authUserIn").value.trim();
  const password = $("authPassIn").value;
  try {
    let res;
    if (authTab === "register") {
      res = await window.aether.authRegister({
        server,
        username,
        password,
        email: $("authEmailIn").value.trim(),
        couponCode: $("authCouponIn").value.trim(),
      });
    } else if (authTab === "recover") {
      res = await window.aether.authRecover({
        server,
        username,
        recoveryCode: $("authRecIn").value.trim(),
        newPassword: password,
      });
    } else {
      res = await window.aether.authLogin({ server, username, password });
    }
    if (res) {
      auth = res.auth || null;
      if (res.subInfo) subInfo = res.subInfo;
      if (Array.isArray(res.profiles)) profiles = res.profiles;
      if (Array.isArray(res.sessions)) authSessions = res.sessions;
      if (res.recoveryCode) recoveryBanner = res.recoveryCode;
      $("authPassIn").value = "";
      $("authCouponIn").value = "";
      $("authRecIn").value = "";
      await refresh();
      if (auth && !recoveryBanner) setPage("connect");
    }
  } catch (err) {
    showAcctMsg(err.message || String(err), false);
  } finally {
    authBusy = false;
    paint();
  }
});
$("acctCopyRecBtn").addEventListener("click", async () => {
  if (!recoveryBanner) return;
  await window.aether.copy(recoveryBanner);
  $("acctCopyRecBtn").textContent = L().copied;
  setTimeout(() => { $("acctCopyRecBtn").textContent = "Kopyala"; }, 1300);
});
$("acctDismissRecBtn").addEventListener("click", () => {
  recoveryBanner = "";
  paintAccount(L());
});
$("acctRefreshBtn").addEventListener("click", async () => {
  if (authBusy) return;
  authBusy = true;
  paintAccount(L());
  try {
    await window.aether.refreshVlist().catch(() => {});
    await loadAccountMe();
    await refresh();
  } finally {
    authBusy = false;
    paint();
  }
});
$("acctLogoutBtn").addEventListener("click", async () => {
  if (authBusy) return;
  authBusy = true;
  paintAccount(L());
  try {
    const r = await window.aether.accountLogout();
    auth = null;
    authSessions = [];
    recoveryBanner = "";
    if (r && Array.isArray(r.profiles)) profiles = r.profiles;
    if (r && r.subInfo !== undefined) subInfo = r.subInfo;
    showAcctMsg("", true);
    await refresh();
  } catch (e) {
    showAcctMsg(e.message || String(e), false);
  } finally {
    authBusy = false;
    paint();
  }
});
$("acctLogoutOthersBtn").addEventListener("click", async () => {
  try {
    const res = await window.aether.accountLogoutOthers();
    authSessions = (res && res.sessions) || [];
    showAcctMsg("Diğer hesap oturumları kapatıldı. VPN profilleri geçerliliğini koruyor.", true);
    paint();
  } catch (e) {
    showAcctMsg(e.message || String(e), false);
  }
});
$("acctCopyMobileBtn").addEventListener("click", async () => {
  if (!auth || !auth.mobileSubUrl) return;
  await window.aether.copy(auth.mobileSubUrl);
  $("acctCopyMobileBtn").textContent = L().copied;
  setTimeout(() => { $("acctCopyMobileBtn").textContent = L().acctCopyMobile; }, 1300);
});
$("acctRotateMobileBtn").addEventListener("click", async () => {
  try {
    const res = await window.aether.accountRotateMobile();
    if (auth && res && res.subUrl) auth.mobileSubUrl = res.subUrl;
    showAcctMsg("Mobil abonelik linki yenilendi; eski link artık geçersiz.", true);
    paintAccount(L());
  } catch (e) {
    showAcctMsg(e.message || String(e), false);
  }
});
$("acctCouponBtn").addEventListener("click", async () => {
  const input = $("acctCouponInput");
  const msg = $("acctCouponMsg");
  const code = (input.value || "").trim().toUpperCase();
  if (!code) return;
  $("acctCouponBtn").disabled = true;
  msg.hidden = false;
  msg.className = "coupon-msg";
  msg.textContent = "…";
  try {
    const res = await window.aether.redeemCoupon(code);
    input.value = "";
    msg.className = "coupon-msg ok";
    msg.textContent = (res && res.message) || "OK";
    await loadAccountMe();
    await refresh();
  } catch (e) {
    msg.className = "coupon-msg err";
    msg.textContent = String((e && e.message) || e).replace(/^Error invoking remote method '[^']+': (Error: )?/, "");
  } finally {
    $("acctCouponBtn").disabled = false;
  }
});
$("acctPwForm").addEventListener("submit", async (e) => {
  e.preventDefault();
  const currentPassword = $("acctCurPw").value;
  const newPassword = $("acctNewPw").value;
  if (!currentPassword || newPassword.length < 6) {
    return showAcctMsg("Mevcut şifre ve en az 6 karakterli yeni şifre girin.", false);
  }
  $("acctPwSubmitBtn").disabled = true;
  try {
    const res = await window.aether.accountChangePassword({
      currentPassword,
      newPassword,
      revokeOthers: $("acctRevokeOthers").checked,
    });
    $("acctCurPw").value = "";
    $("acctNewPw").value = "";
    if (res && Array.isArray(res.sessions) && res.sessions.length) authSessions = res.sessions;
    showAcctMsg("Şifreniz başarıyla güncellendi.", true);
    paintAccount(L());
  } catch (err) {
    showAcctMsg(err.message || String(err), false);
  } finally {
    $("acctPwSubmitBtn").disabled = false;
  }
});

// Keyboard shortcuts
document.addEventListener("keydown", (e) => {
  if (e.ctrlKey || e.metaKey) {
    if (e.key === "1") { e.preventDefault(); setPage("connect"); }
    else if (e.key === "2") { e.preventDefault(); setPage("servers"); }
    else if (e.key === "3") { e.preventDefault(); setPage("account"); }
    else if (e.key === "4" || e.key === ",") { e.preventDefault(); setPage("settings"); }
    else if (e.key === "5") { e.preventDefault(); setPage("diagnostics"); }
    else if (e.key.toLowerCase() === "k") { e.preventDefault(); setPage("servers"); $("nodeSearch").focus(); }
    else if (e.key === "Enter" && page === "connect") { e.preventDefault(); toggleConnect(); }
  }
});

// Events from main process
window.aether.onStatus((s) => { applyState(s); paint(); });
window.aether.onTraffic((t) => {
  if (!running) return;
  downBps = t.downBps || 0;
  upBps = t.upBps || 0;
  totalDown = t.totalDown || 0;
  totalUp = t.totalUp || 0;
  if (t.connectedAt) connectedAt = t.connectedAt;
  histDown.push(downBps); if (histDown.length > HIST_LEN) histDown.shift();
  histUp.push(upBps); if (histUp.length > HIST_LEN) histUp.shift();
  paintTraffic();
});
window.aether.onVlist((v) => {
  if (v && v.profiles) profiles = v.profiles;
  if (v && v.subInfo !== undefined) subInfo = v.subInfo;
  if (v && v.remoteAt !== undefined) remoteAt = v.remoteAt;
  if (v && v.network !== undefined) network = v.network;
  paint();
});
window.aether.onVlistError((e) => { if (e && e.message) showErr(e.message); });
window.aether.onAccountExpired(() => {
  auth = null;
  authSessions = [];
  showErr(L().acctExpiredMsg);
  paint();
});

setInterval(() => {
  if (running && page === "connect") {
    const T = L();
    const ap = activeProfile();
    const isEnc = Boolean(ap && ap.meta && ap.meta.encrypted);
    const isReal = Boolean(ap && ap.meta && ap.meta.net === "reality");
    const enc = isReal ? T.privDirect : (isEnc ? T.privE2e : T.privTls);
    $("statusPillText").textContent = `${T.protected} · ${enc} · ${fmtDuration(connectedAt)}`;
  } else if (page === "diagnostics") {
    loadLogs();
  }
}, 1500);

refresh();
runCheckUpdate();
