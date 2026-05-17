# wsl-config

在 **WSL2** 里快速维护代理相关环境变量：把 Windows 上运行的代理（如 Clash）暴露给 Linux 侧使用。通过生成可 `source` 的 `proxy.env`，并可选择在 `~/.bashrc` / `~/.zshrc` 中自动加载。

## 功能概览

- 自动探测 Windows 在虚拟网络中的地址（默认取 `ip route` 的默认网关）
- 写入 `http_proxy` / `https_proxy` / `all_proxy` 及对应大写变量、`no_proxy`
- `proxy apply` 在**交互终端**下会列出主机、端口与模式并**确认后再写入**；脚本或 CI 使用 `-y` / `--yes`
- `shell init` / `shell deinit`：向 shell 配置中插入或移除受管理的 `source` 片段

## 前提条件

1. **WSL2** 环境（默认网关一般为 Windows 主机）。
2. Windows 上的代理**允许来自局域网的连接**（或监听 `0.0.0.0`），**不要**仅绑定 `127.0.0.1`，否则 WSL 无法连通。
3. 端口与本地代理软件一致（默认假设 HTTP **7890**、SOCKS5 **7891**，与常见 Clash 默认一致，可用参数修改）。

## 安装

在本仓库目录下：

```bash
cargo install --path .
```

安装完成后可直接使用 `wsl-config`（确保 `~/.cargo/bin` 在 `PATH` 中）。

本地调试：

```bash
cargo run -- <子命令>
```

## 配置文件位置

写入文件路径：

- `$XDG_CONFIG_HOME/wsl-config/proxy.env`
- 若未设置 `XDG_CONFIG_HOME`，则为 `~/.config/wsl-config/proxy.env`

`shell init` 会在选定的 rc 文件中加入一行：若该文件存在则 `source` 上述路径（使用绝对路径）。

## 命令说明

顶层：

```text
wsl-config <COMMAND>
```

### `proxy show`

查看探测到的候选地址、最终使用的主机、按当前参数预览的代理 URL，以及**当前 shell** 里已设置的代理相关环境变量。

```bash
wsl-config proxy show
```

常用选项（与 `apply` 类似，用于预览）：

| 选项 | 说明 | 默认值 |
|------|------|--------|
| `--host` | 指定 Windows 主机 IP，跳过自动探测 | 无 |
| `--host-from` | `gateway`：默认网关；`resolv`：`/etc/resolv.conf` 的 nameserver | `gateway` |
| `--http-port` | HTTP 代理端口 | `7890` |
| `--socks-port` | SOCKS5 端口 | `7891` |
| `--mode` | `http`：仅 HTTP(S)；`socks5`：仅 ALL_PROXY；`both`：两者 | `http` |

### `proxy apply`

根据主机与端口生成/覆盖 `proxy.env`。

- **交互终端**：打印摘要后提示「确认写入? [y/N]」，仅 `y` / `yes` 会写入。
- **非 TTY**（管道、部分自动化环境）：必须加 `-y` / `--yes`，否则会报错退出。

```bash
# 交互确认（HTTP 模式，默认端口）
wsl-config proxy apply

# 同时写 HTTP 与 SOCKS
wsl-config proxy apply --mode both

# 指定端口与主机
wsl-config proxy apply --http-port 7897 --socks-port 7898 --host 172.31.208.1

# 脚本 / CI
wsl-config proxy apply --yes
```

### `proxy clear`

将 `proxy.env` 替换为仅包含 `unset` 的片段；新开 shell 或执行 `source …/proxy.env` 后清除这些变量。

```bash
wsl-config proxy clear
```

### `shell init` / `shell deinit`

在 **`~/.bashrc`** 或 **`~/.zshrc`** 中插入/删除一段带标记的块，用于自动 `source` `proxy.env`。

```bash
# 按 $SHELL 或已有 rc 自动选择（默认）
wsl-config shell init

# 显式指定
wsl-config shell init --shell bash
wsl-config shell init --shell zsh

# 移除受管理块
wsl-config shell deinit
wsl-config shell deinit --shell zsh
```

若已插入过管理块，再次 `shell init` 不会重复添加。

## 推荐使用流程

1. 在 Windows 上开好代理，并开启「允许局域网连接」。
2. `wsl-config proxy show` 确认网关 IP 与端口 preview 是否合理。
3. `wsl-config proxy apply`（按提示确认），或 `wsl-config proxy apply -y`。
4. 当前终端立即生效：

   ```bash
   source "${XDG_CONFIG_HOME:-$HOME/.config}/wsl-config/proxy.env"
   ```

5. （可选）`wsl-config shell init`，之后新开的 shell 会自动加载。
6. 不用代理时：`wsl-config proxy clear`，再 `source` 同上路径，或开新终端。

## 常见问题

| 现象 | 可能原因 |
|------|----------|
| 应用后仍无法访问外网 | Windows 代理只监听 `127.0.0.1`；需在代理软件中允许 LAN / 监听 `0.0.0.0`。 |
| 重启 WSL 或电脑后失效 | Windows 侧 IP 可能变化；重新执行 `proxy apply` 更新 `proxy.env`。 |
| `apply` 提示非 TTY | 在脚本或管道中运行需加 `--yes`。 |
| 与 `resolv` 探测结果不一致 | 部分环境 `nameserver` 不是 Windows 主机；优先用默认 `gateway`，必要时 `--host` 手动指定。 |

## 开发与自检

```bash
cargo build
cargo clippy
```

查看内置帮助：

```bash
wsl-config --help
wsl-config proxy apply --help
wsl-config shell init --help
```
