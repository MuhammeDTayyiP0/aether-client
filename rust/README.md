# Aether VPN Client (Rust + Tauri v2)

**Aether · Solstice v2** arayüzünü native **Rust + Tauri v2** çekirdeğiyle birleştiren hafif, yüksek performanslı masaüstü VPN istemcisi.

## Neden Rust + Tauri v2?
- **Çok düşük bellek kullanımı:** Arka planda sistem tepsisinde çalışırken yalnızca native Rust daemon + sistem WebView (Electron/Chromium motoru yok).
- **Tam Rust ağ & süreç katmanı (`tokio` + `rustls`):**
  - `sing-box 1.14.2` + `Xray-core 26.9.9` hibrit çekirdek yönetimi
  - Kurumsal/MEB TLS MITM zincir algılama + SHA-256 X.509 sertifika pinleme (`netprobe.rs`)
  - Sistem Proxy (GNOME / KDE / WinINet) ve TUN (`pkexec` + şifresiz `setcap` / Windows Wintun) desteği
  - `clash_api` (`/traffic`) + Linux `/sys/class/net/aether-tun` üzerinden gerçek zamanlı indirme/yükleme hızı akışı
  - Abonelik kota & son kullanma bilgisi (`Subscription-Userinfo` + JSON fallback)
  - Bağlıyken pencere kapatıldığında sistem tepsisine küçülme (close-to-tray)
- **Solstice v2 Arayüzü:** 60fps hıza duyarlı ipek kanvas, organik nabızlı bağlan taşı, canlı hız eğrisi, 4 yumuşak atmosfer (`sage`, `apricot`, `pearl`, `rose`) ve akışkan protokol dock'u.

## Yerel Geliştirme

### Gereksinimler (Linux)
- Rust (`rustup` / `cargo`)
- `webkit2gtk-4.1`, `gtk+-3.0`, `ayatana-appindicator3-0.1`

### Test ve Çalıştırma
```bash
cd src-tauri
cargo test
cargo run
```

> Çekirdek binary'leri (`aether-core` = sing-box 1.14.2, `aether-xray` = xray 26.9.9) `src-tauri/resources/bin/linux/` (veya Windows'ta `win/`) klasöründen ya da `PATH` üzerinden otomatik bulunur.

## Yayın Paketleme (GitHub Actions)
`.github/workflows/release.yml` her `main` push'unda:
1. `cargo test` çalıştırır
2. `sing-box 1.14.2`, `Xray 26.9.9` ve `wintun.dll` dosyalarını indirir
3. Linux (`.deb`, `.AppImage`) ve Windows (NSIS kurulum `.exe` + portable `.zip`) paketlerini oluşturup GitHub Release olarak yayınlar.
