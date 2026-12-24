# scoopup

`scoopup` 是 Scoop 的工具链管理器，负责安装、切换和更新工具链、目标平台与可选组件。它可以独立运行，无需预装 Scoop 编译器、LLVM 或 Python。[查看源码](https://github.com/scoop-lang/scoopup)。

从 `0.7.0` 起，`scoop-install` 更名为 `scoopup`。使用 `0.5.0` 至 `0.6.1` 的用户运行一次 `scoop-install update` 即可迁移。更早版本可重新运行[官网安装脚本](https://scoop-lang.org/docs/install.html)。迁移时会提示新名称，之后请使用 `scoopup update`。旧安装保留 `bin/scoop-install` 供已有脚本使用。全新安装只提供 `scoopup`。安装扩展命令仍用 `scoop install`。

## 下载安装器

安装器 `0.8.0` 的 Linux x86_64 和 ARM64 版本在 Ubuntu 22.04（glibc 2.35）上构建和测试。安装的工具链与应用依赖各自的目标环境。下载地址如下。

- [Apple Silicon macOS](https://release.scoop-lang.org/installers/0.8.0/scoopup-aarch64-apple-darwin)
- [x86-64 GNU/Linux](https://release.scoop-lang.org/installers/0.8.0/scoopup-x86_64-unknown-linux-gnu)
- [ARM64 GNU/Linux](https://release.scoop-lang.org/installers/0.8.0/scoopup-aarch64-unknown-linux-gnu)
- [x64 Windows](https://release.scoop-lang.org/installers/0.8.0/scoopup-x86_64-pc-windows-gnullvm.exe)

[SHA256SUMS](https://release.scoop-lang.org/installers/0.8.0/SHA256SUMS) 提供校验值。将文件命名为 `scoopup`（Windows 为 `scoopup.exe`），macOS／Linux 执行 `chmod +x scoopup`。第一次可用 `./scoopup toolchain install latest` 安装；之后将管理目录的 `bin` 加入 PATH。安装器版本与 Scoop 工具链版本独立管理。

支持 schema 3 的安装器在 macOS 上使用以下命令。

```sh
scoopup toolchain install latest
scoopup toolchain install 0.0.0-dev.20261111 --target x86_64-apple-darwin
scoopup target add aarch64-apple-darwin
scoopup component list
scoopup component add ios
scoopup default 0.0.0-dev.20261111
scoopup run 0.0.0-dev.20261111 scoop --version
scoopup update
scoopup show
```

不指定 target 时只装宿主默认目标；显式 `--target` 列表取代默认列表。schema 3 默认下载一个宿主工具链和所选目标包。每个目标包含配套系统库、runtime、文档、随附 SDK 及可用的 profiling 变体。`component list` 按当前发行清单列出可选组件，允许列表为空。使用 `component add <name>` 或安装时传入 `--component <name>` 选择所需组件。Windows 的三个 x64 ABI 共用一个宿主工具链。Windows 主驱动代理名为 `sco.exe`。将 `~/.scoop/bin`（Windows 的 `%USERPROFILE%\.scoop\bin`）加入 PATH 后，通过代理运行实际工具链。

新发行可以跨宿主共享全部目标包，旧发行以各版本的清单为准。`target list` 列出当前版本可安装的目标，`target list --installed` 只列已安装项。首次安装仍只取一个默认目标。安装其他目标无需探测外部 SDK，编译、链接和运行的要求因目标而异。升级保留所选目标和新版仍提供的附加组件。已取消的组件留在旧版本中，新组件按需添加。若新版缺少已选目标，安装器在下载工具链组件前列出缺项，并保留旧版和原选择。

版本选择优先级为命令行 `+<version>`、`SCOOP_TOOLCHAIN`、最近的 `scoop-toolchain.toml`、全局 default。缺少版本或项目要求的 target 时显示安装命令，不隐式下载。项目配置示例：

```toml
[toolchain]
version = "0.0.0-dev.20261111"
targets = ["aarch64-apple-darwin"]
```

Apple Silicon 宿主可用 `component add ios` 一起安装设备与模拟器两个目标。也可用 `target add` 单独选择。旧版 schema 1／2 发行继续按其清单安装和更新。

`target list --installed`、`component list --installed` 查询所选版本；`--toolchain <version>` 显式选择。`target remove <target>` 删除目标的系统库、runtime、SDK 和文档。`component remove <name>` 移除所选组件。删除当前默认 toolchain 前先选择另一版本。

每个目标包自带离线 API 文档。首次安装可用 `--skip-docs` 跳过顶层索引生成，后续用 `scoopup docs --toolchain <version>` 重试。文档失败保留已装工具链并显示重试命令；下载、摘要检查或解包失败不会激活不完整工具链。更新成功后切换 default，保留旧版本供显式删除。

`scoopup update` 首先检查 `<dist-server>/installers/latest.toml`，发现更高的安装器版本时，下载当前机器对应的二进制，校验大小、SHA-256 和程序报告的版本，再替换当前运行的安装器。新版安装器使用原来的参数、工作目录和环境继续升级工具链，并同步管理目录中的安装器、代理和依赖通知。即使工具链随后升级失败，已经完成的安装器升级也会保留。`--host` 只选择工具链宿主，不改变自身升级所下载的平台。

镜像缺少安装器索引、索引检查失败或没有发布当前机器的安装器时，显示提示并继续升级工具链；已经发现新版后，安装器下载、校验或替换失败会停止本次升级。离线验收或只升级工具链时，可使用 `scoopup update --no-self-update`；`--manifest` 仍只指定工具链索引。

HTTP(S) 索引、安装器二进制和组件归档下载遇到网络错误、超时、HTTP 408／429／5xx 或文件不完整时，最多尝试 4 次，重试前依次等待 1、2、4 秒。每次重试从头下载，失败的临时文件会清理；404 等永久错误、本地文件错误及 SHA-256 校验失败不重试。连接和单次网络读取的超时为 30 秒。

组件下载在交互终端的标准错误输出显示进度条、已下载／总大小和平均速度，重试时重置进度。输出重定向或 `TERM=dumb` 时使用普通文本日志。

`--home`／`SCOOP_HOME` 选择管理目录；`--dist-server`／`SCOOP_DIST_SERVER` 选择镜像（默认 `https://release.scoop-lang.org`）。`toolchain install <version> --manifest <path-or-url>` 消费本地或 HTTP(S) 索引，便于发行验收。独立安装的版本存放在 `toolchains/<version>-<host>`；已有的 `packages/`、`commands/` 和其他用户文件保留。

## Shell 补全

从 `0.8.0` 起，`scoopup toolchain install` 和 `scoopup update` 成功后会配置补全。将管理目录的 `bin` 加入 PATH 后，打开一个新终端，输入 `scoopup toolchain ins` 并按 Tab 即可试用。补全会读取本机已安装的版本、目标平台和组件，无需联网。

在 macOS 和 Linux 上，安装器根据 `$SHELL` 选择启动文件。Windows 默认配置 PowerShell。也可以用 `scoopup toolchain install latest --shell zsh` 指定 Shell。未识别的 Shell 会跳过自动配置。

| Shell | 自动配置的启动文件 | 仅在当前会话加载管理器补全 |
| --- | --- | --- |
| Bash | `~/.bashrc` 和登录配置（优先使用已有的 `~/.bash_profile` 或 `~/.bash_login`，否则使用 `~/.profile`） | `source <(scoopup completion bash)` |
| Zsh | `${ZDOTDIR:-$HOME}/.zshrc` | 先运行 `autoload -Uz compinit && compinit`，再运行 `source <(scoopup completion zsh)` |
| Fish | `${XDG_CONFIG_HOME:-$HOME/.config}/fish/config.fish` | `scoopup completion fish \| source` |
| PowerShell | Unix 使用 `${XDG_CONFIG_HOME:-$HOME/.config}/powershell/profile.ps1`。Windows 使用用户目录下的 `Documents/PowerShell/profile.ps1` 和 `Documents/WindowsPowerShell/profile.ps1` | `scoopup completion powershell \| Out-String \| Invoke-Expression` |

每个启动文件只追加一行，加载管理目录下 `share/scoopup/completions/` 中的对应脚本。重新安装或升级时会刷新脚本。若工具链支持 `scoop completion`（Windows 为 `sco completion`），脚本会一并启用 Scoop 系列命令的补全。旧版工具链如 0.1.8 仍可使用 `scoopup` 自身的补全。配置失败会显示手动加载提示，已安装的工具链仍然可用。

如需保留原有配置，在安装或升级命令后加 `--no-modify-shell`，或提前设置 `SCOOP_NO_MODIFY_PATH=1`。若要停用已配置的补全，从上表对应文件中删除加载 `share/scoopup/completions/` 的行，并在后续安装或升级时跳过配置。

## 本地构建与测试

构建需要 Rust 1.89+ 和 C 编译器，XZ 静态链接。CLI 测试需要 Python 3.11+；测试使用本地 HTTP 服务与真实子进程，不请求线上发行。

```sh
mkdir -p tmp
export TMPDIR="$PWD/tmp" TMP="$PWD/tmp" TEMP="$PWD/tmp"
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo build
python3 -m unittest discover -s tests
cargo build --release
```

CI 还会编译 `scoop-install` 0.6.1，验证旧版自动更新到 `scoopup`，再由 `scoopup` 自行更新。若要在本机运行这项测试，将 `LEGACY_INSTALLER_BINARY` 设为旧版可执行文件的绝对路径。

依赖通知嵌入程序并随安装写入 `share/licenses/scoopup/`；更新 Cargo.lock 后执行 `python3 tools/update_notices.py`。自身二进制发行使用本仓库的 workflow；Scoop 仓库负责工具链组件和 manifest，官网负责 bootstrap。

## 安装器发布

推送 `v*` tag 触发 `.github/workflows/release.yml`；tag 必须与 `Cargo.toml` 的安装器版本一致，例如 `version = "0.8.0"` 对应 `v0.8.0`。发布复用四平台 CI，完成格式检查、lint、CLI 测试和对应 Rust target 的 release 构建；Windows 使用固定版本、校验 SHA-256 的 LLVM-MinGW 构建 `x86_64-pc-windows-gnullvm`。

在仓库的 **Settings → Secrets and variables → Actions** 配置以下值。

| 类型 | 名称 | 内容 |
| --- | --- | --- |
| Variable | `R2_ACCOUNT_ID` | Cloudflare Account ID |
| Variable | `R2_BUCKET_NAME` | `scoop-releases` |
| Secret | `R2_ACCESS_KEY_ID` | R2 S3 API Access Key ID |
| Secret | `R2_SECRET_ACCESS_KEY` | R2 S3 API Secret Access Key |

R2 凭据需要对 `scoop-releases` bucket 的对象读写权限。配置为空或仍以 `PLACEHOLDER` 开头时，上传步骤会明确报错。发布通过 R2 的 S3 API 上传到 `s3://scoop-releases/installers/<去掉 v 的版本>/`，保持上述四个二进制文件名，全部上传成功后再上传 `SHA256SUMS`；相同文件也上传到 GitHub Releases。重新运行失败的发布可重试上传。

发布流程用 `tools/installer_manifest.py` 从四个平台的真实产物生成 `latest.toml`，其中 `scoopup_path` 指向新文件名，`path` 保留旧版要求的 `scoop-install-<host>` 下载地址。两个文件内容相同，共用大小和 SHA-256。稳定版本在全部二进制和 `SHA256SUMS` 上传成功后，最后将该索引发布到 `s3://scoop-releases/installers/latest.toml`，使用 `Cache-Control: no-cache`。预发布版本不会覆盖这个最新稳定版本入口。GitHub Releases 也附带本次生成的索引。安装器索引与根目录用于工具链的 `latest.toml` 独立。

[完整设计](docs/DESIGN.md) · [Scoop 打包设计](https://github.com/scoop-lang/scoop/blob/main/docs/distribution/PACKAGING-DESIGN.md) · [发行索引](https://github.com/scoop-lang/scoop/blob/main/docs/distribution/MANIFEST.md)
