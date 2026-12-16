# 工作台 macOS 原生版发版

> 默认走云端构建：按 `github-build-install` 流程用 GitHub Actions（`.github/workflows/macos-native.yml`）编译、校验并安装。`scripts/release-macos.sh` 会做完整的本地 release 编译，为防误触，不带 `--allow-local-build` 时直接拒绝运行（退出码 3）。

在目标架构的 Mac 上，从合入本次功能的干净提交运行。需要 Node.js 22+、稳定版 Rust、Xcode 的 macOS 开发工具。首次编译需要下载 Cargo 依赖。上传还需要已登录、有仓库写权限的 GitHub CLI，且 `origin` 指向 `DarkHorse2007111/workbench`。

## 构建与检查

```sh
./scripts/release-macos.sh --allow-local-build
```

脚本复用原生 release 构建，核对可执行文件与 Info.plist 的版本，验证签名，再创建并校验 DMG。默认的应用在 `crates/monocode-gpui/target/release/Monocode Native.app`。Apple Silicon 的 1.0.0 安装镜像是 `dist/Workbench-1.0.0-arm64.dmg`，Intel 对应 `x86_64`。打开镜像后将应用拖到 Applications。

默认使用 ad-hoc 签名。Gatekeeper 可能拦截通过网络下载的未公证应用。正式签名时，可在构建前设置 `MONOCODE_NATIVE_SIGNING_IDENTITY` 为钥匙串中的 Developer ID Application 身份。Apple 公证需另行办理。

## 打 tag 并上传

```sh
./scripts/release-macos.sh --allow-local-build --publish
```

这条命令完成构建与校验后，将当前提交推为 `workbench-v1.0.0`，再把 DMG 上传到同名 GitHub Release。版本从项目读取。工作台使用独立的 `workbench-v*` 标签；仓库原有的 `v*` 和 `native-v*` 会分别触发 Tauri 正式版和原生预览版流程。

若网络中断，先用 `gh release view workbench-v1.0.0 --repo DarkHorse2007111/workbench` 核对发布状态。仅 tag 已推送时可从同一提交重跑；若 Release 已存在且缺附件，可单独补传。

```sh
gh release upload workbench-v1.0.0 dist/Workbench-1.0.0-arm64.dmg --repo DarkHorse2007111/workbench
```
