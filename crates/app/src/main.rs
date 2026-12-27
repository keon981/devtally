#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod chart;
mod cleaning;
mod detail;
mod format;
mod icons;
mod menus;
mod monitor;
mod projects;
mod settings;
mod state;
mod status;

use dioxus::{
    desktop::{Config, LogicalSize, WindowBuilder},
    prelude::*,
};
use state::{App, Page};

const STYLE: &str = include_str!("../assets/style.css");

fn main() {
    let window = WindowBuilder::new()
        .with_title("DevTally")
        .with_inner_size(LogicalSize::new(1120.0, 740.0))
        .with_min_inner_size(LogicalSize::new(820.0, 560.0));
    LaunchBuilder::desktop()
        .with_cfg(
            Config::new()
                .with_window(window)
                .with_menu(menus::menu_bar())
                .with_disable_context_menu(!cfg!(debug_assertions))
                .with_custom_head(format!("<style>{STYLE}</style>")),
        )
        .launch(Root);
}

#[component]
fn Root() -> Element {
    let app = state::provide();
    let cleaning = cleaning::provide();
    use_hook(|| app.rescan());
    menus::use_status_item(app);

    let page = app.page.read().clone();
    rsx! {
        div { class: "window",
            nav { class: "sidebar",
                NavItem { app, target: Page::Projects, label: "專案", icons::Folder {} }
                NavItem { app, target: Page::Cleaning, label: "清理", icons::Sparkle {} }
                NavItem { app, target: Page::Status, label: "系統狀態", icons::Gauge {} }
                div { class: "spacer" }
                NavItem { app, target: Page::Settings, label: "設定", icons::Gear {} }
            }
            main { class: "content",
                if let Some(text) = app.notice.read().clone() {
                    div { class: "notice", role: "alert",
                        span { "{text}" }
                        button { class: "plain", onclick: move |_| { let mut n = app.notice; n.set(None) }, "關閉" }
                    }
                }
                match page {
                    Page::Projects => rsx! { projects::Projects { app } },
                    Page::Detail(path) => rsx! { detail::DetailPage { key: "{path.display()}", app, path } },
                    Page::Cleaning => rsx! { cleaning::CleaningPage { app, cleaning } },
                    Page::Status => rsx! { status::StatusPage { app } },
                    Page::Settings => rsx! { settings::Settings { app } },
                }
            }
        }
    }
}

#[component]
fn NavItem(app: App, target: Page, label: &'static str, children: Element) -> Element {
    let active = match (&*app.page.read(), &target) {
        (Page::Detail(_), Page::Projects) => true,
        (now, target) => now == target,
    };
    rsx! {
        button {
            class: if active { "nav active" } else { "nav" },
            aria_current: if active { "page" },
            onclick: move |_| app.go(target.clone()),
            {children}
            span { "{label}" }
        }
    }
}
