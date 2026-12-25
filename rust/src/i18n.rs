pub const PROTO_ORDER: [&str; 6] = ["auto", "xh", "direct", "upg", "ws", "grpc"];

pub fn proto_index(p: &str) -> usize {
    PROTO_ORDER.iter().position(|&x| x == p).unwrap_or(0)
}

pub fn proto_shift(p: &str) -> f32 {
    match p {
        "xh" => 0.54,
        "direct" => 1.26,
        "upg" => -0.48,
        "ws" => -0.96,
        "grpc" => 1.65,
        _ => 0.0,
    }
}

pub struct Strings {
    pub go: &'static str,
    pub busy: &'static str,
    pub up: &'static str,
    pub touch_connect: &'static str,
    pub touch_stop: &'static str,
    pub touch_cancel: &'static str,
    pub pick: &'static str,
    pub nodes_pill: &'static str,
    pub drawer_title: &'static str,
    pub refresh_tip: &'static str,
    pub add_tip: &'static str,
    pub theme_tip: &'static str,
    pub lang_tip: &'static str,
    pub close_tip: &'static str,
    pub ip_copy_tip: &'static str,
    pub copied: &'static str,
    pub import_label: &'static str,
    pub import_placeholder: &'static str,
    pub import_action: &'static str,
    pub cancel_btn: &'static str,
    pub clear_sub: &'static str,
    pub clear_sub_confirm: &'static str,
    pub empty: &'static str,
    pub empty_cta: &'static str,
    pub need_sub: &'static str,
    pub no_sub_yet: &'static str,
    pub no_node: &'static str,
    pub no_core: &'static str,
    pub fetching: &'static str,
    pub unlimited: &'static str,
    pub no_expiry: &'static str,
    pub expired: &'static str,
    pub tun_btn: &'static str,
    pub proxy_btn: &'static str,
    pub setup_tun: &'static str,
    pub setup_tun_busy: &'static str,
    pub browser: &'static str,
    pub elevate: &'static str,
    pub logs_btn: &'static str,
    pub logs_copied: &'static str,
    pub remove_node: &'static str,
    pub down_label: &'static str,
    pub up_label: &'static str,
    pub session_prefix: &'static str,
    pub standby: &'static str,
    pub mitm_title: &'static str,
    pub mitm_details: &'static str,
    pub mitm_hide: &'static str,
    pub copy_pins: &'static str,
    pub switch_xh: &'static str,
    pub priv_e2e: &'static str,
    pub priv_e2e_mitm: &'static str,
    pub priv_mitm_warn: &'static str,
    pub priv_direct: &'static str,
    pub priv_tls: &'static str,
    pub priv_ready: &'static str,
    pub tag_meb: &'static str,
    pub tag_direct: &'static str,
    pub tag_enc: &'static str,
    pub admin_denied: &'static str,
    pub proto_short: [&'static str; 6],
    pub proto_tag: [&'static str; 6],
    pub proto_desc: [&'static str; 6],
    pub mood_names: [&'static str; 4],
}

pub const TR: Strings = Strings {
    go: "Bağlan",
    busy: "Bağlanıyor…",
    up: "Bağlandı",
    touch_connect: "Bağlanmak için dokun",
    touch_stop: "Kesmek için dokun",
    touch_cancel: "İptal için dokun",
    pick: "Düğüm seçilmedi",
    nodes_pill: "Düğümler",
    drawer_title: "Düğümler & Abonelik",
    refresh_tip: "Aboneliği yenile",
    add_tip: "Abonelik veya link ekle",
    theme_tip: "Tema değiştir",
    lang_tip: "Dili değiştir",
    close_tip: "Kapat",
    ip_copy_tip: "IP adresini kopyala",
    copied: "✓ Kopyalandı",
    import_label: "Abonelik kodu veya profil linki",
    import_placeholder: "Abonelik kodu, https://…/sub/… veya vless:// / trojan:// / vmess:// linkleri",
    import_action: "İçe Aktar",
    cancel_btn: "İptal",
    clear_sub: "Aboneliği Kaldır",
    clear_sub_confirm: "Emin misin? Tekrar tıkla",
    empty: "Henüz düğüm yok. Başlamak için abonelik kodunuzu veya profil linkinizi ekleyin.",
    empty_cta: "Abonelik Kodu Gir",
    need_sub: "Önce abonelik kodunuzu ekleyin (yöneticiden alınır).",
    no_sub_yet: "Abonelik eklenmedi",
    no_node: "Önce listeden bir düğüm seçin.",
    no_core: "Çekirdek bulunamadı. GitHub Release paketini kullanın.",
    fetching: "güncelleniyor…",
    unlimited: "Sınırsız",
    no_expiry: "Süresiz",
    expired: "Süresi doldu",
    tun_btn: "Tam VPN (TUN)",
    proxy_btn: "Sistem Proxy",
    setup_tun: "Şifresiz TUN Kur (1 kez)",
    setup_tun_busy: "Yetkilendiriliyor…",
    browser: "↗ İzole Tarayıcıyı Aç",
    elevate: "Yönetici Olarak Yeniden Başlat",
    logs_btn: "Log Kopyala",
    logs_copied: "✓ Kopyalandı",
    remove_node: "Düğümü kaldır",
    down_label: "İNDİRME ↓",
    up_label: "YÜKLEME ↑",
    session_prefix: "Oturum",
    standby: "Beklemede",
    mitm_title: "MEB / SSL Denetimi Tespit Edildi",
    mitm_details: "Detay",
    mitm_hide: "Gizle",
    copy_pins: "Pin Kopyala",
    switch_xh: "XHTTP Seç",
    priv_e2e: "Uçtan Uca Şifreli",
    priv_e2e_mitm: "MEB Ağı · İç Şifreleme Aktif",
    priv_mitm_warn: "SSL Denetimi · XHTTP Önerilir",
    priv_direct: "Direkt IP · Reality",
    priv_tls: "TLS Korumalı",
    priv_ready: "Bağlanmaya hazır",
    tag_meb: "MEB",
    tag_direct: "Direkt",
    tag_enc: "Şifreli",
    admin_denied: "Yönetici izni verilmedi.",
    proto_short: ["Otomatik", "XHTTP", "Reality", "Upgrade", "WS", "gRPC"],
    proto_tag: ["Akıllı", "MEB", "Maks. Hız", "CDN", "0-RTT", "H2"],
    proto_desc: [
        "Seçili hattan başlar, gerekirse otomatik yedek dener",
        "ML-KEM-768 iç şifreleme · Okul SSL denetimini aşar",
        "Cloudflare'i atlayıp doğrudan VPS'e bağlanır",
        "Düşük gecikmeli Cloudflare TCP tüneli",
        "0-RTT erken verili evrensel yedek hat",
        "Çoklu akışlı HTTP/2 tüneli",
    ],
    mood_names: ["Adaçayı & Şafak", "Sıcak Şeftali", "Buzul & İnci", "Kadife Gül"],
};

pub const EN: Strings = Strings {
    go: "Connect",
    busy: "Connecting…",
    up: "Connected",
    touch_connect: "Tap to connect",
    touch_stop: "Tap to disconnect",
    touch_cancel: "Tap to cancel",
    pick: "No node selected",
    nodes_pill: "Nodes",
    drawer_title: "Nodes & Subscription",
    refresh_tip: "Refresh subscription",
    add_tip: "Add subscription or link",
    theme_tip: "Switch theme",
    lang_tip: "Switch language",
    close_tip: "Dismiss",
    ip_copy_tip: "Copy exit IP",
    copied: "✓ Copied",
    import_label: "Subscription code or profile links",
    import_placeholder: "Subscription code, https://…/sub/… or vless:// / trojan:// / vmess:// links",
    import_action: "Import",
    cancel_btn: "Cancel",
    clear_sub: "Unlink Subscription",
    clear_sub_confirm: "Sure? Click again",
    empty: "No nodes yet. Add your subscription code or profile link to begin.",
    empty_cta: "Enter Subscription Code",
    need_sub: "Add your subscription code first (provided by admin).",
    no_sub_yet: "No subscription linked",
    no_node: "Select a node first.",
    no_core: "Core binary not found. Use the GitHub Release build.",
    fetching: "updating…",
    unlimited: "Unlimited",
    no_expiry: "No expiry",
    expired: "Expired",
    tun_btn: "Full VPN (TUN)",
    proxy_btn: "System Proxy",
    setup_tun: "Enable Passwordless TUN",
    setup_tun_busy: "Authorizing…",
    browser: "↗ Open Isolated Browser",
    elevate: "Restart as Administrator",
    logs_btn: "Copy Logs",
    logs_copied: "✓ Copied",
    remove_node: "Remove node",
    down_label: "DOWNLOAD ↓",
    up_label: "UPLOAD ↑",
    session_prefix: "Session",
    standby: "Standby",
    mitm_title: "SSL Inspection Detected",
    mitm_details: "Details",
    mitm_hide: "Hide",
    copy_pins: "Copy Pin",
    switch_xh: "Use XHTTP",
    priv_e2e: "End-to-End Encrypted",
    priv_e2e_mitm: "SSL Inspected · Inner E2E Active",
    priv_mitm_warn: "SSL Inspected · Use XHTTP",
    priv_direct: "Direct IP · Reality",
    priv_tls: "TLS Protected",
    priv_ready: "Ready to connect",
    tag_meb: "MEB",
    tag_direct: "Direct",
    tag_enc: "Encrypted",
    admin_denied: "Administrator permission denied.",
    proto_short: ["Auto", "XHTTP", "Reality", "Upgrade", "WS", "gRPC"],
    proto_tag: ["Smart", "MEB", "Fastest", "CDN", "0-RTT", "H2"],
    proto_desc: [
        "Starts with selected node and auto-falls back if blocked",
        "ML-KEM-768 inner encryption · bypasses SSL inspection",
        "Bypasses Cloudflare for direct VPS Reality speed",
        "Low-latency Cloudflare TCP tunnel",
        "Universal fallback with 0-RTT early data",
        "Multiplexed HTTP/2 stream tunnel",
    ],
    mood_names: ["Sage & Dawn", "Warm Apricot", "Glacier Pearl", "Velvet Rose"],
};

pub fn strings(locale: &str) -> &'static Strings {
    if locale == "en" {
        &EN
    } else {
        &TR
    }
}

pub fn mitm_desc(locale: &str, issuer: &str, encrypted: bool, has_pins: bool) -> String {
    let iss = if issuer.is_empty() {
        if locale == "en" { "unknown" } else { "bilinmiyor" }
    } else {
        issuer
    };
    if locale == "en" {
        let base = if encrypted {
            format!("This network inspects HTTPS ({iss}). Inner encryption hides targets and traffic from the network.")
        } else {
            format!("This network inspects HTTPS ({iss}). Switch to XHTTP (Encrypted) or VMess for full privacy.")
        };
        if has_pins {
            format!("{base} For v2rayNG on phones, enter this fingerprint in the panel:")
        } else {
            base
        }
    } else {
        let base = if encrypted {
            format!("Bu ağ HTTPS trafiğini denetliyor ({iss}). Seçili hat iç şifreleme kullandığı için hedef siteler ve trafik gizli kalır.")
        } else {
            format!("Bu ağ HTTPS trafiğini denetliyor ({iss}). Tam gizlilik için XHTTP (Şifreli) veya VMess seçin.")
        };
        if has_pins {
            format!("{base} Telefonlarda v2rayNG için parmak izini panele girin:")
        } else {
            base
        }
    }
}
