use std::path::PathBuf;

use chrono::Local;
use devtally_core::project::{self, Detail, Range};
use dioxus::prelude::*;

use crate::{
    chart::{Activity, Languages},
    format, icons,
    state::{App, Page},
};

const RANGES: [(Range, &str); 4] = [
    (Range::Days(30), "30 天"),
    (Range::Days(90), "90 天"),
    (Range::Days(365), "1 年"),
    (Range::All, "全部"),
];
const FILES_SHOWN: usize = 15;

#[component]
pub fn DetailPage(app: App, path: PathBuf) -> Element {
    let mut range = use_signal(|| Range::Days(90));
    let target = path.clone();
    let result = use_resource(move || {
        let (path, config, range) = (target.clone(), app.config.read().clone(), range());
        async move {
            tokio::task::spawn_blocking(move || project::detail(&path, &config, range, Local::now()))
                .await
                .map_err(|e| format!("分析時發生錯誤：{e}"))?
                .map_err(|e| format!("{e:#}"))
        }
    });
    let loading = result.pending();
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let reveal = path.clone();

    rsx! {
        header { class: "page-head",
            div { class: "title-row",
                button { class: "round", aria_label: "回到專案列表", onclick: move |_| app.go(Page::Projects), icons::Back {} }
                div {
                    h1 { "{name}" }
                    p { class: "sub", "{format::path(&path)}" }
                }
            }
            div { class: "tools",
                div { class: "segmented", role: "group", aria_label: "期間",
                    for (value, label) in RANGES {
                        button {
                            key: "{label}",
                            class: if range() == value { "on" },
                            aria_pressed: range() == value,
                            onclick: move |_| range.set(value),
                            "{label}"
                        }
                    }
                }
                button { class: "pill", onclick: move |_| open_folder(app, &reveal), "在 Finder 開啟" }
            }
        }
        match &*result.read() {
            None => rsx! { p { class: "empty dim", "正在分析提交記錄…" } },
            Some(Err(error)) => rsx! { p { class: "empty", "⚠︎ {error}" } },
            Some(Ok(detail)) => rsx! {
                div { class: if loading { "flow stale" } else { "flow" }, Report { app, detail: detail.clone() } }
            },
        }
    }
}

fn open_folder(mut app: App, path: &std::path::Path) {
    let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    if let Err(e) = std::process::Command::new(opener).arg(path).spawn() {
        app.notice.set(Some(format!("無法開啟資料夾：{e}")));
    }
}

#[component]
fn Report(app: App, detail: Detail) -> Element {
    let mut all_files = use_signal(|| false);
    let shown = if all_files() { detail.files.len() } else { FILES_SHOWN };
    let hidden = detail.files.len().saturating_sub(shown);

    rsx! {
        div { class: "tiles",
            Tile { label: "我的投入時間（估計）", value: format::duration(detail.my_minutes) }
            Tile { label: "我的提交", value: format::count(detail.my_commits), note: format!("全部 {}", format::count(detail.commits)) }
            Tile { label: "我新增的行數", value: format::count(detail.my_added) }
            Tile { label: "我刪除的行數", value: format::count(detail.my_deleted) }
        }
        if detail.commits > 0 && detail.my_commits == 0 {
            p { class: "hint",
                "這段期間沒有認出你的提交。如果你用過其他信箱，請在下方「貢獻者」按「這是我」。"
            }
        }
        if detail.commits == 0 {
            p { class: "empty dim", "這段期間沒有提交。" }
        } else {
            Activity { weeks: detail.weeks.clone() }
        }
        div { class: "two",
            section { class: "card",
                h2 { "程式語言" }
                Languages { languages: detail.languages.clone() }
            }
            section { class: "card",
                h2 { "貢獻者" }
                if detail.people.is_empty() { p { class: "dim", "沒有資料。" } }
                ul { class: "rows",
                    for person in detail.people.iter().take(8).cloned() {
                        li { key: "{person.email}",
                            span { class: "ellipsis", title: "{person.email}",
                                "{person.name}"
                                if person.me { span { class: "tag", "我" } }
                            }
                            span { class: "num",
                                if !person.me && person.email.contains('@') {
                                    button {
                                        class: "plain link",
                                        aria_label: "{person.name} 是我",
                                        onclick: {
                                            let email = person.email.clone();
                                            move |_| {
                                                let email = email.clone();
                                                app.change_config(move |c| { c.add_email(&email); });
                                            }
                                        },
                                        "這是我"
                                    }
                                }
                                " {format::count(person.commits)}"
                            }
                        }
                    }
                }
                if detail.people.len() > 8 {
                    p { class: "small dim", "還有 {detail.people.len() - 8} 位" }
                }
            }
        }
        if !detail.files.is_empty() {
            section { class: "card",
                div { class: "card-head",
                    h2 { "變動最多的檔案" }
                    span { class: "small dim",
                        "不含鎖定檔與二進位檔"
                        if let Some(n) = detail.diffed_only { "；提交太多，只計算最近 {format::count(n)} 次" }
                    }
                }
                table { class: "compact",
                    thead { tr { th { "檔案" } th { class: "num", "提交" } th { class: "num", "新增" } th { class: "num", "刪除" } } }
                    tbody {
                        for file in detail.files.iter().take(shown) {
                            tr { key: "{file.path}",
                                td { class: "path",
                                    "{file.path}"
                                    if !file.exists { span { class: "tag", "已刪除" } }
                                }
                                td { class: "num", "{format::count(file.commits)}" }
                                td { class: "num", "+{format::count(file.added)}" }
                                td { class: "num", "−{format::count(file.deleted)}" }
                            }
                        }
                    }
                }
                if hidden > 0 {
                    button { class: "plain link", onclick: move |_| all_files.set(true), "顯示其餘 {format::count(hidden)} 個" }
                }
            }
        }
    }
}

#[component]
pub fn Tile(label: &'static str, value: String, #[props(default)] note: String) -> Element {
    rsx! {
        div { class: "card tile",
            div { class: "small dim", "{label}" }
            div { class: "value", "{value}" }
            if !note.is_empty() { div { class: "small dim", "{note}" } }
        }
    }
}
