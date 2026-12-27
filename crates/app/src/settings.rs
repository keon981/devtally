use devtally_core::{config::Appearance, project::git_emails};
use dioxus::prelude::*;

use crate::{format, state::App};

const GAPS: [(u32, &str); 4] = [(60, "1 小時"), (120, "2 小時"), (180, "3 小時"), (240, "4 小時")];

const APPEARANCES: [(Appearance, &str); 3] =
    [(Appearance::System, "跟隨系統"), (Appearance::Light, "淺色"), (Appearance::Dark, "深色")];

#[component]
pub fn Settings(app: App) -> Element {
    let mut typed = use_signal(String::new);
    let from_git = use_hook(git_emails);
    let config = app.config.read().clone();
    let valid = typed.read().contains('@');

    rsx! {
        header { class: "page-head", h1 { "設定" } }
        section { class: "card",
            h2 { "外觀" }
            div { class: "segmented", role: "group", aria_label: "外觀",
                for (appearance, label) in APPEARANCES {
                    button {
                        key: "{label}",
                        class: if config.appearance == appearance { "on" },
                        aria_pressed: config.appearance == appearance,
                        onclick: move |_| app.change_config(move |c| c.appearance = appearance),
                        "{label}"
                    }
                }
            }
        }
        section { class: "card",
            h2 { "專案資料夾" }
            p { class: "dim", "DevTally 會在這些資料夾裡尋找 Git 專案，最深 6 層。" }
            ul { class: "rows",
                for root in config.roots.iter().cloned() {
                    li { key: "{root.display()}",
                        span { class: "ellipsis",
                            "{format::path(&root)}"
                            if !root.is_dir() { span { class: "tag", "找不到" } }
                        }
                        button {
                            class: "plain link",
                            aria_label: "移除 {root.display()}",
                            onclick: move |_| {
                                let root = root.clone();
                                app.change_config(move |c| c.roots.retain(|r| *r != root));
                            },
                            "移除"
                        }
                    }
                }
            }
            button { class: "pill", onclick: move |_| app.add_folder_with_dialog(), "加入資料夾…" }
        }
        section { class: "card",
            h2 { "我的提交信箱" }
            p { class: "dim", "用這些信箱提交的紀錄會算成「我的」。Git 設定裡的信箱會自動加入。" }
            ul { class: "rows",
                for email in from_git {
                    li { key: "git-{email}", span { "{email}" } span { class: "dim small", "來自 Git 設定" } }
                }
                for email in config.emails.iter().cloned() {
                    li { key: "{email}",
                        span { "{email}" }
                        button {
                            class: "plain link",
                            aria_label: "移除 {email}",
                            onclick: move |_| {
                                let email = email.clone();
                                app.change_config(move |c| { c.emails.remove(&email); });
                            },
                            "移除"
                        }
                    }
                }
            }
            form { class: "inline",
                onsubmit: move |e| {
                    e.prevent_default();
                    let email = typed.peek().clone();
                    if email.contains('@') {
                        app.change_config(move |c| { c.add_email(&email); });
                        typed.set(String::new());
                    }
                },
                input {
                    class: "field",
                    r#type: "text",
                    placeholder: "name@example.com",
                    aria_label: "新增信箱",
                    value: "{typed}",
                    oninput: move |e| typed.set(e.value()),
                }
                button { class: "pill", r#type: "submit", disabled: !valid, "加入" }
            }
        }
        section { class: "card",
            h2 { "投入時間的估計方式" }
            p { class: "dim",
                "兩次提交相隔不超過下面的時間，就視為同一段工作並計入間隔；每段工作另加 30 分鐘，代表第一次提交前的時間。沒有提交的工作不會算到。"
            }
            div { class: "segmented", role: "group", aria_label: "同一段工作的最長間隔",
                for (minutes, label) in GAPS {
                    button {
                        key: "{minutes}",
                        class: if config.session_gap_minutes == minutes { "on" },
                        aria_pressed: config.session_gap_minutes == minutes,
                        onclick: move |_| app.change_config(move |c| c.session_gap_minutes = minutes),
                        "{label}"
                    }
                }
            }
        }
        section { class: "card",
            h2 { "選單列" }
            label { class: "check",
                input {
                    r#type: "checkbox",
                    checked: config.menu_bar,
                    onchange: move |e| { let on = e.checked(); app.change_config(move |c| c.menu_bar = on) },
                }
                "在選單列顯示系統狀態"
            }
            p { class: "dim", "開啟時，關閉視窗後 DevTally 會繼續在選單列執行；關閉時，關閉視窗就會結束。" }
        }
    }
}
