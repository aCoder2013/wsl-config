use anyhow::{Context, Result};
use std::fs;
use std::process::Command;

#[derive(Clone, Copy, Debug, Default, clap::ValueEnum)]
pub enum HostFrom {
    #[default]
    Gateway,
    Resolv,
}

pub fn detect_host(source: HostFrom) -> Result<String> {
    match source {
        HostFrom::Gateway => default_gateway(),
        HostFrom::Resolv => from_resolv(),
    }
}

fn default_gateway() -> Result<String> {
    let output = Command::new("ip")
        .args(["route", "show", "default"])
        .output()
        .context("failed to run `ip route show default`")?;
    if !output.status.success() {
        anyhow::bail!(
            "`ip route` failed (status {}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    let text = String::from_utf8_lossy(&output.stdout);
    for line in text.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 3 && parts[0] == "default" && parts[1] == "via" {
            return Ok(parts[2].to_string());
        }
    }
    anyhow::bail!(
        "could not parse default gateway from `ip route show default` output:\n{}",
        text.trim_end()
    );
}

fn from_resolv() -> Result<String> {
    let content =
        fs::read_to_string("/etc/resolv.conf").context("failed to read /etc/resolv.conf")?;
    for raw in content.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut it = line.split_whitespace();
        if it.next() != Some("nameserver") {
            continue;
        }
        let Some(ip) = it.next() else {
            continue;
        };
        return Ok(ip.to_string());
    }
    anyhow::bail!("no nameserver found in /etc/resolv.conf")
}
