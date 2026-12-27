use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use devtally_core::clean::{self, Action, CleanEvent, Cost, Group, Item, Places};
use dioxus::{core::spawn_forever, prelude::*};
use tokio::sync::mpsc::unbounded_channel;

use crate::{format, state::App};

const GROUPS: [(Group, &str, &str); 4] = [
    (Group::Projects, "專案", "相依套件與建置產物，需要時可以重新產生。"),
    (Group::Xcode, "Xcode", "建置資料、裝置支援、封存與模擬器。"),
    (Group::Sdks, "SDK 舊版本", "由 nvm 和 rustup 安裝的版本。使用中的版本不能選。"),
    (Group::Caches, "套件與建置快取", "各種工具的下載與建置快取。"),
];
const SHOWN: usize = 8;

#[derive(Debug, Clone, PartialEq)]
enum Phase {
    /// Nothing scanned yet.
    Idle,
    Scanning,
    Ready,
    Confirming,
    Removing { done: usize, total: usize },
}

#[derive(Debug, Clone, PartialEq)]
struct Outcome {
    trashed: usize,
    trashed_bytes: u64,
    deleted: usize,
    deleted_bytes: u64,
    failed: Vec<(String, String)>,
}

/// Lives as long as the app, so results survive switching pages.
#[derive(Clone, Copy, PartialEq)]
pub struct Cleaning {
    phase: Signal<Phase>,
    items: Signal<Vec<Item>>,
    picked: Signal<HashSet<PathBuf>>,
    outcome: Signal<Option<Outcome>>,
    cancel: Signal<Arc<AtomicBool>>,
}

pub fn provide() -> Cleaning {
    Cleaning {
        phase: use_signal(|| Phase::Idle),
        items: use_signal(Vec::new),
        picked: use_signal(HashSet::new),
        outcome: use_signal(|| None),
        cancel: use_signal(Arc::default),
    }
}

impl Cleaning {
    fn busy(self) -> bool {
        matches!(*self.phase.read(), Phase::Scanning | Phase::Removing { .. })
    }

    fn picked_items(self) -> Vec<Item> {
        let picked = self.picked.read();
        self.items.read().iter().filter(|i| picked.contains(&i.path)).cloned().collect()
    }

    fn pick(mut self, items: impl Iterator<Item = PathBuf>, on: bool) {
        let mut picked = self.picked.write();
        for path in items {
            if on {
                picked.insert(path);
            } else {
                picked.remove(&path);
            }
        }
    }

    fn scan(mut self, app: App) {
        let Some(places) = Places::system() else {
            return;
        };
        self.cancel.peek().store(true, Ordering::Relaxed);
        let cancel = Arc::new(AtomicBool::new(false));
        self.cancel.set(cancel.clone());
        self.items.write().clear();
        self.picked.write().clear();
        self.phase.set(Phase::Scanning);

        let config = app.config.peek().clone();
        let (tx, mut rx) = unbounded_channel();
        let stop = cancel.clone();
        std::thread::spawn(move || {
            clean::scan(&places, &config, &stop, |event| {
                let _ = tx.send(event);
            });
        });
        spawn_forever(async move {
            let mut events = Vec::new();
            while rx.recv_many(&mut events, usize::MAX).await > 0 {
                if cancel.load(Ordering::Relaxed) {
                    return;
                }
                let mut items = self.items.write();
                for event in events.drain(..) {
                    match event {
                        CleanEvent::Item(item) => items.push(*item),
                        CleanEvent::Done => self.phase.set(Phase::Ready),
                    }
                }
                items.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.path.cmp(&b.path)));
                drop(items);
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        });
    }

    fn remove_picked(mut self, app: App) {
        let Some(places) = Places::system() else {
            return;
        };
        let items = self.picked_items();
        let config = app.config.peek().clone();
        self.phase.set(Phase::Removing { done: 0, total: items.len() });

        spawn_forever(async move {
            let mut outcome =
                Outcome { trashed: 0, trashed_bytes: 0, deleted: 0, deleted_bytes: 0, failed: Vec::new() };
            let total = items.len();
            for (done, item) in items.into_iter().enumerate() {
                self.phase.set(Phase::Removing { done, total });
                let (work, places, config) = (item.clone(), places.clone(), config.clone());
                let result = tokio::task::spawn_blocking(move || {
                    clean::clean(&work, &places, &config, clean::move_to_trash).map_err(|e| format!("{e:#}"))
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
                match result {
                    Ok(()) => {
                        if item.action == Action::Trash {
                            outcome.trashed += 1;
                            outcome.trashed_bytes += item.bytes;
                        } else {
                            outcome.deleted += 1;
                            outcome.deleted_bytes += item.bytes;
                        }
                        self.items.write().retain(|i| i.path != item.path);
                        self.picked.write().remove(&item.path);
                    }
                    Err(reason) => outcome.failed.push((item.title, reason)),
                }
            }
            self.outcome.set(Some(outcome));
            self.phase.set(Phase::Ready);
            // Project sizes on the first page are out of date now.
            app.rescan();
        });
    }
}

#[component]
pub fn CleaningPage(app: App, cleaning: Cleaning) -> Element {
    use_hook(|| {
        if *cleaning.phase.peek() == Phase::Idle {
            cleaning.scan(app);
        }
    });
    let phase = cleaning.phase.read().clone();
    let items = cleaning.items.read();
    let picked = cleaning.picked_items();
    let bytes: u64 = items.iter().filter(|i| i.blocked.is_none()).map(|i| i.bytes).sum();
    let picked_bytes: u64 = picked.iter().map(|i| i.bytes).sum();
    let has_suggestions = items.iter().any(|i| i.suggested);

    rsx! {
        header { class: "page-head",
            div {
                h1 { "清理" }
                p { class: "sub",
                    match &phase {
                        Phase::Idle | Phase::Scanning => rsx! { "正在掃描，已找到 {format::bytes(bytes)}…" },
                        Phase::Removing { done, total } => rsx! { "正在清理 {done + 1} / {total}…" },
                        _ => rsx! { "可清理 {format::bytes(bytes)}。掃描不會刪除任何東西。" },
                    }
                }
            }
            div { class: "tools",
                button {
                    class: "pill",
                    disabled: cleaning.busy() || !has_suggestions,
                    title: "30 天以上沒有變動、而且可以重新產生的項目，加上工具快取",
                    onclick: move |_| {
                        let suggested: Vec<PathBuf> =
                            cleaning.items.read().iter().filter(|i| i.suggested).map(|i| i.path.clone()).collect();
                        cleaning.pick(suggested.into_iter(), true);
                    },
                    "選取建議項目"
                }
                button { class: "pill", disabled: cleaning.busy(), onclick: move |_| cleaning.scan(app), "重新掃描" }
            }
        }
        if let Some(outcome) = cleaning.outcome.read().clone() {
            OutcomeCard { cleaning, outcome }
        }
        for (group, title, note) in GROUPS {
            GroupCard { key: "{title}", cleaning, group, title, note }
        }
        if items.is_empty() && phase == Phase::Ready {
            p { class: "empty dim", "沒有找到可以清理的東西。" }
        }
        if !picked.is_empty() {
            div { class: "action-bar",
                span {
                    strong { "已選 {picked.len()} 項" }
                    " · {format::bytes(picked_bytes)}"
                }
                div { class: "tools",
                    button { class: "pill", disabled: cleaning.busy(), onclick: move |_| { let mut p = cleaning.picked; p.write().clear() }, "取消選取" }
                    button { class: "pill primary", disabled: cleaning.busy(), onclick: move |_| { let mut p = cleaning.phase; p.set(Phase::Confirming) }, "清理…" }
                }
            }
        }
        if phase == Phase::Confirming { Confirm { app, cleaning, items: picked } }
    }
}

#[component]
fn GroupCard(cleaning: Cleaning, group: Group, title: &'static str, note: &'static str) -> Element {
    let mut expanded = use_signal(|| false);
    let items: Vec<Item> = cleaning.items.read().iter().filter(|i| i.group == group).cloned().collect();
    if items.is_empty() {
        return rsx! {};
    }
    let bytes: u64 = items.iter().filter(|i| i.blocked.is_none()).map(|i| i.bytes).sum();
    let open: Vec<PathBuf> = items.iter().filter(|i| i.blocked.is_none()).map(|i| i.path.clone()).collect();
    let picked = cleaning.picked.read();
    let all = !open.is_empty() && open.iter().all(|p| picked.contains(p));
    let shown = if expanded() { items.len() } else { SHOWN };
    let hidden = items.len().saturating_sub(shown);

    rsx! {
        section { class: "card",
            div { class: "card-head",
                label { class: "check",
                    input {
                        r#type: "checkbox",
                        aria_label: "選取「{title}」全部項目",
                        checked: all,
                        disabled: open.is_empty() || cleaning.busy(),
                        onchange: move |e| cleaning.pick(open.iter().cloned(), e.checked()),
                    }
                    h2 { "{title}" }
                }
                span { class: "num", "{format::bytes(bytes)}" }
            }
            p { class: "small dim", "{note}" }
            ul { class: "rows",
                for item in items.iter().take(shown).cloned() {
                    ItemRow { key: "{item.path.display()}", cleaning, picked: picked.contains(&item.path), item }
                }
            }
            if hidden > 0 {
                button { class: "plain link", onclick: move |_| expanded.set(true), "顯示其餘 {hidden} 項" }
            }
        }
    }
}

#[component]
fn ItemRow(cleaning: Cleaning, item: Item, picked: bool) -> Element {
    let path = item.path.clone();
    let permanent = matches!(item.action, Action::Run(_));
    let idle = item.idle_days.map(|d| if d == 0 { "今天有變動".to_owned() } else { format!("{d} 天未變動") });
    rsx! {
        li {
            label { class: "check item",
                input {
                    r#type: "checkbox",
                    checked: picked,
                    disabled: item.blocked.is_some() || cleaning.busy(),
                    onchange: move |e| cleaning.pick(std::iter::once(path.clone()), e.checked()),
                }
                div { class: "item-text",
                    div { class: "ellipsis", "{item.title}" }
                    div { class: "small dim ellipsis", title: "{item.path.display()}", "{format::path(&item.path)}" }
                }
            }
            div { class: "item-facts",
                div { class: "num", "{format::bytes(item.bytes)}" }
                div { class: "small dim",
                    if let Some(reason) = &item.blocked {
                        "不可清理：{reason}"
                    } else {
                        {
                            [Some(cost_label(item.cost).to_owned()), permanent.then(|| "直接刪除".to_owned()), idle]
                                .into_iter().flatten().collect::<Vec<_>>().join(" · ")
                        }
                    }
                }
            }
        }
    }
}

fn cost_label(cost: Cost) -> &'static str {
    match cost {
        Cost::Rebuild => "可重新建置",
        Cost::Download => "需重新下載",
        Cost::Lost => "⚠︎ 無法重新產生",
    }
}

#[component]
fn Confirm(app: App, cleaning: Cleaning, items: Vec<Item>) -> Element {
    let mut phase = cleaning.phase;
    let (trashed, permanent): (Vec<Item>, Vec<Item>) =
        items.into_iter().partition(|i| i.action == Action::Trash);
    let lost: Vec<Item> = trashed.iter().filter(|i| i.cost == Cost::Lost).cloned().collect();
    let size = |items: &[Item]| format::bytes(items.iter().map(|i| i.bytes).sum());

    rsx! {
        div { class: "backdrop",
            onkeydown: move |e| if e.key() == Key::Escape { phase.set(Phase::Ready) },
            div { class: "dialog", role: "alertdialog", aria_modal: "true", aria_labelledby: "confirm-title",
                h1 { id: "confirm-title", "清理 {trashed.len() + permanent.len()} 項？" }
                if !trashed.is_empty() {
                    p { "{trashed.len()} 項（{size(&trashed)}）會移到垃圾桶，清空垃圾桶前都能拿回來。" }
                }
                if !lost.is_empty() {
                    div { class: "danger",
                        p { "⚠︎ 其中 {lost.len()} 項清空垃圾桶後無法重新產生：" }
                        Names { items: lost }
                    }
                }
                if !permanent.is_empty() {
                    div { class: "danger",
                        p { "⚠︎ {permanent.len()} 項（{size(&permanent)}）會由原工具直接刪除，不經過垃圾桶：" }
                        Names { items: permanent.clone() }
                    }
                }
                div { class: "tools end",
                    button { class: "pill", autofocus: true, onmounted: move |e| async move { let _ = e.set_focus(true).await; }, onclick: move |_| phase.set(Phase::Ready), "取消" }
                    button { class: "pill primary", onclick: move |_| cleaning.remove_picked(app),
                        if permanent.is_empty() { "移到垃圾桶" } else { "確定清理" }
                    }
                }
            }
        }
    }
}

#[component]
fn Names(items: Vec<Item>) -> Element {
    rsx! {
        ul { class: "names",
            for item in items.iter() { li { key: "{item.path.display()}", "{item.title}" } }
        }
    }
}

#[component]
fn OutcomeCard(cleaning: Cleaning, outcome: Outcome) -> Element {
    let mut slot = cleaning.outcome;
    rsx! {
        div { class: "hint sticky", role: "status",
            div { class: "card-head",
                div {
                    if outcome.trashed > 0 {
                        p { "已把 {outcome.trashed} 項（{format::bytes(outcome.trashed_bytes)}）移到垃圾桶。清空垃圾桶後空間才會釋放。" }
                    }
                    if outcome.deleted > 0 {
                        p { "已刪除 {outcome.deleted} 項，釋放 {format::bytes(outcome.deleted_bytes)}。" }
                    }
                    if !outcome.failed.is_empty() {
                        p { strong { "{outcome.failed.len()} 項沒有清理：" } }
                        ul { class: "names",
                            for (title, reason) in outcome.failed.iter() { li { key: "{title}", "{title}：{reason}" } }
                        }
                    }
                }
                button { class: "plain link", onclick: move |_| slot.set(None), "關閉" }
            }
        }
    }
}
