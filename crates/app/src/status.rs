use std::{cmp::Reverse, collections::BTreeMap, net::IpAddr, time::Duration};

use devtally_core::{
    network,
    project::Language,
    status::{Machine, Snapshot},
};
use dioxus::prelude::*;

use crate::{
    chart::{Languages, Level, Meter, Trend},
    format,
    monitor::{Reading, watch},
    state::App,
};

const INTERVAL: Duration = Duration::from_secs(2);
const HISTORY: usize = 60;

#[component]
pub fn StatusPage(app: App) -> Element {
    let mut machine = use_signal(|| None::<Machine>);
    let mut now = use_signal(|| None::<Snapshot>);
    let mut history = use_signal(Vec::<f32>::new);
    let mut error = use_signal(|| None::<String>);

    // Leaving the page drops the future, which stops the sampling.
    use_future(move || {
        watch(INTERVAL, move |reading| match reading {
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
        })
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
            div { class: "two",
                Addresses {}
                ProjectShare { app, disk_total: s.disk_total }
            }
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
                    dt { "開機後累計" } dd { "↓ {format::bytes(s.downloaded)}　↑ {format::bytes(s.uploaded)}" }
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

#[component]
fn Addresses() -> Element {
    let known = use_resource(|| async {
        tokio::task::spawn_blocking(|| (network::local_addresses(), network::system_proxy()))
            .await
            .unwrap_or_default()
    });
    let mut looking = use_signal(|| false);
    let mut public = use_signal(Vec::<(&'static str, Result<IpAddr, String>)>::new);

    let look_up = move |_| async move {
        looking.set(true);
        let proxy = known.read().as_ref().and_then(|(_, proxy)| proxy.clone());
        let ask = |label, proxy: Option<String>| async move {
            let answer = tokio::task::spawn_blocking(move || network::public_ip(proxy.as_deref())).await;
            (label, answer.map_err(|e| e.to_string()).and_then(|r| r.map_err(|e| format!("{e:#}"))))
        };
        let mut answers = vec![ask("公開 IP", None).await];
        if proxy.is_some() {
            answers.push(ask("經代理的公開 IP", proxy).await);
        }
        public.set(answers);
        looking.set(false);
    };

    let (local, proxy) = known.read().clone().unwrap_or_default();
    rsx! {
        section { class: "card",
            h2 { "IP 位址" }
            dl { class: "pairs selectable",
                for (interface, address) in local.iter() {
                    dt { "本機（{interface}）" } dd { "{address}" }
                }
                if local.is_empty() { dt { "本機" } dd { "沒有連上網路" } }
                dt { "系統代理" } dd { if let Some(url) = &proxy { "{url}" } else { "未使用" } }
                for (label, answer) in public.read().iter() {
                    dt { "{label}" }
                    dd { match answer { Ok(ip) => rsx! { "{ip}" }, Err(e) => rsx! { "⚠︎ {e}" } } }
                }
            }
            div { class: "card-head",
                span { class: "small dim", "查詢公開 IP 會連線到 api.ipify.org。" }
                button { class: "pill", disabled: looking(), onclick: look_up,
                    if looking() { "查詢中…" } else { "查詢公開 IP" }
                }
            }
        }
    }
}

/// How much of the disk the scanned projects take, and what they are written in.
#[component]
fn ProjectShare(app: App, disk_total: u64) -> Element {
    let rows = app.rows.read();
    let measured: Vec<_> = rows.iter().filter(|r| r.size.is_some()).collect();
    let bytes: u64 = measured.iter().filter_map(|r| r.size).sum();
    let percent = match bytes as f64 * 100.0 / disk_total.max(1) as f64 {
        p if p < 0.1 => "不到 0.1%".to_owned(),
        p => format!("{p:.1}%"),
    };
    let languages = total_languages(measured.iter().flat_map(|r| &r.languages));

    rsx! {
        section { class: "card",
            div { class: "card-head",
                h2 { "專案佔用" }
                span { class: "small dim", "{measured.len()} / {rows.len()} 個專案" }
            }
            if rows.is_empty() {
                p { class: "dim", "還沒有掃描到專案。" }
            } else {
                div { class: "value", "{format::bytes(bytes)}" }
                p { class: "small dim", "佔磁碟 {percent}" }
                Languages { languages }
            }
        }
    }
}

fn total_languages<'a>(all: impl Iterator<Item = &'a Language>) -> Vec<Language> {
    let mut totals: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for language in all {
        let total = totals.entry(&language.name).or_default();
        total.0 += language.code;
        total.1 += language.files;
    }
    let mut languages: Vec<Language> = totals
        .into_iter()
        .map(|(name, (code, files))| Language { name: name.into(), code, files })
        .collect();
    languages.sort_by_key(|l| Reverse(l.code));
    languages
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_add_up_across_projects() {
        let l = |name: &str, code, files| Language { name: name.into(), code, files };
        let all = [l("Rust", 10, 1), l("Go", 50, 2), l("Rust", 45, 3)];
        assert_eq!(total_languages(all.iter()), [l("Rust", 55, 4), l("Go", 50, 2)]);
    }
}
