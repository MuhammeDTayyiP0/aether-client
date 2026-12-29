# Aether — %100 Saf Rust + OpenGL GPU Shader İstemcisi

Sıfır tarayıcı motoru (WebKitGTK / WebView2 / Chromium yok), sıfır HTML/CSS/JS — tamamen yerel Rust, OpenGL GLSL fragment shader'ları ve yay fiziği (`eframe` + `glow` + `tokio` + `rustls` + `sing-box` + `Xray-core`).

## Arayüz

![Aether ana ekran animasyonu](docs/aether.webp)

İlk açılışta merkezden giriş yapabilir veya **Sunucu ekle** ile kendi sunucu bağlantınızı içe aktarabilirsiniz. **Ayarlar → Genel ve görünüm → Hareketi azalt** sürekli animasyonları durdurur. Görseldeki üç saniyelik döngü, uygulamanın örnek verilerle çevrimdışı çizilen açılış ekranıdır.

## Geliştirme

```bash
cd rust
cargo test
cargo run --release
```
