use anyhow::{Context, Result};
use std::path::PathBuf;

pub fn wsl_config_dir() -> Result<PathBuf> {
    let base = dirs::config_dir().context("could not resolve config directory (XDG_CONFIG_HOME)")?;
    Ok(base.join("wsl-config"))
}

pub fn proxy_env_path() -> Result<PathBuf> {
    Ok(wsl_config_dir()?.join("proxy.env"))
}
