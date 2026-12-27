use chrono::{Datelike, NaiveDate};
use devtally_core::project::{Language, Week};
use dioxus::prelude::*;

use crate::format;

/// More columns than this become too thin to point at.
const MAX_COLUMNS: usize = 60;
/// Categorical slots available in the style sheet; the rest is grouped as "其他".
const LANGUAGE_COLORS: usize = 5;

#[derive(Debug, Clone, PartialEq)]
struct Column {
    label: String,
    mine: usize,
    others: usize,
}

/// Weeks when they fit, otherwise months, otherwise years.
fn columns(weeks: &[Week]) -> (&'static str, Vec<Column>) {
    type Label = fn(NaiveDate) -> String;
    let scales: [(&str, Label); 3] = [
        ("每週", |d| format!("{} 起一週", d.format("%Y/%-m/%-d"))),
        ("每月", |d| d.format("%Y/%-m").to_string()),
        ("每年", |d| d.year().to_string()),
    ];
    let mut result = ("每週", Vec::new());
    for (name, label) in scales {
        let mut columns: Vec<Column> = Vec::new();
        for week in weeks {
            let label = label(week.monday);
            match columns.last_mut() {
                Some(last) if last.label == label => {
                    last.mine += week.mine;
                    last.others += week.others;
                }
                _ => columns.push(Column { label, mine: week.mine, others: week.others }),
            }
        }
        let fits = columns.len() <= MAX_COLUMNS;
        result = (name, columns);
        if fits {
            break;
        }
    }
    result
}

#[component]
pub fn Activity(weeks: Vec<Week>) -> Element {
    let (scale, columns) = columns(&weeks);
    let top = columns.iter().map(|c| c.mine + c.others).max().unwrap_or(0).max(1);
    let percent = |n: usize| n as f64 * 100.0 / top as f64;
    let (first, last) = match (columns.first(), columns.last()) {
        (Some(a), Some(b)) => (a.label.clone(), b.label.clone()),
        _ => return rsx! {},
    };
    let count = columns.len();
    let with_others = columns.iter().any(|c| c.others > 0);

    rsx! {
        section { class: "card",
            div { class: "card-head",
                h2 { "{scale}提交數" }
                if with_others {
                    div { class: "legend",
                        span { i { class: "swatch mine" } "我" }
                        span { i { class: "swatch others" } "其他人" }
                    }
                }
            }
            div { class: "plot",
                div { class: "axis-top small dim", "{format::count(top)}" }
                div { class: "columns", role: "img", aria_label: "{scale}提交數長條圖，數值見下方表格",
                    for (i, c) in columns.iter().enumerate() {
                        div { key: "{c.label}", class: "column {tip_side(i, count)}",
                            div { class: "stack",
                                if c.others > 0 { div { class: "bar others", height: "{percent(c.others)}%" } }
                                if c.mine > 0 { div { class: "bar mine", height: "{percent(c.mine)}%" } }
                            }
                            div { class: "tip",
                                strong { "{c.label}" }
                                span { "我 {format::count(c.mine)}" }
                                if with_others { span { "其他人 {format::count(c.others)}" } }
                            }
                        }
                    }
                }
                div { class: "axis small dim", span { "{first}" } span { "{last}" } }
            }
            details {
                summary { class: "small dim", "以表格顯示" }
                table { class: "compact",
                    thead { tr { th { "期間" } th { class: "num", "我" } th { class: "num", "其他人" } } }
                    tbody {
                        for c in columns.iter().rev().filter(|c| c.mine + c.others > 0) {
                            tr { key: "{c.label}",
                                td { "{c.label}" }
                                td { class: "num", "{format::count(c.mine)}" }
                                td { class: "num", "{format::count(c.others)}" }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Keeps tooltips inside the card at either end.
fn tip_side(index: usize, count: usize) -> &'static str {
    match index * 4 / count.max(1) {
        0 => "tip-right",
        3 => "tip-left",
        _ => "",
    }
}

#[component]
pub fn Languages(languages: Vec<Language>) -> Element {
    let total: usize = languages.iter().map(|l| l.code).sum();
    if total == 0 {
        return rsx! { p { class: "dim", "沒有可辨識的程式碼。" } };
    }
    let mut parts: Vec<(String, usize, String)> = languages
        .iter()
        .take(LANGUAGE_COLORS)
        .enumerate()
        .map(|(i, l)| (l.name.clone(), l.code, format!("lang-{}", i + 1)))
        .collect();
    let rest: usize = languages.iter().skip(LANGUAGE_COLORS).map(|l| l.code).sum();
    if rest > 0 {
        parts.push(("其他".into(), rest, "lang-rest".into()));
    }
    let share = |n: usize| n as f64 * 100.0 / total as f64;
    rsx! {
        div { class: "split", role: "img", aria_label: "語言比例，數值見下方清單",
            for (name, code, class) in parts.iter() {
                div { key: "{name}", class: "{class}", flex_grow: "{share(*code)}", title: "{name} {share(*code):.1}%" }
            }
        }
        ul { class: "rows",
            for (name, code, class) in parts.iter() {
                li { key: "{name}",
                    span { i { class: "swatch {class}" } "{name}" }
                    span { class: "num",
                        "{share(*code):.1}%"
                        span { class: "dim", " · {format::count(*code)} 行" }
                    }
                }
            }
        }
    }
}

/// A filled track. `level` picks the severity colour; the caller always prints the number too.
#[component]
pub fn Meter(percent: f64, #[props(default)] level: Level, label: String) -> Element {
    let class = match level {
        Level::Normal => "meter",
        Level::Warning => "meter warning",
        Level::Critical => "meter critical",
    };
    let percent = percent.clamp(0.0, 100.0);
    rsx! {
        div {
            class,
            role: "meter",
            aria_label: label,
            aria_valuemin: "0",
            aria_valuemax: "100",
            aria_valuenow: "{percent:.0}",
            div { width: "{percent}%" }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Level {
    #[default]
    Normal,
    Warning,
    Critical,
}

impl Level {
    pub fn above(value: f64, warning: f64, critical: f64) -> Self {
        if value >= critical {
            Self::Critical
        } else if value >= warning {
            Self::Warning
        } else {
            Self::Normal
        }
    }
}

/// A percentage over time, newest on the right, `slots` samples wide.
#[component]
pub fn Trend(values: Vec<f32>, slots: usize, seconds_apart: usize) -> Element {
    let offset = slots.saturating_sub(values.len());
    let x = |i: usize| (offset + i) as f64 * 100.0 / (slots - 1) as f64;
    let y = |v: f32| 100.0 - f64::from(v.clamp(0.0, 100.0));
    let line: String =
        values.iter().enumerate().map(|(i, v)| format!("{:.2},{:.2} ", x(i), y(*v))).collect();
    let area = format!("{:.2},100 {line}100,100", x(0));
    let newest = values.len().saturating_sub(1);
    rsx! {
        div { class: "trend",
            svg { view_box: "0 0 100 100", preserve_aspect_ratio: "none", "aria-hidden": "true",
                if values.len() > 1 {
                    polygon { points: area }
                    polyline { points: line, "vector-effect": "non-scaling-stroke" }
                }
            }
            div { class: "hits",
                for slot in 0..slots {
                    div { key: "{slot}", class: "column {tip_side(slot, slots)}",
                        if let Some(value) = slot.checked_sub(offset).and_then(|i| values.get(i).map(|v| (i, v))) {
                            div { class: "tip",
                                strong { "{value.1:.0}%" }
                                span { if value.0 == newest { "現在" } else { "{(newest - value.0) * seconds_apart} 秒前" } }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Days;

    fn weeks(n: u64) -> Vec<Week> {
        let start = NaiveDate::from_ymd_opt(2015, 1, 5).unwrap();
        (0..n).map(|i| Week { monday: start + Days::new(7 * i), mine: 1, others: 2 }).collect()
    }

    #[test]
    fn long_histories_are_grouped_without_losing_commits() {
        for (n, scale) in [(53, "每週"), (60, "每週"), (61, "每月"), (270, "每年")] {
            let (name, columns) = columns(&weeks(n));
            assert_eq!(name, scale, "{n} weeks");
            assert_eq!(columns.iter().map(|c| c.mine).sum::<usize>(), n as usize);
            assert!(columns.len() <= MAX_COLUMNS);
        }
        assert!(columns(&[]).1.is_empty());
    }
}
