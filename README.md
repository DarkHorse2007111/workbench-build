# 工作台 Workbench

<p align="center">
  <strong>给编码 Agent 用的图形工作台 · 简体中文发行版</strong><br>
  <sub>基于 <a href="https://github.com/hardbeat920/monocode">Monocode Native</a>（Rust + GPUI）</sub>
</p>

工作台是 [Monocode](https://github.com/hardbeat920/monocode) 原版应用的**简体中文发行版**，在保留全部原生能力的前提下，做了三件事：

1. **全量简体中文界面**——菜单、会话列表、输入框、设置、文档、笔记、定时任务、错误提示，主流程无残留英文；
2. **修复「消息卡住不出消息」**——发送后消息卡片停在等待状态、正文永不渲染的问题；
3. **长期可维护**——独立的 i18n 词条层（缺词自动回退英文）+ 与上游的定期同步流程。

当前版本：**1.0.0**（第一个长期维护版本）。

---

## 它是什么

Monocode 是一个把各类编码 Agent 装进同一个窗口的桌面应用。你的 Claude Code、Codex、Cursor、Grok Build、OpenCode、Antigravity、Pi、omp、fx、Hermes Agent、Devin 订阅照用，不用另外买 token。

- 每个标签页 = 一个会话，支持并排分屏
- 按项目管理对话，可以用独立 Git worktree 并行干活
- 应用内直接改文件、看 diff、审阅变更
- `/operator` 让 Agent 反过来帮你开会话、管 worktree 和笔记
- Mono 是可跨项目的常驻 Agent，有记忆、能跑定时任务

## 安装

推荐用原生版（Rust + GPUI）。先装好并登录至少一个受支持的 Agent，参考 [provider setup](docs/providers.md)。

### 从源码构建（macOS）

需要 Node.js 20+、稳定版 Rust 工具链，macOS 还需要 Xcode。平台依赖见 [build setup](docs/building.md)。

```bash
npm install
npm run native:dev     # 开发模式，使用独立的开发数据库
npm run native:build   # 构建优化版，使用已安装的数据
```

开发终端里输入 `r` 回车可重新构建并重启（没有热重载）。

移动端是独立的 Expo 工程，在 [`mobile/`](mobile/README.md)：`cd mobile && npm install && npm start`。

## 汉化

界面文案集中在 i18n 词条层，结构为「key → 词条」，中英两套文件 key 严格对齐：

- 词条：`crates/monocode-gpui/assets/i18n/zh-CN.toml`、`en.toml`
- 入口：`crates/monocode-gpui/src/i18n.rs`（`t("key")`）
- 语言默认跟随系统，可在 **设置 → 通用 → 语言** 切换「跟随系统 / 中文 / English」
- 缺词回退英文并打 warning 日志，不会崩

新增或修改词条的流程见 [docs/i18n.md](docs/i18n.md)。欢迎只提文案的 PR。

## 与上游的关系

| 远程 | 用途 |
| --- | --- |
| `upstream` | 原版 Monocode，`git fetch upstream && git merge upstream/main` 拉取上游更新 |
| `origin` | 本仓库（工作台发行版） |

同步策略：上游功能不主动魔改，汉化与修复尽量做成独立提交，方便 rebase/merge；每次合并上游后跑一次 i18n key 对齐测试，补上新出现的英文词条。

## 文档

- [使用指南](docs/usage.md)：安装、首次启动、多标签/分屏、worktree、笔记与定时任务、`/operator`、语言切换、数据目录
- [常见问题](docs/troubleshooting.md)：消息卡住、Agent 未登录、图标异常、构建失败
- [汉化维护](docs/i18n.md)：词条结构、新增文案流程、合并上游后补词
- [发版流程](docs/release.md)：本地构建 DMG、签名、打 tag 与上传
- [剩余英文清单](docs/audit-english-leftovers.md)：P0/P1 待汉化台账

## 反馈

- Bug / 建议：开 issue，附上版本号、系统和复现步骤
- 提交代码前读 [CONTRIBUTING.md](CONTRIBUTING.md)

## English summary

**Workbench** is a Simplified-Chinese distribution of [Monocode](https://github.com/hardbeat920/monocode) — a GUI for your coding agents (Claude Code, Codex, Cursor, Grok, OpenCode, Antigravity, Pi and more). It adds a maintainable i18n layer (zh-CN / en, key-aligned, English fallback), Chinese UI across the main flows, and a fix for the stuck-message bug where replies never rendered. Version 1.0.0. Build with `npm install && npm run native:build` on macOS. Upstream sync via the `upstream` remote.

## 许可

[MIT](LICENSE)。各 Agent 与厂商名称、Logo 归其所有者所有，详见 [NOTICE](NOTICE)。上游版权归 Monocode 作者所有。
