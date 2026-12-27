use std::{
    sync::mpsc::{self, RecvTimeoutError},
    time::Duration,
};

use devtally_core::status::{Machine, Monitor, Snapshot};
use dioxus::prelude::*;
use tokio::sync::mpsc::unbounded_channel;

use crate::{
    chart::{Level, Meter, Trend},
    format,
};

const INTERVAL: Duration = Duration::from_secs(2);
const HISTORY: usize = 60;

enum Reading {
    Machine(Machine),
    Sample(Box<Snapshot>),
    Failed(String),
}

#[component]
pub fn StatusPage() -> Element {
    let mut machine = use_signal(|| None::<Machine>);
    let mut now = use_signal(|| None::<Snapshot>);
    let mut history = use_signal(Vec::<f32>::new);
    let mut error = use_signal(|| None::<String>);

    // Sampling runs only while this page is open: leaving it drops the future, which drops
    // `_alive` and so ends the thread.
    use_future(move || async move {
        let (tx, mut rx) = unbounded_channel();
        let (_alive, stopped) = mpsc::channel::<()>();
        std::thread::spawn(move || {
            let mut monitor = match Monitor::new() {
                Ok(monitor) => monitor,
                Err(e) => {
                    let _ = tx.send(Reading::Failed(format!("{e:#}")));
                    return;
                }
            };
            let _ = tx.send(Reading::Machine(monitor.machine()));
            // The first figure needs two readings; do not make the user wait a full interval.
            let mut wait = Duration::from_millis(400);
            while let Err(RecvTimeoutError::Timeout) = stopped.recv_timeout(wait) {
                let _ = tx.send(Reading::Sample(Box::new(monitor.sample())));
                wait = INTERVAL;
            }
        });
        while let Some(reading) = rx.recv().await {
            match reading {
                Reading::Machine(m) => machine.set(Some(m)),
                Reading::Failed(e) => error.set(Some(e)),
                Reading::Sample(s) => {
                    let mut history = history.write();
                    if history.len() == HISTORY {
                        history.remove(0);
                    }
                    history.push(s.cpu);
                    now.set(Some(*s));
                }
            }
        }
    });

    let subtitle = match (&*machine.read(), &*now.read()) {
        (Some(m), s) => {
            let up = s.as_ref().and_then(|s| s.uptime_seconds).map(format::uptime);
            [Some(m.os.clone()), Some(format!("{}（{} 核心）", m.cpu, m.cores)), up.map(|u| format!("已開機 {u}"))]
                .into_iter()
                .flatten()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" · ")
        }
        _ => String::new(),
    };
    rsx! {
        header { class: "page-head",
            div {
                h1 { "系統狀態" }
                p { class: "sub", "{subtitle}" }
            }
        }
        if let Some(e) = error.read().as_ref() {
            p { class: "empty", "⚠︎ {e}" }
        } else if let Some(s) = now.read().as_ref() {
            Live { s: s.clone(), history: history.read().clone() }
        } else {
            p { class: "empty dim", "正在讀取…" }
        }
    }
}

#[component]
fn Live(s: Snapshot, history: Vec<f32>) -> Element {
    let share = |part: u64, whole: u64| part as f64 * 100.0 / whole.max(1) as f64;
    let memory = share(s.memory_used, s.memory_total);
    let disk_used = s.disk_total.saturating_sub(s.disk_free);
    let disk = share(disk_used, s.disk_total);
    let (memory_level, disk_level) = (Level::above(memory, 85.0, 95.0), Level::above(disk, 85.0, 95.0));

    rsx! {
        section { class: "card",
            div { class: "card-head",
                h2 { "處理器" }
                if let Some(t) = s.cpu_temperature { span { class: "dim", "最高 {t:.0}°C" } }
            }
            div { class: "cpu",
                div { class: "value hero", "{s.cpu:.0}%" }
                Trend { values: history, slots: HISTORY, seconds_apart: INTERVAL.as_secs() as usize }
            }
            div { class: "cores", role: "group", aria_label: "各核心使用率",
                for (i, core) in s.cores.iter().enumerate() {
                    div { key: "{i}", class: "core", title: "核心 {i + 1}：{core:.0}%",
                        div { height: "{core.clamp(0.0, 100.0)}%" }
                    }
                }
            }
            div { class: "axis small dim", span { "各核心使用率" } span { "上圖為最近 2 分鐘" } }
        }
        div { class: "two",
            section { class: "card",
                div { class: "card-head", h2 { "記憶體" } Warning { level: memory_level, text: "偏高" } }
                div { class: "value", "{memory:.0}%" }
                Meter { percent: memory, level: memory_level, label: "記憶體使用率" }
                p { class: "small dim",
                    "已用 {format::bytes(s.memory_used)} / {format::bytes(s.memory_total)}"
                    if s.swap_used > 0 { " · 置換空間 {format::bytes(s.swap_used)}" }
                }
            }
            section { class: "card",
                div { class: "card-head", h2 { "磁碟" } Warning { level: disk_level, text: "空間不足" } }
                div { class: "value", "{format::bytes(s.disk_free)} 可用" }
                Meter { percent: disk, level: disk_level, label: "磁碟使用率" }
                p { class: "small dim", "已用 {format::bytes(disk_used)} / {format::bytes(s.disk_total)}（{disk:.0}%）" }
            }
            section { class: "card",
                h2 { "網路" }
                dl { class: "pairs",
                    dt { "↓ 下載" } dd { "{format::bytes(s.download as u64)}/秒" }
                    dt { "↑ 上傳" } dd { "{format::bytes(s.upload as u64)}/秒" }
                }
            }
            section { class: "card",
                h2 { "電池" }
                if let Some(b) = &s.battery {
                    dl { class: "pairs",
                        dt { "電量" }
                        dd {
                            "{b.charge:.0}%"
                            if b.charging { "，充電中" } else if b.on_battery { "，使用電池" }
                        }
                        dt { "健康度" } dd { "{b.health:.0}%" }
                        if let Some(cycles) = b.cycles { dt { "循環次數" } dd { "{cycles}" } }
                    }
                } else {
                    p { class: "dim", "這台電腦沒有電池。" }
                }
            }
        }
    }
}

#[component]
fn Warning(level: Level, text: &'static str) -> Element {
    match level {
        Level::Normal => rsx! {},
        _ => rsx! { span { class: "warn-label", "⚠︎ {text}" } },
    }
}
