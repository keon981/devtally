use std::{rc::Rc, time::Duration};

use devtally_core::status::Snapshot;
use dioxus::{
    desktop::{
        WindowCloseBehaviour,
        muda::{Menu, MenuItem, PredefinedMenuItem, Submenu},
        tao::event::Event,
        trayicon::{Icon, TrayIcon, TrayIconBuilder},
        use_muda_event_handler, use_tray_menu_event_handler, use_wry_event_handler, window,
    },
    prelude::*,
};

use crate::{
    format,
    monitor::{Reading, watch},
    state::App,
};

/// Slower than the status page: nobody watches the menu bar closely, and it runs all day.
const INTERVAL: Duration = Duration::from_secs(5);

/// The menus at the top of the screen. Cut, copy and paste only work on macOS if they are here.
pub fn menu_bar() -> Menu {
    use PredefinedMenuItem as Item;
    let separator = Item::separator;
    let app = Submenu::with_items("DevTally", true, &[
        &Item::about(Some("關於 DevTally"), None),
        &separator(),
        &Item::hide(Some("隱藏 DevTally")),
        &Item::hide_others(Some("隱藏其他")),
        &Item::show_all(Some("全部顯示")),
        &separator(),
        &Item::quit(Some("結束 DevTally")),
    ]);
    let edit = Submenu::with_items("編輯", true, &[
        &Item::undo(Some("還原")),
        &Item::redo(Some("重做")),
        &separator(),
        &Item::cut(Some("剪下")),
        &Item::copy(Some("拷貝")),
        &Item::paste(Some("貼上")),
        &Item::select_all(Some("全選")),
    ]);
    let window = Submenu::with_items("視窗", true, &[
        &Item::minimize(Some("縮到最小")),
        &Item::maximize(Some("縮放")),
        &Item::fullscreen(Some("全螢幕")),
        &separator(),
        &Item::close_window(Some("關閉視窗")),
    ]);
    let menu = Menu::new();
    for submenu in [app, edit, window].into_iter().flatten() {
        let _ = menu.append(&submenu);
    }
    menu
}

/// The live figures on the right of the menu bar, and the menu below them.
struct StatusItem {
    icon: TrayIcon,
    lines: [MenuItem; 4],
    open: MenuItem,
}

impl StatusItem {
    fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let line = || MenuItem::new("…", false, None);
        let lines = [line(), line(), line(), line()];
        let open = MenuItem::new("開啟 DevTally", true, None);
        let menu = Menu::with_items(&[
            &lines[0],
            &lines[1],
            &lines[2],
            &lines[3],
            &PredefinedMenuItem::separator(),
            &open,
            &PredefinedMenuItem::quit(Some("結束 DevTally")),
        ])?;
        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_icon(glyph())
            .with_icon_as_template(true)
            .with_tooltip("DevTally")
            .build()?;
        Ok(Self { icon, lines, open })
    }

    fn show(&self, s: &Snapshot) {
        let memory = s.memory_used as f64 * 100.0 / s.memory_total.max(1) as f64;
        self.icon.set_title(Some(format!("{:.0}%", s.cpu)));
        let heat = s.cpu_temperature.map(|t| format!("，{t:.0}°C")).unwrap_or_default();
        let texts = [
            format!("處理器 {:.0}%{heat}", s.cpu),
            format!("記憶體 {memory:.0}%"),
            format!("磁碟可用 {}", format::bytes(s.disk_free)),
            format!("↓ {}/秒　↑ {}/秒", format::bytes(s.download as u64), format::bytes(s.upload as u64)),
        ];
        for (line, text) in self.lines.iter().zip(texts) {
            line.set_text(text);
        }
    }
}

/// Three rising bars, 18 pt at double resolution. macOS recolours it to suit the menu bar.
fn glyph() -> Icon {
    const SIZE: usize = 36;
    let mut pixels = vec![0; SIZE * SIZE * 4];
    for (left, top) in [(5, 20), (15, 13), (25, 6)] {
        for y in top..31 {
            for x in left..left + 7 {
                pixels[(y * SIZE + x) * 4 + 3] = 255;
            }
        }
    }
    Icon::from_rgba(pixels, SIZE as u32, SIZE as u32).expect("the buffer has the size it says")
}

fn show_window() {
    let window = window();
    window.set_visible(true);
    window.set_minimized(false);
    window.set_focus();
}

pub fn use_status_item(app: App) {
    let wanted = use_memo(move || app.config.read().menu_bar);
    let mut item = use_signal(|| None::<Rc<StatusItem>>);

    use_effect(move || {
        let mut notice = app.notice;
        let created = wanted().then(StatusItem::new).and_then(|result| {
            result.map_err(|e| notice.set(Some(format!("無法加入選單列：{e}")))).ok()
        });
        // Without something in the menu bar there would be no way back to a hidden window.
        window().set_close_behavior(match created {
            Some(_) => WindowCloseBehaviour::WindowHides,
            None => WindowCloseBehaviour::WindowCloses,
        });
        item.set(created.map(Rc::new));
    });
    use_resource(move || {
        let item = item.read().clone();
        async move {
            let Some(item) = item else { return };
            watch(INTERVAL, |reading| {
                if let Reading::Sample(s) = reading {
                    item.show(&s);
                }
            })
            .await;
        }
    });

    // Both kinds of menu share one event source, and which handler gets it is up to the library.
    let is_open = move |id: &dioxus::desktop::muda::MenuId| {
        item.peek().as_ref().is_some_and(|item| item.open.id() == id)
    };
    use_muda_event_handler(move |event| {
        if is_open(event.id()) {
            show_window();
        }
    });
    use_tray_menu_event_handler(move |event| {
        if is_open(event.id()) {
            show_window();
        }
    });
    // Clicking the Dock icon while the window is hidden.
    use_wry_event_handler(move |event, _| {
        if let Event::Reopen { has_visible_windows: false, .. } = event {
            show_window();
        }
    });
}
