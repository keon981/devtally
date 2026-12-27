use std::cmp::Reverse;

use chrono::Local;
use devtally_core::config::suggested_roots;
use dioxus::prelude::*;

use crate::{
    format,
    state::{App, Page, Row},
};

#[derive(Clone, Copy, PartialEq)]
enum SortBy {
    Name,
    LastCommit,
    MyCommits,
    Time,
    Size,
}

#[component]
pub fn Projects(app: App) -> Element {
    let mut search = use_signal(String::new);
    let mut only_mine = use_signal(|| false);
    let sort = use_signal(|| (SortBy::LastCommit, false));

    if app.config.read().roots.is_empty() {
        return rsx! { Welcome { app } };
    }

    let shown = use_memo(move || {
        let query = search.read().to_lowercase();
        let mut rows: Vec<Row> = app
            .rows
            .read()
            .iter()
            .filter(|r| query.is_empty() || r.path.to_string_lossy().to_lowercase().contains(&query))
            .filter(|r| !only_mine() || r.result.as_ref().is_ok_and(|s| s.my_commits > 0))
            .cloned()
            .collect();
        arrange(&mut rows, sort().0, sort().1);
        rows
    });
    let scan = app.scan.read().clone();
    let rows = shown.read();
    let now = Local::now();
    let minutes: i64 = rows.iter().flat_map(|r| &r.result).map(|s| s.my_minutes).sum();
    let bytes: u64 = rows.iter().filter_map(|r| r.size).sum();
    let measured = rows.iter().all(|r| r.size.is_some());

    rsx! {
        header { class: "page-head",
            div {
                h1 { "專案" }
                p { class: "sub",
                    if scan.running && scan.read < scan.total.max(1) {
                        "正在讀取 {scan.read} / {scan.total} 個專案…"
                    } else {
                        "{format::count(rows.len())} 個專案 · 我投入約 {format::duration(minutes)} · "
                        if measured { "共 {format::bytes(bytes)}" } else { "正在計算大小…" }
                    }
                }
            }
            div { class: "tools",
                label { class: "check",
                    input { r#type: "checkbox", checked: only_mine(), onchange: move |e| only_mine.set(e.checked()) }
                    "只看我有提交的"
                }
                input {
                    class: "field",
                    r#type: "search",
                    placeholder: "搜尋專案",
                    aria_label: "搜尋專案",
                    value: "{search}",
                    oninput: move |e| search.set(e.value()),
                }
                button { class: "pill", disabled: scan.running, onclick: move |_| app.rescan(),
                    if scan.running { "掃描中…" } else { "重新掃描" }
                }
            }
        }
        if rows.is_empty() && !scan.running {
            div { class: "empty",
                if app.rows.read().is_empty() {
                    p { "在設定的資料夾裡沒有找到 Git 專案。" }
                    button { class: "pill", onclick: move |_| app.go(Page::Settings), "檢查資料夾設定" }
                } else {
                    p { "沒有符合條件的專案。" }
                }
            }
        } else {
            div { class: "card table-card",
                table {
                    thead {
                        tr {
                            Head { sort, by: SortBy::Name, label: "名稱" }
                            Head { sort, by: SortBy::LastCommit, label: "最後提交" }
                            Head { sort, by: SortBy::MyCommits, label: "我的提交", number: true }
                            Head { sort, by: SortBy::Time, label: "估計投入", number: true }
                            Head { sort, by: SortBy::Size, label: "大小", number: true }
                        }
                    }
                    tbody {
                        for row in rows.iter().cloned() {
                            ProjectRow { key: "{row.path.display()}", app, row, now: now.timestamp() }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn Head(
    sort: Signal<(SortBy, bool)>,
    by: SortBy,
    label: &'static str,
    #[props(default)] number: bool,
) -> Element {
    let (current, reversed) = sort();
    let arrow = match (current == by, reversed) {
        (false, _) => "",
        // Names start at A, everything else starts with the largest or newest.
        (true, reversed) if reversed == (by == SortBy::Name) => " ↓",
        (true, _) => " ↑",
    };
    rsx! {
        th { class: if number { "num" },
            aria_sort: match arrow { " ↓" => "descending", " ↑" => "ascending", _ => "none" },
            button {
                class: "plain",
                onclick: move |_| sort.set((by, current == by && !reversed)),
                "{label}{arrow}"
            }
        }
    }
}

#[component]
fn ProjectRow(app: App, row: Row, now: i64) -> Element {
    let size = row.size.map_or_else(|| "…".to_owned(), format::bytes);
    let path = row.path.clone();
    match &row.result {
        Ok(s) => {
            let when = chrono::DateTime::from_timestamp(now, 0).unwrap_or_default().with_timezone(&Local);
            let last = s.last_commit.map_or_else(|| "尚無提交".to_owned(), |t| format::ago(t, when));
            let activity = s.last_commit.map(|t| activity((now - t) / 86_400));
            let language = row.languages.first().map(|l| format!(" · {}", l.name)).unwrap_or_default();
            let branch = s.branch.clone().unwrap_or_else(|| "未在分支上".to_owned());
            rsx! {
                tr { class: "open", onclick: move |_| app.go(Page::Detail(path.clone())),
                    td {
                        button { class: "plain name", "{s.name}" }
                        div { class: "dim small ellipsis", "{format::path(&row.path)} · {branch}{language}" }
                    }
                    td {
                        "{last}"
                        if let Some(label) = activity { div { class: "dim small", "{label}" } }
                    }
                    td { class: "num",
                        "{format::count(s.my_commits)}"
                        span { class: "dim", " / {format::count(s.commits)}" }
                    }
                    td { class: "num", "{format::duration(s.my_minutes)}" }
                    td { class: "num", "{size}" }
                }
            }
        }
        Err(error) => rsx! {
            tr {
                td { colspan: 4,
                    div { class: "name", "{format::path(&row.path)}" }
                    div { class: "dim small", "⚠︎ 無法讀取：{error}" }
                }
                td { class: "num", "{size}" }
            }
        },
    }
}

fn activity(days: i64) -> &'static str {
    match days {
        ..14 => "活躍",
        14..90 => "趨緩",
        _ => "休眠",
    }
}

fn arrange(rows: &mut [Row], by: SortBy, reversed: bool) {
    // Name first, so equal values keep an alphabetical order in either direction.
    let name = |r: &Row| r.path.file_name().map(|n| n.to_string_lossy().to_lowercase());
    rows.sort_by_key(name);
    let number = |r: &Row| -> i64 {
        let summary = r.result.as_ref().ok();
        match by {
            SortBy::Name => 0,
            SortBy::LastCommit => summary.and_then(|s| s.last_commit).unwrap_or(0),
            SortBy::MyCommits => summary.map_or(0, |s| s.my_commits as i64),
            SortBy::Time => summary.map_or(0, |s| s.my_minutes),
            SortBy::Size => r.size.unwrap_or(0) as i64,
        }
    };
    match (by, reversed) {
        (SortBy::Name, false) => {}
        (SortBy::Name, true) => rows.reverse(),
        (_, false) => rows.sort_by_key(|r| Reverse(number(r))),
        (_, true) => rows.sort_by_key(number),
    }
}

#[component]
fn Welcome(app: App) -> Element {
    let suggestions = use_hook(suggested_roots);
    rsx! {
        div { class: "welcome",
            h1 { "你的專案放在哪裡？" }
            p { class: "sub", "DevTally 會在這些資料夾裡尋找 Git 專案。掃描只讀取檔案，不會修改或上傳任何資料。" }
            div { class: "choices",
                for root in suggestions {
                    button {
                        class: "pill",
                        onclick: {
                            let root = root.clone();
                            move |_| {
                                let root = root.clone();
                                app.change_config(move |c| { c.add_root(root); });
                            }
                        },
                        "{format::path(&root)}"
                    }
                }
                button { class: "pill primary", onclick: move |_| app.add_folder_with_dialog(), "選擇資料夾…" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use devtally_core::project::Summary;

    fn row(name: &str, commits: usize, size: Option<u64>) -> Row {
        let path = std::path::PathBuf::from("/p").join(name);
        let summary = Summary {
            path: path.clone(),
            name: name.into(),
            branch: None,
            last_commit: Some(commits as i64),
            commits,
            my_commits: commits,
            my_minutes: 0,
        };
        Row { path, result: Ok(summary), size, languages: Vec::new() }
    }

    fn order(by: SortBy, reversed: bool) -> Vec<String> {
        let mut rows = vec![row("b", 1, None), row("C", 9, Some(5)), row("a", 1, Some(7))];
        rows.push(Row { path: "/p/z".into(), result: Err("x".into()), size: Some(1), languages: Vec::new() });
        arrange(&mut rows, by, reversed);
        rows.iter().map(|r| r.path.file_name().unwrap().to_string_lossy().into_owned()).collect()
    }

    #[test]
    fn sorts_every_way_with_ties_by_name() {
        assert_eq!(order(SortBy::Name, false), ["a", "b", "C", "z"]);
        assert_eq!(order(SortBy::Name, true), ["z", "C", "b", "a"]);
        assert_eq!(order(SortBy::MyCommits, false), ["C", "a", "b", "z"]);
        assert_eq!(order(SortBy::MyCommits, true), ["z", "a", "b", "C"]);
        assert_eq!(order(SortBy::Size, false), ["a", "C", "z", "b"]);
    }
}
