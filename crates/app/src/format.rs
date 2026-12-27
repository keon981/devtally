use chrono::{DateTime, Local};

pub fn bytes(n: u64) -> String {
    // Decimal units, as Finder and Disk Utility show them.
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = n as f64;
    let mut unit = 0;
    while value >= 999.5 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    if unit == 0 || value >= 99.95 {
        format!("{value:.0} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

pub fn count(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Estimates do not deserve minute precision once they pass a few hours.
pub fn duration(minutes: i64) -> String {
    match minutes {
        0 => "—".into(),
        1..60 => format!("{minutes} 分鐘"),
        60..600 => format!("{:.1} 小時", minutes as f64 / 60.0),
        _ => format!("{} 小時", count(((minutes + 30) / 60) as usize)),
    }
}

pub fn ago(time: i64, now: DateTime<Local>) -> String {
    let seconds = now.timestamp() - time;
    match seconds {
        ..60 => "剛剛".into(),
        60..3600 => format!("{} 分鐘前", seconds / 60),
        3600..86_400 => format!("{} 小時前", seconds / 3600),
        86_400..2_592_000 => format!("{} 天前", seconds / 86_400),
        2_592_000..31_536_000 => format!("{} 個月前", seconds / 2_592_000),
        _ => format!("{} 年前", seconds / 31_536_000),
    }
}

pub fn uptime(seconds: u64) -> String {
    let (days, hours, minutes) = (seconds / 86_400, seconds / 3600 % 24, seconds / 60 % 60);
    match (days, hours) {
        (0, 0) => format!("{minutes} 分鐘"),
        (0, _) => format!("{hours} 小時 {minutes} 分"),
        _ => format!("{days} 天 {hours} 小時"),
    }
}

/// Shortens the home folder to `~`.
pub fn path(path: &std::path::Path) -> String {
    match std::env::home_dir().and_then(|home| path.strip_prefix(home).ok().map(|p| p.to_owned())) {
        Some(rest) if rest.as_os_str().is_empty() => "~".into(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_naturally() {
        assert_eq!(bytes(0), "0 B");
        assert_eq!(bytes(999), "999 B");
        assert_eq!(bytes(1_500), "1.5 KB");
        assert_eq!(bytes(999_600), "1.0 MB");
        assert_eq!(bytes(123_456_789_000), "123 GB");
        assert_eq!((count(7), count(1234), count(1_234_567)), ("7".into(), "1,234".into(), "1,234,567".into()));
        assert_eq!((duration(0), duration(59), duration(90)), ("—".into(), "59 分鐘".into(), "1.5 小時".into()));
        assert_eq!(duration(74_100), "1,235 小時");
        assert_eq!((uptime(300), uptime(90_000)), ("5 分鐘".into(), "1 天 1 小時".into()));
    }

    #[test]
    fn relative_time_covers_every_scale() {
        let now = Local::now();
        let back = |s: i64| ago(now.timestamp() - s, now);
        assert_eq!(back(-500), "剛剛");
        assert_eq!(back(3599), "59 分鐘前");
        assert_eq!(back(86_400), "1 天前");
        assert_eq!(back(364 * 86_400), "12 個月前");
        assert_eq!(back(800 * 86_400), "2 年前");
    }
}
