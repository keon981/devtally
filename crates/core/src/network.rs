//! Addresses. Nothing here touches the internet except [`public_ip`], which runs only when asked.

use std::{
    net::{IpAddr, Ipv4Addr},
    process::Command,
};

use anyhow::{Context, Result, ensure};
use sysinfo::Networks;

use crate::status::is_physical;

/// Answers with nothing but the caller's address.
const PUBLIC_IP_SERVICE: &str = "https://api.ipify.org";

pub fn local_addresses() -> Vec<(String, Ipv4Addr)> {
    let Ok(networks) = Networks::new_with_refreshed_list() else {
        return Vec::new();
    };
    let mut found: Vec<(String, Ipv4Addr)> = networks
        .iter()
        .map(|(name, data)| (name.to_string_lossy().into_owned(), data))
        .filter(|(name, _)| is_physical(name))
        .flat_map(|(name, data)| data.ip_networks().iter().map(move |n| (name.clone(), n.addr)))
        .filter_map(|(name, addr)| match addr {
            IpAddr::V4(v4) if !v4.is_link_local() => Some((name, v4)),
            _ => None,
        })
        .collect();
    found.sort();
    found
}

/// The proxy set in macOS's network settings, as a URL `curl` understands.
pub fn system_proxy() -> Option<String> {
    let out = Command::new("scutil").arg("--proxy").output().ok()?;
    parse_scutil(&String::from_utf8_lossy(&out.stdout))
}

fn parse_scutil(text: &str) -> Option<String> {
    let value = |key: &str| {
        text.lines().find_map(|line| {
            let (name, value) = line.split_once(" : ")?;
            (name.trim() == key).then(|| value.trim().to_owned())
        })
    };
    [("HTTPS", "http"), ("SOCKS", "socks5h"), ("HTTP", "http")].iter().find_map(|(kind, scheme)| {
        (value(&format!("{kind}Enable"))? == "1").then_some(())?;
        let host = value(&format!("{kind}Proxy"))?;
        let port = value(&format!("{kind}Port"))?;
        let host = if host.contains(':') { format!("[{host}]") } else { host };
        Some(format!("{scheme}://{host}:{port}"))
    })
}

/// Asks an outside service which address it sees. `None` goes out directly, past any proxy.
pub fn public_ip(proxy: Option<&str>) -> Result<IpAddr> {
    let mut curl = Command::new("curl");
    curl.args(["-sS", "--fail", "--max-time", "8"]);
    match proxy {
        Some(url) => curl.args(["--proxy", url]),
        None => curl.args(["--noproxy", "*"]),
    };
    let out = curl.arg(PUBLIC_IP_SERVICE).output().context("無法執行 curl")?;
    ensure!(out.status.success(), "查詢失敗：{}", String::from_utf8_lossy(&out.stderr).trim());
    String::from_utf8_lossy(&out.stdout).trim().parse().context("查詢服務回傳了看不懂的內容")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_scutil_output() {
        let on = "<dictionary> {\n  HTTPEnable : 1\n  HTTPPort : 8888\n  HTTPProxy : 10.0.0.1\n  \
                  HTTPSEnable : 1\n  HTTPSPort : 7890\n  HTTPSProxy : 127.0.0.1\n  SOCKSEnable : 0\n}";
        assert_eq!(parse_scutil(on).as_deref(), Some("http://127.0.0.1:7890"));
        let socks = "  HTTPSEnable : 0\n  SOCKSEnable : 1\n  SOCKSPort : 1080\n  SOCKSProxy : ::1\n";
        assert_eq!(parse_scutil(socks).as_deref(), Some("socks5h://[::1]:1080"));
        assert_eq!(parse_scutil("<dictionary> {\n  HTTPEnable : 0\n}"), None);
    }
}
