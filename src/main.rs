mod host;
mod paths;
mod proxy;
mod shell_rc;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use std::env;
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};

use crate::host::{detect_host, HostFrom};
use crate::paths::proxy_env_path;
use crate::proxy::{preview_urls, write_proxy_clear, write_proxy_env, ProxyMode};
use crate::shell_rc::{ensure_init, remove_block};

#[derive(Parser)]
#[command(
    name = "wsl-config",
    version,
    about = "WSL helper: proxy env file and optional shell rc hook",
    long_about = None
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Manage proxy environment file ($XDG_CONFIG_HOME/wsl-config/proxy.env)
    Proxy {
        #[command(subcommand)]
        action: ProxyAction,
    },
    /// Inject or remove a source line in ~/.bashrc / ~/.zshrc
    Shell {
        #[command(subcommand)]
        action: ShellAction,
    },
}

#[derive(Subcommand)]
enum ProxyAction {
    /// Write proxy.env using detected or supplied Windows host IP
    Apply {
        #[arg(long, help = "Windows host IP (skips auto-detection)")]
        host: Option<String>,
        #[arg(long, value_enum, default_value_t = HostFrom::Gateway)]
        host_from: HostFrom,
        #[arg(long, default_value_t = 7890)]
        http_port: u16,
        #[arg(long, default_value_t = 7891)]
        socks_port: u16,
        #[arg(long, value_enum, default_value_t = ProxyMode::Http)]
        mode: ProxyMode,
        /// Skip confirmation (required in non-interactive use)
        #[arg(short = 'y', long)]
        yes: bool,
    },
    /// Replace proxy.env with a snippet that unsets proxy variables
    Clear,
    /// Show detection, preview URLs, and current environment
    Show {
        #[arg(long)]
        host: Option<String>,
        #[arg(long, value_enum, default_value_t = HostFrom::Gateway)]
        host_from: HostFrom,
        #[arg(long, default_value_t = 7890)]
        http_port: u16,
        #[arg(long, default_value_t = 7891)]
        socks_port: u16,
        #[arg(long, value_enum, default_value_t = ProxyMode::Http)]
        mode: ProxyMode,
    },
}

#[derive(Subcommand)]
enum ShellAction {
    /// Append a guarded block that sources proxy.env
    Init {
        #[arg(long, value_enum, default_value_t = ShellChoice::Auto)]
        shell: ShellChoice,
    },
    /// Remove the managed block from the shell rc
    Deinit {
        #[arg(long, value_enum, default_value_t = ShellChoice::Auto)]
        shell: ShellChoice,
    },
}

#[derive(Clone, Copy, Debug, Default, ValueEnum)]
enum ShellChoice {
    #[default]
    Auto,
    Bash,
    Zsh,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Proxy { action } => match action {
            ProxyAction::Apply {
                host,
                host_from,
                http_port,
                socks_port,
                mode,
                yes,
            } => {
                let win_host = resolve_host(host, host_from)?;
                let path = proxy_env_path()?;
                confirm_write_proxy(yes, &win_host, http_port, socks_port, mode, &path)?;
                write_proxy_env(&path, &win_host, http_port, socks_port, mode)?;
                println!("Wrote {}", path.display());
                println!("\nOpen a new shell, or run:\n  source {}", path.display());
                println!(
                    "\nTip: if connections fail, ensure the Windows proxy allows LAN access \
                     and is not bound only to 127.0.0.1."
                );
            }
            ProxyAction::Clear => {
                let path = proxy_env_path()?;
                write_proxy_clear(&path)?;
                println!("Wrote clear/unset snippet to {}", path.display());
                println!("Open a new shell, or run:\n  source {}", path.display());
            }
            ProxyAction::Show {
                host,
                host_from,
                http_port,
                socks_port,
                mode,
            } => {
                let gateway = detect_host(HostFrom::Gateway).ok();
                let resolv = detect_host(HostFrom::Resolv).ok();
                println!("Detected host candidates:");
                println!(
                    "  gateway (ip route): {}",
                    gateway.as_deref().unwrap_or("(unavailable)")
                );
                println!(
                    "  resolv nameserver: {}",
                    resolv.as_deref().unwrap_or("(unavailable)")
                );
                let win_host = resolve_host(host, host_from)?;
                println!("\nEffective host: {win_host}");
                println!(
                    "Preview:\n{}",
                    preview_urls(&win_host, http_port, socks_port, mode)
                );
                println!("\nCurrent shell environment:");
                for key in [
                    "http_proxy",
                    "https_proxy",
                    "HTTP_PROXY",
                    "HTTPS_PROXY",
                    "all_proxy",
                    "ALL_PROXY",
                    "no_proxy",
                    "NO_PROXY",
                ] {
                    match env::var(key) {
                        Ok(v) => println!("  {key}={v}"),
                        Err(_) => println!("  {key}: (unset)"),
                    }
                }
                println!("\nproxy.env path: {}", proxy_env_path()?.display());
                println!(
                    "Tip: Windows proxy must accept connections from the WSL network, not only from localhost."
                );
            }
        },
        Commands::Shell { action } => match action {
            ShellAction::Init { shell } => {
                let paths = shell_rc_targets(shell)?;
                let proxy_path = proxy_env_path()?;
                let p = proxy_path.to_string_lossy();
                let source_line = format!("[ -f \"{p}\" ] && . \"{p}\"");
                for rc in paths {
                    let added =
                        ensure_init(&rc, &source_line).with_context(|| format!("init {}", rc.display()))?;
                    if added {
                        println!("Added wsl-config block to {}", rc.display());
                    } else {
                        println!("Already present in {}", rc.display());
                    }
                }
            }
            ShellAction::Deinit { shell } => {
                let paths = shell_rc_targets(shell)?;
                for rc in paths {
                    let removed = remove_block(&rc).with_context(|| format!("deinit {}", rc.display()))?;
                    if removed {
                        println!("Removed wsl-config block from {}", rc.display());
                    } else {
                        println!("No wsl-config block in {}", rc.display());
                    }
                }
            }
        },
    }
    Ok(())
}

fn confirm_write_proxy(
    yes: bool,
    win_host: &str,
    http_port: u16,
    socks_port: u16,
    mode: ProxyMode,
    path: &Path,
) -> Result<()> {
    if yes {
        return Ok(());
    }

    let stdin = io::stdin();
    if !stdin.is_terminal() {
        anyhow::bail!(
            "not a TTY: refusing to write proxy.env without confirmation. \
             Re-run with --yes (-y), or run interactively."
        );
    }

    println!("\n即将写入代理配置（请核对端口与 Windows 代理软件一致）:");
    println!("  文件:     {}", path.display());
    println!("  主机:     {win_host}");
    println!("  模式:     {mode:?}");
    println!("  HTTP 端口: {http_port}");
    println!("  SOCKS 端口:{socks_port}");
    println!("\n{}", preview_urls(win_host, http_port, socks_port, mode));

    print!("\n确认写入? [y/N] ");
    io::stdout().flush()?;

    let mut line = String::new();
    stdin.read_line(&mut line)?;
    let ok = matches!(line.trim().to_lowercase().as_str(), "y" | "yes");
    if !ok {
        anyhow::bail!("已取消");
    }
    Ok(())
}

fn resolve_host(host: Option<String>, host_from: HostFrom) -> Result<String> {
    if let Some(h) = host {
        return Ok(h);
    }
    detect_host(host_from).context("failed to detect Windows host; pass --host manually")
}

fn shell_rc_targets(choice: ShellChoice) -> Result<Vec<PathBuf>> {
    let home = dirs::home_dir().context("could not resolve home directory")?;
    Ok(match choice {
        ShellChoice::Bash => vec![home.join(".bashrc")],
        ShellChoice::Zsh => vec![home.join(".zshrc")],
        ShellChoice::Auto => {
            let shell = env::var("SHELL").unwrap_or_default();
            if shell.ends_with("zsh") {
                vec![home.join(".zshrc")]
            } else if shell.ends_with("bash") {
                vec![home.join(".bashrc")]
            } else if home.join(".zshrc").exists() {
                vec![home.join(".zshrc")]
            } else {
                vec![home.join(".bashrc")]
            }
        }
    })
}
