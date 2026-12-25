use crate::core::{AppEvent, EventSink};

pub const ICON_32_PNG: &[u8] = include_bytes!("../icons/32x32.png");
pub const ICON_128_PNG: &[u8] = include_bytes!("../icons/128x128.png");

pub struct TrayGuard {
    #[cfg(target_os = "windows")]
    _tray: Option<tray_icon::TrayIcon>,
}

#[cfg(target_os = "linux")]
struct LinuxTray {
    sink: EventSink,
    icon_argb: Vec<u8>,
    icon_w: i32,
    icon_h: i32,
}

#[cfg(target_os = "linux")]
impl ksni::Tray for LinuxTray {
    fn id(&self) -> String {
        "com.aether.vpn.rs".into()
    }

    fn title(&self) -> String {
        "Aether".into()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        if self.icon_argb.is_empty() {
            Vec::new()
        } else {
            vec![ksni::Icon {
                width: self.icon_w,
                height: self.icon_h,
                data: self.icon_argb.clone(),
            }]
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        (self.sink)(AppEvent::ShowWindow);
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::StandardItem;
        vec![
            StandardItem {
                label: "Göster".into(),
                activate: Box::new(|this: &mut Self| (this.sink)(AppEvent::ShowWindow)),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Bağlantıyı Kes".into(),
                activate: Box::new(|this: &mut Self| (this.sink)(AppEvent::DisconnectFromTray)),
                ..Default::default()
            }
            .into(),
            ksni::MenuItem::Separator,
            StandardItem {
                label: "Çıkış".into(),
                activate: Box::new(|this: &mut Self| (this.sink)(AppEvent::QuitApp)),
                ..Default::default()
            }
            .into(),
        ]
    }
}

pub fn spawn_tray(rt: &tokio::runtime::Handle, sink: EventSink) -> TrayGuard {
    #[cfg(target_os = "linux")]
    {
        let (icon_w, icon_h, icon_argb) = match image::load_from_memory(ICON_32_PNG) {
            Ok(img) => {
                let rgba = img.to_rgba8();
                let (w, h) = rgba.dimensions();
                let mut argb = Vec::with_capacity((w * h * 4) as usize);
                for px in rgba.pixels() {
                    argb.push(px[3]);
                    argb.push(px[0]);
                    argb.push(px[1]);
                    argb.push(px[2]);
                }
                (w as i32, h as i32, argb)
            }
            Err(_) => (0, 0, Vec::new()),
        };
        let tray = LinuxTray {
            sink,
            icon_argb,
            icon_w,
            icon_h,
        };
        rt.spawn(async move {
            use ksni::TrayMethods;
            let _handle = tray.spawn().await;
            std::future::pending::<()>().await;
        });
        TrayGuard {}
    }

    #[cfg(target_os = "windows")]
    {
        let _ = rt;
        use tray_icon::menu::{Menu, MenuEvent, MenuItem};
        use tray_icon::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

        let menu = Menu::new();
        let show_i = MenuItem::with_id("show", "Göster", true, None);
        let disc_i = MenuItem::with_id("disconnect", "Bağlantıyı Kes", true, None);
        let quit_i = MenuItem::with_id("quit", "Çıkış", true, None);
        let _ = menu.append(&show_i);
        let _ = menu.append(&disc_i);
        let _ = menu.append(&quit_i);

        let icon = image::load_from_memory(ICON_32_PNG).ok().and_then(|img| {
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            tray_icon::Icon::from_rgba(rgba.into_raw(), w, h).ok()
        });

        let mut builder = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Aether");
        if let Some(ic) = icon {
            builder = builder.with_icon(ic);
        }
        let tray = builder.build().ok();

        let sink_menu = sink.clone();
        MenuEvent::set_event_handler(Some(move |ev: MenuEvent| match ev.id.0.as_str() {
            "show" => sink_menu(AppEvent::ShowWindow),
            "disconnect" => sink_menu(AppEvent::DisconnectFromTray),
            "quit" => sink_menu(AppEvent::QuitApp),
            _ => {}
        }));

        let sink_click = sink;
        TrayIconEvent::set_event_handler(Some(move |ev: TrayIconEvent| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = ev
            {
                sink_click(AppEvent::ShowWindow);
            }
        }));

        TrayGuard { _tray: tray }
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = (rt, sink);
        TrayGuard {}
    }
}
