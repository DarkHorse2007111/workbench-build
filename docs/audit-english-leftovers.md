# 剩余英文清单（工作台 1.0 子任务 F）

> 生成日期：2026-11-26 ｜ 基线：`main`（`8d9112e8`）｜ 分支：`audit/english-leftovers` ｜ 只审计，未改任何代码

## 0. 重要前提

- **main 上还没有 i18n 基础设施**：`crates/monocode-gpui/src/i18n.rs`、`assets/i18n/*.json` 都不存在（`grep -rln i18n crates --include=*.rs` 在 main 上无结果），`docs/i18n.md` 描述的是目标状态。
- i18n 接入实际在 `feature/i18n` 分支（领先 main 6 个提交，改动 25 个源文件，词条 403 条）。本清单**以 main 为准**逐条扫描，再与 `feature/i18n` 的源码对照：该分支里字面量已消失且词条已入 `en.json` 的，归入「已在 feature/i18n 接入」，不计入剩余。
- main 上硬编码中文：`grep -rnP "[\x{4e00}-\x{9fff}]"` 共 35 行，**全是测试夹具/日文样例文本，没有任何中文 UI 文案**（`wip/hardcoded-zh` 分支的批量替换快照未合入 main）。

## 1. 方法与可复现命令

```bash
cd /path/to/workbench-audit   # worktree, 分支 audit/english-leftovers
grep -rn '\.child("' crates/monocode-gpui/src crates/monocode-core/src --include='*.rs' | wc -l   # 310  直接渲染的字面量
grep -rn 'MenuItem::' crates/monocode-gpui/src --include='*.rs' | wc -l                                # 175  菜单项
grep -rn 'placeholder' crates/monocode-gpui/src --include='*.rs' | wc -l                              # 101  输入框占位符相关行
git diff --stat main..feature/i18n -- crates/monocode-gpui/src   # 对照已接入范围
```
另用脚本逐行扫描两个 crate 的所有 `.rs`（脚本在 /tmp，未入库）：
- 取同一行上同时命中「UI 上下文」的字符串字面量：`.child("..")`、`MenuItem::*("..")`、`placeholder`、`label`、`tool_pill(`、`.title(`、`tooltip`、`status`、`Err("..".into())`、`error = Some("..")` 等；
- 排除：注释、`log/tracing/println/assert/panic/expect`、`#[cfg(test)]` 之后的内容、`tests.rs`/`*_tests.rs`、路径/`::`/URL/全小写单词（命令名、provider id、快捷键名）、纯 `{}` 占位；
- 含 `format!`/`{}` 的模板保留整串，占位符不翻译。
- **局限**：按“同一行”匹配，跨行拼接的字面量、`const` 表里的文案、通过变量传入再渲染的文案可能漏检；`Err(..)` 里的字符串有一部分只进日志不展示给用户，P1 里的核心错误需逐条确认。所以这是**下限**，不是精确全集。
- 建议中文由模型批量初译，术语沿用：会话/项目/笔记/定时任务/审查/工作树，**落地前需人工过一遍**。

## 2. 总览

| 模块 | 剩余 P0 | 剩余 P1 | 剩余合计 | 已在 feature/i18n 接入 |
|---|---:|---:|---:|---:|
| 菜单 | 0 | 0 | 0 | 67 |
| 侧边栏 | 38 | 18 | 56 | 26 |
| 输入框 | 24 | 2 | 26 | 26 |
| 设置 | 130 | 84 | 214 | 0 |
| 文档 | 71 | 1 | 72 | 0 |
| 笔记 | 13 | 0 | 13 | 0 |
| 定时任务 | 26 | 0 | 26 | 0 |
| 对话 | 91 | 26 | 117 | 0 |
| 错误提示 | 76 | 445 | 521 | 2 |
| 通知 | 0 | 115 | 115 | 0 |
| 其他 | 0 | 174 | 174 | 0 |
| **合计** | **469** | **865** | **1334** | **121** |

去重后唯一字符串 1109 条（同一文案多处出现会分别列出位置）。

**优先级定义**：P0 = 主流程每天会看到（菜单、侧边栏、输入框、设置常用页、文档/变更、笔记、定时任务、对话运行状态，以及这些路径上的错误提示）；P1 = 边缘（Mono、移动端/远程、连接/Provider 配置、MCP、GitHub/Azure 收件箱、核心 crate 内部校验错误、通知细项）。

## 3. 菜单（剩余 0｜应用菜单栏、右键菜单）

无剩余。菜单已全部在 `feature/i18n` 接入（67 处），需先合并该分支。

## 4. 侧边栏（剩余 56｜侧边栏、项目栏、会话列表/分组、worktree 切换）

另有 26 处已在 `feature/i18n` 接入，不在此表。

| 优先级 | 位置（文件:行） | 原字符串 | 建议中文 |
|---|---|---|---|
| P0 | `monocode-core/src/scm/shell.rs:176` | C:\Program Files\Git\cmd | C:\Program Files\Git\cmd |
| P0 | `monocode-core/src/scm/shell.rs:177` | C:\Program Files⏎odejs | C:\Program Files⏎odejs |
| P0 | `monocode-core/src/session_groups.rs:279` | This evening (18:00) | 今晚（18:00） |
| P0 | `monocode-core/src/session_groups.rs:282` | Tomorrow (9:00) | 明天（9:00） |
| P0 | `monocode-core/src/session_groups.rs:283` | Next week (Mon 9:00) | 下周（周一 9:00） |
| P0 | `monocode-core/src/session_title.rs:20` | New {} session | 新建 {} 会话 |
| P0 | `monocode-gpui/src/shell/actions.rs:138` | Add action | 添加操作 |
| P0 | `monocode-gpui/src/shell/actions.rs:185` | Run {} | 运行 {} |
| P0 | `monocode-gpui/src/shell/actions.rs:202` | Actions | 操作 |
| P0 | `monocode-gpui/src/shell/actions.rs:469` | Save a project command to run with one click. | 保存项目命令，以便一键运行。 |
| P0 | `monocode-gpui/src/shell/actions.rs:478` | Icon | 图标 |
| P0 | `monocode-gpui/src/shell/actions.rs:486` | Name | 名称 |
| P0 | `monocode-gpui/src/shell/actions.rs:494` | Command | 命令 |
| P0 | `monocode-gpui/src/shell/actions.rs:507` | Runs in a terminal at the project root. | 在项目根目录的终端中运行。 |
| P0 | `monocode-gpui/src/shell/app_views.rs:81` | Close {} | 关闭 {} |
| P0 | `monocode-gpui/src/shell/automation_runs.rs:386` | HEAD | HEAD |
| P0 | `monocode-gpui/src/shell/automation_runs.rs:552` | The selected agent session could not start this run. | 所选代理会话无法启动此次运行。 |
| P0 | `monocode-gpui/src/shell/classic_surfaces.rs:112` | Overview | 概览 |
| P0 | `monocode-gpui/src/shell/live_agents.rs:74` | Need approval | 需要批准 |
| P0 | `monocode-gpui/src/shell/live_agents.rs:76` | Done | 完成 |
| P0 | `monocode-gpui/src/shell/live_agents.rs:187` | Working | 工作中 |
| P0 | `monocode-gpui/src/shell/pinned_tabs.rs:152` | Mono | Mono |
| P0 | `monocode-gpui/src/shell/pinned_tabs.rs:155` | Search | 搜索 |
| P0 | `monocode-gpui/src/shell/project_removal.rs:94` | Its 1 saved conversation will be deleted.  | 其 1 条已保存的会话将被删除。 |
| P0 | `monocode-gpui/src/shell/search.rs:105` | Search | 搜索 |
| P0 | `monocode-gpui/src/shell/session_groups.rs:941` | rename the session | 重命名会话 |
| P0 | `monocode-gpui/src/shell/terminal_dock.rs:334` | Close | 关闭 |
| P0 | `monocode-gpui/src/shell/terminal_dock.rs:979` | Terminal | 终端 |
| P0 | `monocode-gpui/src/shell/terminal_dock.rs:1019` | Terminal | 终端 |
| P0 | `monocode-gpui/src/shell/terminal_dock.rs:1035` | Hide running terminals | 隐藏正在运行的终端 |
| P0 | `monocode-gpui/src/shell/terminal_dock.rs:1112` | File tab actions | 文件标签页操作 |
| P0 | `monocode-gpui/src/shell/terminal_dock.rs:1118` | Running terminals | 正在运行的终端 |
| P0 | `monocode-gpui/src/worktree_switcher.rs:55` | All checkouts | 所有检出 |
| P0 | `monocode-gpui/src/worktree_switcher.rs:56` | Every checkout · all sessions | 所有检出 · 所有会话 |
| P0 | `monocode-gpui/src/worktree_switcher.rs:65` | Project folder | 项目文件夹 |
| P0 | `monocode-gpui/src/worktree_switcher.rs:376` | Loading working copies… | 正在加载工作副本… |
| P0 | `monocode-gpui/src/worktree_switcher.rs:505` | No matching working copies | 没有匹配的工作副本 |
| P0 | `monocode-gpui/src/worktree_switcher.rs:552` | Create worktree {} | 创建工作树 {} |
| P1 | `monocode-gpui/src/shell/mobile_host.rs:382` | Project is no longer available | 项目已不可用 |
| P1 | `monocode-gpui/src/shell/mobile_host.rs:637` | Mono is no longer available | Mono 已不可用 |
| P1 | `monocode-gpui/src/shell/mobile_host.rs:787` | Command ID was already used with different input | 命令 ID 已用于不同的输入 |
| P1 | `monocode-gpui/src/shell/mobile_host.rs:1272` | Command ID was already used with different input | 命令 ID 已用于不同的输入 |
| P1 | `monocode-gpui/src/shell/mobile_host.rs:1413` | rename the session | 重命名会话 |
| P1 | `monocode-gpui/src/shell/mobile_host.rs:1649` | Sent you a message | 已向你发送消息 |
| P1 | `monocode-gpui/src/shell/mobile_host.rs:1674` | Finished | 已完成 |
| P1 | `monocode-gpui/src/shell/mobile_host.rs:2059` | This document is no longer available | 该文档已不可用 |
| P1 | `monocode-gpui/src/shell/mobile_host.rs:2146` | Usage is only available for Claude Code and Codex accounts | 用量仅适用于 Claude Code 和 Codex 账户 |
| P1 | `monocode-gpui/src/shell/remote_projects.rs:275` | Open folder on a machine | 在设备上打开文件夹 |
| P1 | `monocode-gpui/src/shell/remote_projects.rs:281` | Open folder on a machine | 在设备上打开文件夹 |
| P1 | `monocode-gpui/src/shell/remote_projects.rs:283` | Sessions in this project run on that machine, using its checkout and its Codex or Claude Code sign-in. They keep running when you close MonoCode here. | 此项目中的会话将在该设备上运行，使用其检出副本及其 Codex 或 Claude Code 登录。即使你在此关闭 MonoCode，它们也会继续运行。 |
| P1 | `monocode-gpui/src/shell/remote_projects.rs:289` | Loading machines… | 正在加载设备… |
| P1 | `monocode-gpui/src/shell/remote_projects.rs:302` | Machine | 设备 |
| P1 | `monocode-gpui/src/shell/remote_projects.rs:362` | Browse | 浏览 |
| P1 | `monocode-gpui/src/shell/remote_projects.rs:399` | No subfolders | 没有子文件夹 |
| P1 | `monocode-gpui/src/shell/remote_projects.rs:409` | Loading folders… | 正在加载文件夹… |
| P1 | `monocode-gpui/src/shell/remote_projects.rs:415` | No machines are connected yet. Add one in Settings, then open a folder on it here. | 尚未连接任何设备。请先在设置中添加设备，然后在此打开其上的文件夹。 |

## 5. 输入框（剩余 26｜聊天输入框、快速输入、选择器、提问卡片）

另有 26 处已在 `feature/i18n` 接入，不在此表。

| 优先级 | 位置（文件:行） | 原字符串 | 建议中文 |
|---|---|---|---|
| P0 | `monocode-gpui/src/composer_completion.rs:1137` | ↑ ↓ navigate    ↵ / Tab select    Esc dismiss | ↑ ↓ 导航    ↵ / Tab 选择    Esc 关闭 |
| P0 | `monocode-gpui/src/conversation/composer_features.rs:70` | This mode is not available on remote projects. | 远程项目不支持此模式。 |
| P0 | `monocode-gpui/src/conversation/composer_features.rs:153` | Explain what you can do in MonoCode with the app CLI. | 使用应用 CLI 说明你可以在 MonoCode 中做什么。 |
| P0 | `monocode-gpui/src/conversation/composer_features.rs:167` | Attach files | 添加附件 |
| P0 | `monocode-gpui/src/conversation/composer_features.rs:409` | Attaching… | 正在添加附件… |
| P0 | `monocode-gpui/src/conversation/composer_features.rs:456` | Ready | 就绪 |
| P0 | `monocode-gpui/src/conversation/composer_features.rs:576` | Start agents | 启动代理 |
| P0 | `monocode-gpui/src/conversation/composer_features.rs:578` | Start agents | 启动代理 |
| P0 | `monocode-gpui/src/conversation/composer_features.rs:586` | Dismiss plan | 关闭计划 |
| P0 | `monocode-gpui/src/conversation/composer_features.rs:587` | Dismiss | 关闭 |
| P0 | `monocode-gpui/src/conversation/composer_features.rs:600` | Dismiss | 关闭 |
| P0 | `monocode-gpui/src/conversation/composer_features.rs:601` | Dismiss | 关闭 |
| P0 | `monocode-gpui/src/conversation/composer_features.rs:612` | Stop agents | 停止代理 |
| P0 | `monocode-gpui/src/conversation/composer_features.rs:613` | Stop agents | 停止代理 |
| P0 | `monocode-gpui/src/input/code.rs:165` | File editor | 文件编辑器 |
| P0 | `monocode-gpui/src/input/command.rs:110` | By-the-way question | 顺带问题 |
| P0 | `monocode-gpui/src/input/command.rs:111` | Ask a side question… | 提一个旁支问题… |
| P0 | `monocode-gpui/src/pickers.rs:31` | Sonnet | Sonnet |
| P0 | `monocode-gpui/src/pickers.rs:32` | Opus | Opus |
| P0 | `monocode-gpui/src/pickers.rs:33` | Haiku | Haiku |
| P0 | `monocode-gpui/src/pickers.rs:52` | GPT-{parts} | GPT-{parts} |
| P0 | `monocode-gpui/src/questions.rs:389` | Select all that apply | 选择所有适用项 |
| P0 | `monocode-gpui/src/questions.rs:512` | Skip | 跳过 |
| P0 | `monocode-gpui/src/quick_composer.rs:768` | Attach | 附加 |
| P1 | `monocode-core/src/provider/questions.rs:233` | Codex sent an unsupported async user-input request. | Codex 发送了不支持的异步用户输入请求。 |
| P1 | `monocode-core/src/provider/questions.rs:252` | Codex sent an unsupported async user-input question. | Codex 发送了不支持的异步用户输入问题。 |

## 6. 设置（剩余 214｜设置页、账号、项目设置）

| 优先级 | 位置（文件:行） | 原字符串 | 建议中文 |
|---|---|---|---|
| P0 | `monocode-gpui/src/accounts/signin.rs:40` | Waiting for browser… | 等待浏览器… |
| P0 | `monocode-gpui/src/accounts/signin.rs:42` | Signed in | 已登录 |
| P0 | `monocode-gpui/src/accounts/signin.rs:44` | Sign in to {} | 登录 {} |
| P0 | `monocode-gpui/src/accounts/signin.rs:87` | Signed in to {} | 已登录 {} |
| P0 | `monocode-gpui/src/accounts/signin.rs:89` | Authentication required | 需要身份验证 |
| P0 | `monocode-gpui/src/accounts/signin.rs:101` | You can retry your last message now. | 你现在可以重试上一条消息。 |
| P0 | `monocode-gpui/src/accounts/signin.rs:103` | Sign in to continue using {}. | 登录后即可继续使用 {}。 |
| P0 | `monocode-gpui/src/accounts/signin.rs:179` | Cancel | 取消 |
| P0 | `monocode-gpui/src/accounts/ui.rs:47` | Add {} account | 添加 {} 账户 |
| P0 | `monocode-gpui/src/accounts/ui.rs:67` | Account name | 账户名称 |
| P0 | `monocode-gpui/src/accounts/ui.rs:166` | Cancel | 取消 |
| P0 | `monocode-gpui/src/accounts/ui.rs:286` | Add account | 添加账户 |
| P0 | `monocode-gpui/src/accounts/ui.rs:317` | Provider CLI profile | 提供方 CLI 配置 |
| P0 | `monocode-gpui/src/accounts/ui.rs:319` | Isolated profile | 隔离配置 |
| P0 | `monocode-gpui/src/accounts/ui.rs:341` | DEFAULT | 默认 |
| P0 | `monocode-gpui/src/accounts/ui.rs:347` | Rename {} | 重命名 {} |
| P0 | `monocode-gpui/src/accounts/ui.rs:366` | Remove {} | 移除 {} |
| P0 | `monocode-gpui/src/accounts/ui.rs:742` | Choosing an account moves the current conversation to it. | 选择账户后，当前会话将切换到该账户。 |
| P0 | `monocode-gpui/src/accounts/ui.rs:751` | Add account | 添加账户 |
| P0 | `monocode-gpui/src/accounts/ui.rs:762` | Manage accounts… | 管理账户… |
| P0 | `monocode-gpui/src/accounts/ui.rs:810` | Personal | 个人 |
| P0 | `monocode-gpui/src/accounts/ui.rs:916` | Full | 完整 |
| P0 | `monocode-gpui/src/accounts/ui.rs:962` | Authentication required | 需要身份验证 |
| P0 | `monocode-gpui/src/accounts/ui.rs:964` | Waiting for browser… | 等待浏览器… |
| P0 | `monocode-gpui/src/project_settings.rs:258` | Choose project logo | 选择项目标志 |
| P0 | `monocode-gpui/src/project_settings.rs:356` | Project logo | 项目标志 |
| P0 | `monocode-gpui/src/project_settings.rs:455` | Mascot | 吉祥物 |
| P0 | `monocode-gpui/src/project_settings.rs:570` | Choose background image | 选择背景图片 |
| P0 | `monocode-gpui/src/project_settings.rs:905` | Background effect | 背景效果 |
| P0 | `monocode-gpui/src/project_settings.rs:977` | Show on | 显示于 |
| P0 | `monocode-gpui/src/project_settings.rs:1059` | Background Image | 背景图片 |
| P0 | `monocode-gpui/src/project_settings.rs:1060` | Choose a background image for {} | 为 {} 选择背景图片 |
| P0 | `monocode-gpui/src/project_settings.rs:1067` | No background selected | 未选择背景 |
| P0 | `monocode-gpui/src/settings/data.rs:80` | Configured | 已配置 |
| P0 | `monocode-gpui/src/settings/data.rs:80` | Disabled | 已禁用 |
| P0 | `monocode-gpui/src/settings/management.rs:113` | HEAD | HEAD |
| P0 | `monocode-gpui/src/settings/management.rs:306` | Its conversation, projects, memory and habits will be kept. | 其会话、项目、记忆和习惯将被保留。 |
| P0 | `monocode-gpui/src/settings/management.rs:362` | Checking the selected CLI… | 正在检查所选 CLI… |
| P0 | `monocode-gpui/src/settings/management.rs:364` | CLI could not be resolved | 无法解析 CLI |
| P0 | `monocode-gpui/src/settings/management.rs:372` | Checking version… | 正在检查版本… |
| P0 | `monocode-gpui/src/settings/management.rs:374` | Retry to check this CLI | 重试检查此 CLI |
| P0 | `monocode-gpui/src/settings/management.rs:491` | Create a new branch | 创建新分支 |
| P0 | `monocode-gpui/src/settings/management.rs:494` | Use an existing local branch | 使用现有本地分支 |
| P0 | `monocode-gpui/src/settings/management.rs:534` | HEAD | HEAD |
| P0 | `monocode-gpui/src/settings/management.rs:534` | Current commit | 当前提交 |
| P0 | `monocode-gpui/src/settings/management.rs:600` | All uncommitted and untracked changes here are discarded. | 此处所有未提交和未跟踪的更改都将被丢弃。 |
| P0 | `monocode-gpui/src/settings/management.rs:626` | Also delete associated sessions | 同时删除关联的会话 |
| P0 | `monocode-gpui/src/settings/management.rs:663` | Retry | 重试 |
| P0 | `monocode-gpui/src/settings/management.rs:677` | Open location | 打开位置 |
| P0 | `monocode-gpui/src/settings/management.rs:686` | Edit path | 编辑路径 |
| P0 | `monocode-gpui/src/settings/management.rs:705` | Use auto-detected path | 使用自动检测的路径 |
| P0 | `monocode-gpui/src/settings/management.rs:785` | Add MCP server | 添加 MCP 服务器 |
| P0 | `monocode-gpui/src/settings/management.rs:786` | Create worktree | 创建工作树 |
| P0 | `monocode-gpui/src/settings/management.rs:787` | Delete worktree? | 删除工作树？ |
| P0 | `monocode-gpui/src/settings/model.rs:237` | notify alert toast permission reminder background | 通知 提醒 弹窗 权限 提示 后台 |
| P0 | `monocode-gpui/src/settings/pages/appearance.rs:101` | System follows the OS appearance. | 跟随系统外观。 |
| P0 | `monocode-gpui/src/settings/pages/appearance.rs:131` | Choose a color preset. | 选择颜色预设。 |
| P0 | `monocode-gpui/src/settings/pages/appearance.rs:148` | Show compositor decorations. Monocode's title bar stays visible. | 显示合成器装饰。MonoCode 的标题栏保持可见。 |
| P0 | `monocode-gpui/src/settings/pages/appearance.rs:164` | Used for the composer send button and your message bubbles. | 用于编辑器发送按钮和消息气泡。 |
| P0 | `monocode-gpui/src/settings/pages/appearance.rs:191` | Base hue for the window and main-pane surfaces. | 窗口和主面板表面的基础色相。 |
| P0 | `monocode-gpui/src/settings/pages/appearance.rs:198` | How strongly the hue tints the interface. Zero keeps it neutral. | 色相对界面的着色强度。设为 0 则保持中性。 |
| P0 | `monocode-gpui/src/settings/pages/appearance.rs:211` | This only affects dark mode. Your dark-mode value is preserved. | 仅影响深色模式。你的深色模式设置会被保留。 |
| P0 | `monocode-gpui/src/settings/pages/appearance.rs:213` | Base brightness of the dark theme. Lower values are darker; zero is true black. | 深色主题的基础亮度。数值越低越暗；0 为纯黑。 |
| P0 | `monocode-gpui/src/settings/pages/appearance.rs:229` | Applies to the project rail and the other glass panes. | 应用于项目栏和其他玻璃面板。 |
| P0 | `monocode-gpui/src/settings/pages/appearance.rs:241` | Extend the translucent treatment to the main pane behind sessions and editors. | 将半透明效果扩展到会话和编辑器后方的主面板。 |
| P0 | `monocode-gpui/src/settings/pages/appearance.rs:257` | Translucency is available in dark mode. | 半透明效果仅在深色模式下可用。 |
| P0 | `monocode-gpui/src/settings/pages/appearance.rs:259` | How much of the desktop shows through MonoCode. | 桌面透过 MonoCode 显示的程度。 |
| P0 | `monocode-gpui/src/settings/pages/appearance.rs:280` | Classic keeps everything in one sidebar. Focused adds a project switcher, workspace tabs and a right panel. | 经典模式将所有内容放在一个侧边栏中。专注模式增加项目切换器、工作区标签页和右侧面板。 |
| P0 | `monocode-gpui/src/settings/pages/appearance.rs:313` | Show files and folders Git excludes, such as build output and dependencies, in the explorer. | 在资源管理器中显示 Git 忽略的文件和文件夹（如构建输出和依赖项）。 |
| P0 | `monocode-gpui/src/settings/pages/appearance.rs:332` | Choose a rounded card or a full-height boxy workspace. ⌘⌥L switches between them. | 选择圆角卡片或全高方形工作区。⌘⌥L 可在两者之间切换。 |
| P0 | `monocode-gpui/src/settings/pages/appearance.rs:334` | Choose a rounded card or a full-height boxy workspace. Ctrl+Alt+L switches between them. | 选择圆角卡片或全高方形工作区。Ctrl+Alt+L 可在两者之间切换。 |
| P0 | `monocode-gpui/src/settings/pages/appearance.rs:543` | Empty chat preview at {empty}% | 空会话预览位于 {empty}% |
| P0 | `monocode-gpui/src/settings/pages/appearance.rs:562` | Choose an image | 选择图片 |
| P0 | `monocode-gpui/src/settings/pages/appearance.rs:579` | Change | 更改 |
| P0 | `monocode-gpui/src/settings/pages/appearance.rs:586` | Remove | 移除 |
| P0 | `monocode-gpui/src/settings/pages/appearance.rs:614` | Empty sessions only, or every conversation. | 仅空会话，或所有会话。 |
| P0 | `monocode-gpui/src/settings/pages/appearance.rs:628` | Background strength before a chat has messages. | 会话尚无消息时的背景强度。 |
| P0 | `monocode-gpui/src/settings/pages/appearance.rs:635` | Background strength once the conversation has messages. | 会话有消息后的背景强度。 |
| P0 | `monocode-gpui/src/settings/pages/appearance.rs:648` | An image behind your chat panes. It stays on this device. | 显示在聊天面板背后的图片，仅保存在此设备上。 |
| P0 | `monocode-gpui/src/settings/pages/archive.rs:15` | Keep archived conversations listed alongside the active ones. | 在活动会话旁边继续列出已归档的会话。 |
| P0 | `monocode-gpui/src/settings/pages/archive.rs:76` | Unarchive | 取消归档 |
| P0 | `monocode-gpui/src/settings/pages/archive.rs:88` | Delete | 删除 |
| P0 | `monocode-gpui/src/settings/pages/archive.rs:97` | Archived conversations | 已归档的会话 |
| P0 | `monocode-gpui/src/settings/pages/archive.rs:137` | Unarchive | 取消归档 |
| P0 | `monocode-gpui/src/settings/pages/archive.rs:149` | Delete | 删除 |
| P0 | `monocode-gpui/src/settings/pages/archive.rs:165` | Archive a project from the rail to keep its chats without listing it in the sidebar. | 从侧栏归档项目，保留其会话，同时不在边栏中显示该项目。 |
| P0 | `monocode-gpui/src/settings/pages/chat.rs:13` | Show prompts at full width or as right-aligned chat bubbles. | 提示词以全宽显示，或以右对齐的聊天气泡显示。 |
| P0 | `monocode-gpui/src/settings/pages/chat.rs:27` | Place new prompts at the top, with replies below. | 新提示词置于顶部，回复显示在下方。 |
| P0 | `monocode-gpui/src/settings/pages/chat.rs:41` | Reveal incoming text gradually. | 逐步显示传入的文本。 |
| P0 | `monocode-gpui/src/settings/pages/chat.rs:55` | Keep tool groups closed, even while they run. Click a group to see its steps. | 即使正在运行，也保持工具组折叠。点击工具组可查看其步骤。 |
| P0 | `monocode-gpui/src/settings/pages/chat.rs:69` | Fold a finished reply's tool calls under "worked for". Turn off to keep text and tool groups inline. | 将已完成回复的工具调用折叠在“工作了”下。关闭后，文本和工具组将保持内联显示。 |
| P0 | `monocode-gpui/src/settings/pages/chat.rs:85` | Queue follow-ups until the active turn finishes, or steer the active turn immediately. | 将后续消息排队，直到当前回合结束；或立即引导当前回合。 |
| P0 | `monocode-gpui/src/settings/pages/chat.rs:99` | Show model options beside the picker instead of inside the model menu. | 在模型选择器旁显示模型选项，而不是放在模型菜单内。 |
| P0 | `monocode-gpui/src/settings/pages/chat.rs:113` | Spell check and autocorrect prompts. | 拼写检查和自动更正提示。 |
| P0 | `monocode-gpui/src/settings/pages/chat.rs:128` | Format supported files with Prettier before saving. | 保存前使用 Prettier 格式化受支持的文件。 |
| P0 | `monocode-gpui/src/settings/pages/chat.rs:142` | Review changes in the editor or in a combined diff. | 在编辑器中或合并差异视图中审查更改。 |
| P0 | `monocode-gpui/src/settings/pages/chat.rs:157` | Show the project mascot while an agent works. | 代理工作时显示项目吉祥物。 |
| P0 | `monocode-gpui/src/settings/pages/chat.rs:171` | Stir dithered ink, play a game, or leave it blank. | 搅动抖动墨水、玩游戏，或留空。 |
| P0 | `monocode-gpui/src/settings/pages/general.rs:18` | Play sounds for activity, completed turns, and updates. | 有活动、回合完成或有更新时播放声音。 |
| P0 | `monocode-gpui/src/settings/pages/general.rs:29` | Alert when reminders are due or agents finish or need input. | 提醒到期、代理完成或需要输入时发出提示。 |
| P0 | `monocode-gpui/src/settings/pages/general.rs:54` | Choose where files open. | 选择文件的打开位置。 |
| P0 | `monocode-gpui/src/settings/pages/general.rs:68` | Wrap long lines to fit the editor. | 自动换行，使长行适应编辑器宽度。 |
| P0 | `monocode-gpui/src/settings/pages/general.rs:82` | Animate tabs as they open and close. | 标签页打开和关闭时显示动画。 |
| P0 | `monocode-gpui/src/settings/pages/general.rs:96` | Show Notes in project navigation. Mention saved notes with @note. | 在项目导航中显示笔记。使用 @note 引用已保存的笔记。 |
| P0 | `monocode-gpui/src/settings/pages/general.rs:144` | Show active chats across projects. Finished chats stay until opened. | 跨项目显示活动中的会话。已完成的会话会保留，直到被打开。 |
| P0 | `monocode-gpui/src/settings/pages/general.rs:159` | Open the terminal when an action runs. Off, actions run in the background. | 操作运行时打开终端。关闭后，操作将在后台运行。 |
| P0 | `monocode-gpui/src/settings/pages/general.rs:174` | Where new terminals open: docked below the chat, as a tab in the right panel (Focused layout), or as their own tabs in the title bar. | 新终端的打开位置：停靠在会话下方、作为右侧面板中的标签页（专注布局），或作为标题栏中的独立标签页。 |
| P0 | `monocode-gpui/src/settings/pages/general.rs:189` | Closing a window hides it to the system tray instead of quitting, so running agents keep going. Reopen from the tray icon, and quit for real from its menu. Turn this off to have close end the window. | 关闭窗口时会将其隐藏到系统托盘而不是退出，因此正在运行的代理会继续工作。可通过托盘图标重新打开，并从其菜单真正退出。关闭此选项后，点击关闭将直接结束窗口。 |
| P0 | `monocode-gpui/src/settings/pages/general.rs:209` | Version | 版本 |
| P0 | `monocode-gpui/src/settings/pages/general.rs:222` | View release notes and check for app and agent updates. | 查看发行说明，并检查应用和代理更新。 |
| P0 | `monocode-gpui/src/settings/pages/general.rs:233` | What's new | 新功能 |
| P0 | `monocode-gpui/src/settings/pages/general.rs:245` | Check harness updates | 检查 Harness 更新 |
| P0 | `monocode-gpui/src/settings/pages/general.rs:292` | Check for updates | 检查更新 |
| P0 | `monocode-gpui/src/settings/pages/keybindings.rs:447` | COMMAND | 命令 |
| P0 | `monocode-gpui/src/settings/pages/keybindings.rs:448` | KEYBINDING | 快捷键 |
| P0 | `monocode-gpui/src/settings/pages/keybindings.rs:449` | WHEN | 触发条件 |
| P0 | `monocode-gpui/src/settings/pages/keybindings.rs:462` | Record… | 录制… |
| P0 | `monocode-gpui/src/settings/pages/keybindings.rs:578` | Shortcuts | 快捷键 |
| P0 | `monocode-gpui/src/settings/pages/keybindings.rs:578` | Click a shortcut to record new keys. Press Delete while recording to disable it. | 点击快捷键以录制新按键。录制时按 Delete 可禁用该快捷键。 |
| P0 | `monocode-gpui/src/settings/pages/skills.rs:33` | Create an editable SKILL.md. | 创建可编辑的 SKILL.md。 |
| P0 | `monocode-gpui/src/settings/pages/skills.rs:101` | Use lowercase letters, numbers, and hyphens. | 使用小写字母、数字和连字符。 |
| P0 | `monocode-gpui/src/settings/pages/skills.rs:333` | Loading skills… | 正在加载技能… |
| P0 | `monocode-gpui/src/settings/pages/skills.rs:527` | Hidden skills stay on disk but leave MonoCode's picker. Provider-managed skills and commands are unchanged. | 隐藏的技能仍保留在磁盘上，但不会出现在 MonoCode 的选择器中。服务商管理的技能和命令不受影响。 |
| P0 | `monocode-gpui/src/settings/pages/worktrees.rs:16` | Create worktree | 创建工作树 |
| P0 | `monocode-gpui/src/settings/pages/worktrees.rs:16` | Create worktree | 创建工作树 |
| P0 | `monocode-gpui/src/settings/pages/worktrees.rs:16` | Sessions can share a worktree. Deleting one keeps its sessions by default and discards uncommitted changes. Its branch and commits are kept. | 多个会话可共享同一工作树。删除工作树时，默认保留其会话，但会丢弃未提交的更改；分支和提交会保留。 |
| P0 | `monocode-gpui/src/settings/pages/worktrees.rs:16` | Refresh | 刷新 |
| P0 | `monocode-gpui/src/settings/pages/worktrees.rs:50` | No additional worktrees | 没有其他工作树 |
| P0 | `monocode-gpui/src/settings/skill_document.rs:127` | Skill metadata | 技能元数据 |
| P0 | `monocode-gpui/src/settings/widgets.rs:794` | No matches | 无匹配项 |
| P1 | `monocode-gpui/src/settings/pages/connections.rs:116` | SSH port must be between 1 and 65535. | SSH 端口必须在 1 到 65535 之间。 |
| P1 | `monocode-gpui/src/settings/pages/connections.rs:370` | Offline · reconnect to check access | 离线 · 重新连接以检查访问权限 |
| P1 | `monocode-gpui/src/settings/pages/connections.rs:494` | Connected | 已连接 |
| P1 | `monocode-gpui/src/settings/pages/connections.rs:692` | Your machines | 你的设备 |
| P1 | `monocode-gpui/src/settings/pages/connections.rs:695` | Add machine | 添加设备 |
| P1 | `monocode-gpui/src/settings/pages/connections.rs:695` | Add machine | 添加设备 |
| P1 | `monocode-gpui/src/settings/pages/connections.rs:737` | Update Host | 更新主机 |
| P1 | `monocode-gpui/src/settings/pages/connections.rs:738` | Update Host | 更新主机 |
| P1 | `monocode-gpui/src/settings/pages/connections.rs:739` | Reconnect | 重新连接 |
| P1 | `monocode-gpui/src/settings/pages/connections.rs:740` | Reconnect | 重新连接 |
| P1 | `monocode-gpui/src/settings/pages/connections.rs:741` | Remove {} | 移除 {} |
| P1 | `monocode-gpui/src/settings/pages/connections.rs:761` | Add your always-on Windows, Mac, or Linux machine to get started. | 添加常开的 Windows、Mac 或 Linux 设备即可开始使用。 |
| P1 | `monocode-gpui/src/settings/pages/connections.rs:771` | Connect through SSH | 通过 SSH 连接 |
| P1 | `monocode-gpui/src/settings/pages/connections.rs:772` | SSH | SSH |
| P1 | `monocode-gpui/src/settings/pages/connections.rs:781` | Cancel | 取消 |
| P1 | `monocode-gpui/src/settings/pages/connections.rs:781` | Cancel | 取消 |
| P1 | `monocode-gpui/src/settings/pages/connections.rs:845` | Reject | 拒绝 |
| P1 | `monocode-gpui/src/settings/pages/connections.rs:862` | Cancel connection | 取消连接 |
| P1 | `monocode-gpui/src/settings/pages/connections.rs:929` | Connect by URL | 通过 URL 连接 |
| P1 | `monocode-gpui/src/settings/pages/connections.rs:946` | Remove {} from this desktop? | 从此桌面移除 {}？ |
| P1 | `monocode-gpui/src/settings/pages/connections.rs:951` | Revoke access and remove | 撤销访问权限并移除 |
| P1 | `monocode-gpui/src/settings/pages/connections.rs:951` | Revoke access and remove | 撤销访问权限并移除 |
| P1 | `monocode-gpui/src/settings/pages/connections.rs:953` | Remove from this desktop only | 仅从此桌面移除 |
| P1 | `monocode-gpui/src/settings/pages/connections.rs:953` | Remove from this desktop only | 仅从此桌面移除 |
| P1 | `monocode-gpui/src/settings/pages/connections.rs:955` | Cancel | 取消 |
| P1 | `monocode-gpui/src/settings/pages/connections.rs:955` | Cancel | 取消 |
| P1 | `monocode-gpui/src/settings/pages/mcp.rs:35` | MCP connections | MCP 连接 |
| P1 | `monocode-gpui/src/settings/pages/mcp.rs:44` | Servers for this project and your accounts. | 此项目及你的账户所使用的服务器。 |
| P1 | `monocode-gpui/src/settings/pages/mcp.rs:231` | Sign in | 登录 |
| P1 | `monocode-gpui/src/settings/pages/mcp.rs:266` | Remove | 移除 |
| P1 | `monocode-gpui/src/settings/pages/mcp.rs:300` | Show config | 显示配置 |
| P1 | `monocode-gpui/src/settings/pages/mobile.rs:93` | Code expired | 代码已过期 |
| P1 | `monocode-gpui/src/settings/pages/mobile.rs:408` | Your phones | 你的手机 |
| P1 | `monocode-gpui/src/settings/pages/mobile.rs:421` | Invite-only beta | 邀请制测试版 |
| P1 | `monocode-gpui/src/settings/pages/mobile.rs:442` | Get the iPhone app | 获取 iPhone 应用 |
| P1 | `monocode-gpui/src/settings/pages/mobile.rs:450` | Pair phone | 配对手机 |
| P1 | `monocode-gpui/src/settings/pages/mobile.rs:462` | Your phones can reach this desktop. | 你的手机可以连接此桌面。 |
| P1 | `monocode-gpui/src/settings/pages/mobile.rs:473` | Reconnect | 重新连接 |
| P1 | `monocode-gpui/src/settings/pages/mobile.rs:523` | Pair your iPhone or Android phone to get started. | 配对你的 iPhone 或 Android 手机即可开始使用。 |
| P1 | `monocode-gpui/src/settings/pages/mobile.rs:566` | Paired | 已配对 |
| P1 | `monocode-gpui/src/settings/pages/mobile.rs:611` | Remove {name}? | 移除 {name}？ |
| P1 | `monocode-gpui/src/settings/pages/mobile.rs:627` | Remove phone | 移除手机 |
| P1 | `monocode-gpui/src/settings/pages/mobile.rs:651` | Cancel | 取消 |
| P1 | `monocode-gpui/src/settings/pages/mobile.rs:716` | On the same Wi-Fi, phones connect without any setup. To reach this desktop from anywhere else, it needs a public address. Keep the desktop awake. | 连接同一 Wi-Fi 的手机无需设置即可连接。若要从其他网络访问此桌面，需要公网地址。请保持桌面处于唤醒状态。 |
| P1 | `monocode-gpui/src/settings/pages/mobile.rs:735` | Open the router port automatically | 自动打开路由器端口 |
| P1 | `monocode-gpui/src/settings/pages/mobile.rs:747` | Remote address | 远程地址 |
| P1 | `monocode-gpui/src/settings/pages/mobile.rs:773` | Save | 保存 |
| P1 | `monocode-gpui/src/settings/pages/mobile.rs:793` | This desktop: {} | 此桌面：{} |
| P1 | `monocode-gpui/src/settings/pages/mobile.rs:795` | Fingerprint: {} | 指纹：{} |
| P1 | `monocode-gpui/src/settings/pages/mobile.rs:878` | New code | 新代码 |
| P1 | `monocode-gpui/src/settings/pages/mobile.rs:953` | Connect a phone to this desktop | 将手机连接到此桌面 |
| P1 | `monocode-gpui/src/settings/pages/mobile.rs:989` | Can’t scan? Copy the link and open it on your phone. Each code works once. | 无法扫描？复制链接并在手机上打开。每个代码只能使用一次。 |
| P1 | `monocode-gpui/src/settings/pages/monos.rs:11` | Show monos | 显示 Mono |
| P1 | `monocode-gpui/src/settings/pages/monos.rs:11` | Agents of your own on the project rail. Each works on the projects you give it, remembers what matters and picks up habits it runs on its own. Turn this off to hide them. | 你自己的智能体显示在项目栏中。每个智能体会处理你指定的项目，记住重要信息，并自动养成习惯。关闭此项可隐藏它们。 |
| P1 | `monocode-gpui/src/settings/pages/monos.rs:11` | Show monos | 显示 Mono |
| P1 | `monocode-gpui/src/settings/pages/monos.rs:12` | Pin monos to the icon rail | 将 Mono 固定到图标栏 |
| P1 | `monocode-gpui/src/settings/pages/monos.rs:12` | When the project rail is collapsed to icons, show each Mono at the top of the rail, above a divider, instead of inside the project picker. | 当项目栏折叠为图标时，在栏顶部、分隔线上方显示每个 Mono，而不是显示在项目选择器中。 |
| P1 | `monocode-gpui/src/settings/pages/monos.rs:12` | Pin monos to the icon rail | 将 Mono 固定到图标栏 |
| P1 | `monocode-gpui/src/settings/pages/monos.rs:14` | Menu bar icon | 菜单栏图标 |
| P1 | `monocode-gpui/src/settings/pages/monos.rs:14` | Chat with a Mono or open the quick composer from the macOS menu bar. Turn this off to hide the icon. | 可从 macOS 菜单栏与 Mono 对话或打开快速编辑器。关闭此项可隐藏图标。 |
| P1 | `monocode-gpui/src/settings/pages/monos.rs:14` | Menu bar icon | 菜单栏图标 |
| P1 | `monocode-gpui/src/settings/pages/monos.rs:57` | Show Mono spawned session on the sidebar | 在侧边栏显示由 Mono 启动的会话 |
| P1 | `monocode-gpui/src/settings/pages/monos.rs:98` | Monos | Mono |
| P1 | `monocode-gpui/src/settings/pages/monos.rs:98` | Your monos | 你的 Mono |
| P1 | `monocode-gpui/src/settings/pages/monos.rs:98` | Show or hide sessions started by each Mono. Hidden sessions remain available from the Mono's chat. | 显示或隐藏每个 Mono 启动的会话。隐藏的会话仍可从该 Mono 的对话中访问。 |
| P1 | `monocode-gpui/src/settings/pages/providers.rs:30` | Show remaining capacity in usage meters. | 在用量仪表中显示剩余额度。 |
| P1 | `monocode-gpui/src/settings/pages/providers.rs:44` | Hide email addresses until clicked. | 邮箱地址在点击前隐藏。 |
| P1 | `monocode-gpui/src/settings/pages/providers.rs:57` | Global | 全局 |
| P1 | `monocode-gpui/src/settings/pages/providers.rs:126` | Show {} CLI details | 显示 {} CLI 详情 |
| P1 | `monocode-gpui/src/settings/pages/providers.rs:280` | Automatic | 自动 |
| P1 | `monocode-gpui/src/settings/pages/providers.rs:328` | Writes session titles, worktree branch names, commit messages and pull requests. Automatic uses each session's provider and its quick model. | 用于生成会话标题、工作树分支名、提交信息和拉取请求。“自动”会使用各会话的提供方及其快速模型。 |
| P1 | `monocode-gpui/src/settings/pages/providers.rs:349` | Keep idle agents ready | 保持空闲代理就绪 |
| P1 | `monocode-gpui/src/settings/pages/providers.rs:349` | Keep up to this many idle agents running for faster follow-ups. Uses additional memory. | 最多保持此数量的空闲代理运行，以便更快地跟进。会占用额外内存。 |
| P1 | `monocode-gpui/src/settings/pages/providers.rs:349` | Keep idle agents ready | 保持空闲代理就绪 |
| P1 | `monocode-gpui/src/settings/pages/providers.rs:349` | None | 无 |
| P1 | `monocode-gpui/src/settings/pages/providers.rs:350` | Claude Code hooks | Claude Code 钩子 |
| P1 | `monocode-gpui/src/settings/pages/providers.rs:350` | Run your configured Claude Code hooks. Changes apply on the next turn. | 运行已配置的 Claude Code 钩子。更改将在下一回合生效。 |
| P1 | `monocode-gpui/src/settings/pages/providers.rs:350` | Claude Code hooks | Claude Code 钩子 |
| P1 | `monocode-gpui/src/settings/pages/providers.rs:351` | Identify as Monocode to Claude (experimental) | 以 Monocode 身份向 Claude 标识（实验性） |
| P1 | `monocode-gpui/src/settings/pages/providers.rs:351` | Report Monocode as the client instead of the default sdk-cli, which community tests show uses the 5-hour limit up to ~2x faster. Anthropic hasn't confirmed this or whether relabeling is allowed. Applies to new sessions. | 以 Monocode 作为客户端进行上报，而非默认的 sdk-cli。社区测试显示，默认方式消耗 5 小时限额的速度最高可快约 2 倍。Anthropic 尚未证实此说法，也未确认是否允许更改标识。仅对新会话生效。 |
| P1 | `monocode-gpui/src/settings/pages/providers.rs:351` | Identify as Monocode to Claude | 以 Monocode 身份向 Claude 标识 |
| P1 | `monocode-gpui/src/settings/pages/providers.rs:357` | Manage sign-ins and choose accounts for each project. | 管理登录，并为每个项目选择账户。 |
| P1 | `monocode-gpui/src/settings/pages/providers.rs:366` | Choose available agents and default models for new conversations. | 为新会话选择可用的代理和默认模型。 |
| P1 | `monocode-gpui/src/settings/pages/providers.rs:374` | Small jobs Monocode runs with a model on your behalf. | Monocode 代你使用模型运行的小型任务。 |

## 7. 文档（剩余 72｜文件编辑器、资源管理器、变更/审查、搜索）

| 优先级 | 位置（文件:行） | 原字符串 | 建议中文 |
|---|---|---|---|
| P0 | `monocode-core/src/scm/review.rs:411` | Unknown commit | 未知提交 |
| P0 | `monocode-gpui/src/changes.rs:199` | No files | 无文件 |
| P0 | `monocode-gpui/src/changes.rs:632` | Pull complete | 拉取完成 |
| P0 | `monocode-gpui/src/changes.rs:660` | No provider CLI is installed to write a commit message. | 未安装用于生成提交信息的服务商 CLI。 |
| P0 | `monocode-gpui/src/changes.rs:752` | Amend a commit that is already pushed? MonoCode cannot push the result. You will need a force push from the terminal. | 要修改已推送的提交吗？MonoCode 无法推送结果，你需要在终端中强制推送。 |
| P0 | `monocode-gpui/src/changes.rs:1008` | Changes | 更改 |
| P0 | `monocode-gpui/src/changes.rs:1261` | Publish Branch | 发布分支 |
| P0 | `monocode-gpui/src/changes.rs:1306` | Publish Branch | 发布分支 |
| P0 | `monocode-gpui/src/changes.rs:1320` | Sync Changes | 同步更改 |
| P0 | `monocode-gpui/src/changes.rs:1359` | Create PR | 创建 PR |
| P0 | `monocode-gpui/src/changes.rs:1387` | View PR | 查看 PR |
| P0 | `monocode-gpui/src/changes.rs:1934` | No project folder | 无项目文件夹 |
| P0 | `monocode-gpui/src/changes.rs:1943` | No uncommitted changes | 没有未提交的更改 |
| P0 | `monocode-gpui/src/conversation/git_actions.rs:99` | Push the current branch with git.⏎⏎Do not stage, commit, amend or change anything else. Use 'git push', or 'git push -u origin <branch>' when the branch has no upstream. Never force-push. If the push is rejected, stop and report it; do not pull, rebase or merge.⏎⏎Finish with a short reply saying where it was pushed. | 使用 git 推送当前分支。⏎⏎不要暂存、提交、修改提交或更改其他任何内容。使用 'git push'；如果分支没有上游，则使用 'git push -u origin <branch>'。绝对不要强制推送。如果推送被拒绝，请停止并报告，不要拉取、变基或合并。⏎⏎完成后用简短的回复说明已推送到哪里。 |
| P0 | `monocode-gpui/src/diff_view.rs:65` | Binary file changed | 二进制文件已更改 |
| P0 | `monocode-gpui/src/diff_view.rs:67` | Diff is too large to display | 差异过大，无法显示 |
| P0 | `monocode-gpui/src/diff_view.rs:71` | No textual diff | 无文本差异 |
| P0 | `monocode-gpui/src/diff_view.rs:807` | Leave a comment… | 添加评论… |
| P0 | `monocode-gpui/src/diff_view.rs:1467` | No file changes | 无文件更改 |
| P0 | `monocode-gpui/src/diff_view.rs:1584` | Add to chat | 添加到会话 |
| P0 | `monocode-gpui/src/explorer.rs:584` | A file or folder name must be provided. | 必须提供文件或文件夹名称。 |
| P0 | `monocode-gpui/src/explorer.rs:588` | A file or folder name cannot start with a slash. | 文件或文件夹名称不能以斜杠开头。 |
| P0 | `monocode-gpui/src/explorer.rs:593` | A file or folder  | 文件或文件夹  |
| P0 | `monocode-gpui/src/explorer.rs:596` |  already exists at this location. Please choose a different name. |  已在此位置存在。请选择其他名称。 |
| P0 | `monocode-gpui/src/explorer.rs:601` | The name  | 名称  |
| P0 | `monocode-gpui/src/explorer.rs:610` | Leading or trailing whitespace detected in file or folder name. | 文件或文件夹名称的开头或结尾包含空白字符。 |
| P0 | `monocode-gpui/src/explorer.rs:937` | Cannot paste a folder into itself. | 无法将文件夹粘贴到其自身中。 |
| P0 | `monocode-gpui/src/explorer.rs:1047` | New File | 新建文件 |
| P0 | `monocode-gpui/src/explorer.rs:1048` | New Folder | 新建文件夹 |
| P0 | `monocode-gpui/src/explorer.rs:1069` | Copy Relative Path | 复制相对路径 |
| P0 | `monocode-gpui/src/explorer.rs:1497` | No project folder | 无项目文件夹 |
| P0 | `monocode-gpui/src/explorer.rs:1626` | New File | 新建文件 |
| P0 | `monocode-gpui/src/explorer.rs:1634` | New Folder | 新建文件夹 |
| P0 | `monocode-gpui/src/explorer.rs:1645` | Collapse All | 全部折叠 |
| P0 | `monocode-gpui/src/explorer.rs:1654` | Search in files ({MOD}Shift+F) | 在文件中搜索 ({MOD}Shift+F) |
| P0 | `monocode-gpui/src/file_editor/chrome.rs:122` | Wrap | 换行 |
| P0 | `monocode-gpui/src/file_editor/media.rs:294` | Copy Original File | 复制原始文件 |
| P0 | `monocode-gpui/src/file_editor/media.rs:472` | Couldn’t play this video | 无法播放此视频 |
| P0 | `monocode-gpui/src/file_editor/media.rs:473` | This video’s format or codec is unsupported, or the file is damaged. | 此视频的格式或编解码器不受支持，或文件已损坏。 |
| P0 | `monocode-gpui/src/file_editor/media.rs:488` | Retry | 重试 |
| P0 | `monocode-gpui/src/file_editor/media.rs:500` | Open externally | 在外部打开 |
| P0 | `monocode-gpui/src/file_editor/media.rs:521` | Reveal | 在访达中显示 |
| P0 | `monocode-gpui/src/file_editor/media.rs:540` | Copy path | 复制路径 |
| P0 | `monocode-gpui/src/file_editor/media.rs:561` | Video playback is unavailable on this platform | 此平台不支持视频播放 |
| P0 | `monocode-gpui/src/file_editor/media.rs:624` | Fit | 适应 |
| P0 | `monocode-gpui/src/file_editor/search.rs:6` | Invalid regex | 无效的正则表达式 |
| P0 | `monocode-gpui/src/file_editor/search.rs:10` | No results | 无结果 |
| P0 | `monocode-gpui/src/file_editor/search.rs:167` | Replace | 替换 |
| P0 | `monocode-gpui/src/file_editor/search.rs:183` | All | 全部 |
| P0 | `monocode-gpui/src/file_editor/selection.rs:206` | Add to chat | 添加到会话 |
| P0 | `monocode-gpui/src/markdown/mermaid.rs:278` | Source preview is truncated. Copy includes the complete source. | 源代码预览已截断。复制内容包含完整源代码。 |
| P0 | `monocode-gpui/src/project_search.rs:320` | No project folder | 无项目文件夹 |
| P0 | `monocode-gpui/src/project_search.rs:508` | Search in files | 在文件中搜索 |
| P0 | `monocode-gpui/src/quick_open.rs:304` | ↑ ↓ navigate    ↵ open    Esc close    > commands | ↑ ↓ 导航    ↵ 打开    Esc 关闭    > 命令 |
| P0 | `monocode-gpui/src/review.rs:78` | Staged Changes | 已暂存的更改 |
| P0 | `monocode-gpui/src/review.rs:80` | Changes | 更改 |
| P0 | `monocode-gpui/src/review.rs:93` | Session Changes | 会话更改 |
| P0 | `monocode-gpui/src/search.rs:495` | Find files, conversations, messages, and projects. | 查找文件、会话、消息和项目。 |
| P0 | `monocode-gpui/src/search.rs:990` | Results limited to the first matches | 结果仅显示前几项匹配 |
| P0 | `monocode-gpui/src/search.rs:1017` | Showing the first matches | 显示前几项匹配 |
| P0 | `monocode-gpui/src/search.rs:1186` | No projects yet | 暂无项目 |
| P0 | `monocode-gpui/src/search.rs:1187` | Type to search conversations, files and projects | 输入以搜索会话、文件和项目 |
| P0 | `monocode-gpui/src/transcript/git_turns.rs:193` | Already up to date | 已是最新 |
| P0 | `monocode-gpui/src/transcript/git_turns.rs:194` | Push didn’t go through | 推送未成功 |
| P0 | `monocode-gpui/src/transcript/git_turns.rs:198` | Pushed | 已推送 |
| P0 | `monocode-gpui/src/transcript/git_turns.rs:198` | Pushed {branch} | 已推送 {branch} |
| P0 | `monocode-gpui/src/transcript/git_turns.rs:259` | Copied | 已复制 |
| P0 | `monocode-gpui/src/transcript/git_turns.rs:330` | Pushed | 已推送 |
| P0 | `monocode-gpui/src/transcript/git_turns.rs:330` | Pushed to {repo} | 已推送到 {repo} |
| P0 | `monocode-gpui/src/transcript/git_turns.rs:336` | Ready to commit | 可以提交了 |
| P0 | `monocode-gpui/src/transcript/git_turns.rs:468` | Open {} | 打开 {} |
| P1 | `monocode-gpui/src/monos/changes.rs:735` | Couldn’t load repositories: {error} | 无法加载仓库：{error} |

## 8. 笔记（剩余 13｜笔记模块）

| 优先级 | 位置（文件:行） | 原字符串 | 建议中文 |
|---|---|---|---|
| P0 | `monocode-core/src/notes.rs:195` | Untitled | 未命名 |
| P0 | `monocode-core/src/store/notes.rs:109` | Content belongs to a different kind | 内容类型不匹配 |
| P0 | `monocode-core/src/store/notes.rs:268` | Untitled | 未命名 |
| P0 | `monocode-gpui/src/notes.rs:631` | No project | 无项目 |
| P0 | `monocode-gpui/src/notes.rs:710` | Tags | 标签 |
| P0 | `monocode-gpui/src/notes.rs:785` | Add to chat | 添加到会话 |
| P0 | `monocode-gpui/src/notes.rs:804` | Delete | 删除 |
| P0 | `monocode-gpui/src/notes.rs:819` | Source conversation | 来源会话 |
| P0 | `monocode-gpui/src/notes.rs:977` | Note | 笔记 |
| P0 | `monocode-gpui/src/notes.rs:990` | Updated {} | 已更新 {} |
| P0 | `monocode-gpui/src/notes.rs:1063` | Select a note | 选择一条笔记 |
| P0 | `monocode-gpui/src/notes.rs:1154` | Retry | 重试 |
| P0 | `monocode-gpui/src/notes/preview.rs:92` | No description | 无描述 |

## 9. 定时任务（剩余 26｜Automations（定时任务））

| 优先级 | 位置（文件:行） | 原字符串 | 建议中文 |
|---|---|---|---|
| P0 | `monocode-core/src/automations.rs:1157` | Manual only | 仅手动 |
| P0 | `monocode-gpui/src/automations.rs:697` | Reasoning | 推理 |
| P0 | `monocode-gpui/src/automations.rs:715` | Standard | 标准 |
| P0 | `monocode-gpui/src/automations.rs:720` | Speed | 速度 |
| P0 | `monocode-gpui/src/automations.rs:826` | Choose project | 选择项目 |
| P0 | `monocode-gpui/src/automations/editor.rs:479` | Repositories | 仓库 |
| P0 | `monocode-gpui/src/automations/editor.rs:625` | Choose project | 选择项目 |
| P0 | `monocode-gpui/src/automations/editor.rs:737` | Add Trigger | 添加触发器 |
| P0 | `monocode-gpui/src/automations/editor.rs:858` | Skills, @file references, and built-in commands work here. | 此处可使用技能、@文件引用和内置命令。 |
| P0 | `monocode-gpui/src/automations/editor.rs:860` | No folder | 没有文件夹 |
| P0 | `monocode-gpui/src/automations/editor.rs:902` | Start fresh | 从头开始 |
| P0 | `monocode-gpui/src/automations/editor.rs:977` | Advanced | 高级 |
| P0 | `monocode-gpui/src/automations/editor.rs:983` | Catch-up window for missed runs | 错过运行的补跑时间窗口 |
| P0 | `monocode-gpui/src/automations/editor.rs:1050` | This automation has not run yet. | 此定时任务尚未运行。 |
| P0 | `monocode-gpui/src/automations/editor.rs:1062` | Trigger | 触发器 |
| P0 | `monocode-gpui/src/automations/editor.rs:1063` | Triggered | 已触发 |
| P0 | `monocode-gpui/src/automations/editor.rs:1064` | Status | 状态 |
| P0 | `monocode-gpui/src/automations/editor.rs:1065` | Duration | 时长 |
| P0 | `monocode-gpui/src/automations/editor.rs:1070` | Test run | 测试运行 |
| P0 | `monocode-gpui/src/automations/editor.rs:1081` | Scheduled · {} | 已安排 · {} |
| P0 | `monocode-gpui/src/automations/editor.rs:1283` | Next run — | 下次运行 — |
| P0 | `monocode-gpui/src/automations/gallery.rs:52` | Start from scratch | 从头开始 |
| P0 | `monocode-gpui/src/automations/gallery.rs:58` | Write your own instructions and choose a trigger. | 编写你自己的指令并选择触发器。 |
| P0 | `monocode-gpui/src/automations/gallery.rs:185` | New automation | 新建定时任务 |
| P0 | `monocode-gpui/src/automations/gallery.rs:192` | Pick an example or start from scratch. | 选择一个示例，或从头开始。 |
| P0 | `monocode-gpui/src/automations/trigger_menu.rs:85` | No matching triggers | 没有匹配的触发器 |

## 10. 对话（剩余 117｜对话运行状态（Ready/Streaming…）、transcript、跟进队列、编辑上一条、账号用量提示、链接菜单）

| 优先级 | 位置（文件:行） | 原字符串 | 建议中文 |
|---|---|---|---|
| P0 | `monocode-gpui/src/accounts.rs:324` | Checking… | 检查中… |
| P0 | `monocode-gpui/src/accounts.rs:337` | Exhausted | 已耗尽 |
| P0 | `monocode-gpui/src/accounts.rs:347` | Running low | 余量不足 |
| P0 | `monocode-gpui/src/accounts.rs:353` | Ready | 就绪 |
| P0 | `monocode-gpui/src/accounts.rs:787` | Remove “{}”? | 移除“{}”？ |
| P0 | `monocode-gpui/src/accounts.rs:787` | Its stored credentials will be deleted and any running turns for this account will stop. Existing conversations stay in history, but cannot continue until you switch accounts. | 将删除其已保存的凭据，并停止此账户正在运行的所有轮次。现有会话会保留在历史记录中，但在切换账户前无法继续。 |
| P0 | `monocode-gpui/src/accounts.rs:787` | Remove account | 移除账户 |
| P0 | `monocode-gpui/src/accounts.rs:787` | Cancel | 取消 |
| P0 | `monocode-gpui/src/activity.rs:190` | Subagent failed | 子代理失败 |
| P0 | `monocode-gpui/src/conversation/accounts.rs:55` | Sign in to {} to continue | 登录 {} 以继续 |
| P0 | `monocode-gpui/src/conversation/accounts.rs:64` | Sign in | 登录 |
| P0 | `monocode-gpui/src/conversation/accounts.rs:198` | Ready | 就绪 |
| P0 | `monocode-gpui/src/conversation/accounts.rs:206` | Continue from where you left off. | 从上次中断处继续。 |
| P0 | `monocode-gpui/src/conversation/accounts.rs:214` | Ready | 就绪 |
| P0 | `monocode-gpui/src/conversation/accounts.rs:380` | Choose another model | 选择其他模型 |
| P0 | `monocode-gpui/src/conversation/accounts.rs:481` | Dismiss usage limit notice | 关闭用量限制提示 |
| P0 | `monocode-gpui/src/conversation/accounts.rs:514` | Usage limit reached | 已达到用量限制 |
| P0 | `monocode-gpui/src/conversation/accounts.rs:530` | Your conversation is saved. Choose another model or account to keep going. | 会话已保存。请选择其他模型或账户以继续。 |
| P0 | `monocode-gpui/src/conversation/attachment_drop.rs:83` | Drop files to attach | 拖放文件以添加附件 |
| P0 | `monocode-gpui/src/conversation/commands.rs:44` | Wait for the current turn and queued messages before /visualize. | 请等待当前轮次和排队消息完成后再执行 /visualize。 |
| P0 | `monocode-gpui/src/conversation/commands.rs:90` | Wait for the current turn and queued messages before compacting context. | 请等待当前轮次和排队消息完成后再压缩上下文。 |
| P0 | `monocode-gpui/src/conversation/commands.rs:104` | Send a message before compacting this chat. | 压缩此会话前请先发送一条消息。 |
| P0 | `monocode-gpui/src/conversation/commands.rs:139` | Compacting context… | 正在压缩上下文… |
| P0 | `monocode-gpui/src/conversation/commands.rs:246` | Ready | 就绪 |
| P0 | `monocode-gpui/src/conversation/commands.rs:248` | Stopped | 已停止 |
| P0 | `monocode-gpui/src/conversation/commands.rs:248` | Ready | 就绪 |
| P0 | `monocode-gpui/src/conversation/commands.rs:251` | Ready | 就绪 |
| P0 | `monocode-gpui/src/conversation/edit_last_turn.rs:31` | Ready | 就绪 |
| P0 | `monocode-gpui/src/conversation/edit_last_turn.rs:54` | Finish or cancel the current message edit to continue | 请先完成或取消当前消息的编辑 |
| P0 | `monocode-gpui/src/conversation/edit_last_turn.rs:90` | Editing the last message is not supported by this remote host. | 此远程主机不支持编辑上一条消息。 |
| P0 | `monocode-gpui/src/conversation/edit_last_turn.rs:110` | Preparing edit… | 正在准备编辑… |
| P0 | `monocode-gpui/src/conversation/edit_last_turn.rs:136` | Editing last message — send to replace its turn | 正在编辑上一条消息，发送后将替换该轮次 |
| P0 | `monocode-gpui/src/conversation/edit_last_turn.rs:139` | Composer or conversation changed; edit cancelled | 编辑框或会话已变化，编辑已取消 |
| P0 | `monocode-gpui/src/conversation/edit_last_turn.rs:141` | Could not edit last message: {error} | 无法编辑上一条消息：{error} |
| P0 | `monocode-gpui/src/conversation/edit_last_turn.rs:185` | Ready | 就绪 |
| P0 | `monocode-gpui/src/conversation/edit_last_turn.rs:198` | Cancel message editing before running a local command | 运行本地命令前请先取消消息编辑 |
| P0 | `monocode-gpui/src/conversation/edit_last_turn.rs:223` | Conversation changed; cancel the edit before sending | 会话已变化，发送前请先取消编辑 |
| P0 | `monocode-gpui/src/conversation/edit_last_turn.rs:255` | Rewinding last turn… | 正在回退上一轮… |
| P0 | `monocode-gpui/src/conversation/edit_last_turn.rs:309` | Could not rewind last turn: {error}. Your edited prompt is preserved. | 无法回退上一轮：{error}。你编辑的提示词已保留。 |
| P0 | `monocode-gpui/src/conversation/edit_last_turn.rs:344` | Last turn rewound; the edited prompt was saved as a draft because the composer changed | 已回退上一轮；由于编辑框已变化，编辑后的提示词已保存为草稿 |
| P0 | `monocode-gpui/src/conversation/follow_up.rs:81` | Could not save messages: {error} | 无法保存消息：{error} |
| P0 | `monocode-gpui/src/conversation/follow_up.rs:365` | The provider disconnected before accepting this message | 提供方在接受此消息前已断开连接 |
| P0 | `monocode-gpui/src/conversation/follow_up.rs:426` | Continue from where you left off. | 从上次中断处继续。 |
| P0 | `monocode-gpui/src/conversation/follow_up.rs:529` | Queued message: {} | 排队中的消息：{} |
| P0 | `monocode-gpui/src/conversation/follow_up.rs:538` | Steer queued message | 引导排队中的消息 |
| P0 | `monocode-gpui/src/conversation/follow_up.rs:538` | Steer | 引导 |
| P0 | `monocode-gpui/src/conversation/history.rs:151` | Ready | 就绪 |
| P0 | `monocode-gpui/src/conversation/response_menu.rs:112` | Loading providers… | 正在加载提供方… |
| P0 | `monocode-gpui/src/conversation/response_menu.rs:179` | No other providers are available. | 没有其他可用的提供方。 |
| P0 | `monocode-gpui/src/conversation/response_menu.rs:283` | Couldn't load models: {error} | 无法加载模型：{error} |
| P0 | `monocode-gpui/src/conversation/response_menu.rs:342` | No different models are available. | 没有其他可用模型。 |
| P0 | `monocode-gpui/src/runtime.rs:66` | Stopped | 已停止 |
| P0 | `monocode-gpui/src/runtime.rs:70` | Window closed | 窗口已关闭 |
| P0 | `monocode-gpui/src/runtime.rs:79` | Native session store unavailable | 原生会话存储不可用 |
| P0 | `monocode-gpui/src/runtime.rs:158` | Select a branch or worktree to continue this conversation. | 选择一个分支或工作树以继续此会话。 |
| P0 | `monocode-gpui/src/runtime.rs:166` | This provider account was removed. Choose another account to continue. | 该服务商账户已移除。请选择其他账户以继续。 |
| P0 | `monocode-gpui/src/runtime.rs:312` | Connecting… | 连接中… |
| P0 | `monocode-gpui/src/runtime.rs:360` | Preparing handoff… | 正在准备交接… |
| P0 | `monocode-gpui/src/runtime.rs:420` | Connecting… | 连接中… |
| P0 | `monocode-gpui/src/runtime.rs:604` | Stopped | 已停止 |
| P0 | `monocode-gpui/src/runtime.rs:614` | Streaming… | 输出中… |
| P0 | `monocode-gpui/src/runtime.rs:830` | Waiting for approval | 等待批准 |
| P0 | `monocode-gpui/src/runtime.rs:839` | Waiting for your answer | 等待你的回答 |
| P0 | `monocode-gpui/src/runtime.rs:851` | Ready | 就绪 |
| P0 | `monocode-gpui/src/runtime.rs:979` | Cancelled | 已取消 |
| P0 | `monocode-gpui/src/runtime.rs:982` | No completion result was received before the turn ended. | 本轮结束前未收到完成结果。 |
| P0 | `monocode-gpui/src/runtime.rs:1007` | Ready | 就绪 |
| P0 | `monocode-gpui/src/runtime.rs:1043` | Ready | 就绪 |
| P0 | `monocode-gpui/src/transcript/dates.rs:28` | Today | 今天 |
| P0 | `monocode-gpui/src/transcript/dates.rs:30` | Yesterday | 昨天 |
| P0 | `monocode-gpui/src/transcript/drafts.rs:162` | Draft | 草稿 |
| P0 | `monocode-gpui/src/transcript/drafts.rs:177` | Remove | 移除 |
| P0 | `monocode-gpui/src/transcript/drafts.rs:187` | Send | 发送 |
| P0 | `monocode-gpui/src/transcript/links.rs:54` | Open Link | 打开链接 |
| P0 | `monocode-gpui/src/transcript/links.rs:55` | Copy Link Address | 复制链接地址 |
| P0 | `monocode-gpui/src/transcript/links.rs:66` | Open in MonoCode | 在 MonoCode 中打开 |
| P0 | `monocode-gpui/src/transcript/links.rs:67` | Open in Default App | 用默认应用打开 |
| P0 | `monocode-gpui/src/transcript/links.rs:70` | Copy Path | 复制路径 |
| P0 | `monocode-gpui/src/transcript/links.rs:73` | Copy Relative Path | 复制相对路径 |
| P0 | `monocode-gpui/src/transcript/links.rs:214` | Dismiss | 关闭 |
| P0 | `monocode-gpui/src/transcript/selection.rs:639` | Could not save note: {error} | 无法保存笔记：{error} |
| P0 | `monocode-gpui/src/transcript/tasks.rs:67` | Tasks | 任务 |
| P0 | `monocode-gpui/src/transcript/tasks.rs:103` | No tasks | 暂无任务 |
| P0 | `monocode-gpui/src/transcript/tasks.rs:162` | Showing 100 of {} tasks | 显示 {} 个任务中的前 100 个 |
| P0 | `monocode-gpui/src/transcript/user_links.rs:453` | Updated {updated} | 更新于 {updated} |
| P0 | `monocode-gpui/src/transcript/user_links.rs:551` | Click the chip to open on GitHub | 点击标签在 GitHub 上打开 |
| P0 | `monocode-gpui/src/usage_footer/resets.rs:57` | Banked resets | 已储存的重置次数 |
| P0 | `monocode-gpui/src/usage_footer/resets.rs:118` | Expiry not provided | 未提供到期时间 |
| P0 | `monocode-gpui/src/usage_footer/resets.rs:119` | Expires now | 立即到期 |
| P0 | `monocode-gpui/src/usage_footer/resets.rs:173` | Applying… | 应用中… |
| P0 | `monocode-gpui/src/usage_footer/resets.rs:197` | Spend this reset now? | 现在使用此次重置？ |
| P1 | `monocode-gpui/src/conversation/btw.rs:491` | Side question | 旁支提问 |
| P1 | `monocode-gpui/src/conversation/btw.rs:841` | Couldn't load models: {error} | 无法加载模型：{error} |
| P1 | `monocode-gpui/src/conversation/btw.rs:886` | No models are available. | 没有可用模型。 |
| P1 | `monocode-gpui/src/conversation/btw.rs:913` | Loading models… | 正在加载模型… |
| P1 | `monocode-gpui/src/conversation/btw.rs:1214` | Discard new question | 放弃新问题 |
| P1 | `monocode-gpui/src/conversation/btw.rs:1317` | COULDN’T FINISH | 未能完成 |
| P1 | `monocode-gpui/src/conversation/btw.rs:1348` | Retry | 重试 |
| P1 | `monocode-gpui/src/conversation/btw.rs:1407` | Model | 模型 |
| P1 | `monocode-gpui/src/conversation/btw.rs:1854` | Finish a supported conversation turn before asking a side question. | 提出旁支提问前，请先完成一个受支持的会话轮次。 |
| P1 | `monocode-gpui/src/conversation/remote.rs:172` | Ready | 就绪 |
| P1 | `monocode-gpui/src/conversation/remote.rs:260` | Update MonoCode Host in Connections settings to send attachments. | 请在连接设置中更新 MonoCode Host 以发送附件。 |
| P1 | `monocode-gpui/src/conversation/remote.rs:270` | Update MonoCode Host in Connections settings to save drafts. | 请在连接设置中更新 MonoCode Host 以保存草稿。 |
| P1 | `monocode-gpui/src/conversation/remote.rs:287` | Only /plan, /compact and saved drafts are supported by this remote host. | 此远程主机仅支持 /plan、/compact 和已保存的草稿。 |
| P1 | `monocode-gpui/src/conversation/remote.rs:292` | Operator and orchestration are not available on remote projects. | 远程项目不支持 Operator 和编排功能。 |
| P1 | `monocode-gpui/src/conversation/remote.rs:345` | Restore message | 恢复消息 |
| P1 | `monocode-gpui/src/conversation/remote.rs:345` | Retry | 重试 |
| P1 | `monocode-gpui/src/conversation/remote.rs:345` | Restore message | 恢复消息 |
| P1 | `monocode-gpui/src/conversation/remote.rs:345` | Retry | 重试 |
| P1 | `monocode-gpui/src/conversation/remote.rs:375` | Clear the composer before restoring the rejected message. | 恢复被拒绝的消息前，请先清空编辑框。 |
| P1 | `monocode-gpui/src/conversation/remote_plans.rs:160` | Update MonoCode Host in Connections settings to build plans. | 请在连接设置中更新 MonoCode Host 以生成计划。 |
| P1 | `monocode-gpui/src/conversation/remote_plans.rs:225` | Build | 构建 |
| P1 | `monocode-gpui/src/mobile/transcript.rs:386` | Working | 工作中 |
| P1 | `monocode-gpui/src/mobile/transcript.rs:445` | Thinking | 思考中 |
| P1 | `monocode-gpui/src/runtime/remote.rs:412` | Question | 问题 |
| P1 | `monocode-gpui/src/runtime/remote.rs:539` | Operator and orchestration are not available on remote projects | 远程项目不支持 Operator 和编排功能 |
| P1 | `monocode-gpui/src/transcript/remote_plans.rs:71` | Open | 打开 |

## 11. 错误提示（剩余 521｜`Err(..)`/`error =`/`map_err` 等会展示给用户的错误文案）

另有 2 处已在 `feature/i18n` 接入，不在此表。

| 优先级 | 位置（文件:行） | 原字符串 | 建议中文 |
|---|---|---|---|
| P0 | `monocode-core/src/automations.rs:268` | Automation name is required and must be under 200 characters. | 定时任务名称为必填项，且不超过 200 个字符。 |
| P0 | `monocode-core/src/automations.rs:271` | Automation prompt is required. | 定时任务提示词为必填项。 |
| P0 | `monocode-core/src/automations.rs:274` | Choose a project for this automation. | 请为此定时任务选择项目。 |
| P0 | `monocode-core/src/automations.rs:280` | Invalid automation workspace mode. | 定时任务的工作区模式无效。 |
| P0 | `monocode-core/src/automations.rs:285` | Choose an existing worktree for this automation. | 请为此定时任务选择现有工作树。 |
| P0 | `monocode-core/src/automations.rs:289` | Invalid automation session folder. | 定时任务的会话文件夹无效。 |
| P0 | `monocode-core/src/automations.rs:295` | Invalid automation run mode. | 定时任务的运行模式无效。 |
| P0 | `monocode-core/src/automations.rs:301` | Invalid automation trigger. | 定时任务触发器无效。 |
| P0 | `monocode-core/src/automations.rs:304` | Invalid automation trigger event. | 定时任务触发事件无效。 |
| P0 | `monocode-core/src/automations.rs:310` | Invalid automation schedule. | 定时任务计划无效。 |
| P0 | `monocode-core/src/automations.rs:316` | Invalid automation time. | 定时任务时间无效。 |
| P0 | `monocode-core/src/automations.rs:319` | Invalid missed-run grace period. | 错过运行的宽限期无效。 |
| P0 | `monocode-core/src/automations.rs:322` | The next automation run must be in the future. | 下一次定时任务运行时间必须在将来。 |
| P0 | `monocode-core/src/automations.rs:326` | Too many automation triggers. | 定时任务触发器过多。 |
| P0 | `monocode-core/src/automations.rs:340` | Invalid automation trigger. | 定时任务触发器无效。 |
| P0 | `monocode-core/src/automations.rs:349` | Invalid automation trigger event. | 定时任务触发事件无效。 |
| P0 | `monocode-core/src/automations.rs:355` | Invalid automation schedule. | 定时任务计划无效。 |
| P0 | `monocode-core/src/automations.rs:361` | Invalid automation time. | 定时任务时间无效。 |
| P0 | `monocode-core/src/automations.rs:795` | Interrupted when MonoCode last stopped. | 上次 MonoCode 停止时已中断。 |
| P0 | `monocode-core/src/automations.rs:810` | The Inbox event prompt was not available after restart. | 重启后无法获取收件箱事件提示词。 |
| P0 | `monocode-core/src/automations.rs:854` | The following automation occurrence must advance the schedule. | 以下定时任务的运行实例必须推进计划。 |
| P0 | `monocode-core/src/automations.rs:891` | Missed the scheduled run beyond its grace period. | 已错过计划运行，且超出宽限期。 |
| P0 | `monocode-core/src/automations.rs:915` | Invalid automation trigger. | 定时任务触发器无效。 |
| P0 | `monocode-core/src/automations.rs:918` | Invalid automation trigger event. | 定时任务触发事件无效。 |
| P0 | `monocode-core/src/automations.rs:921` | Invalid automation run prompt. | 定时任务运行提示词无效。 |
| P0 | `monocode-core/src/automations.rs:982` | Invalid automation run status. | 定时任务运行状态无效。 |
| P0 | `monocode-core/src/files.rs:233` | A file or folder name cannot start with a slash. | 文件或文件夹名称不能以斜杠开头。 |
| P0 | `monocode-core/src/files.rs:238` | A file or folder name must be provided. | 必须提供文件或文件夹名称。 |
| P0 | `monocode-core/src/files.rs:255` | Invalid path | 路径无效 |
| P0 | `monocode-core/src/files.rs:349` | Cannot move a folder into itself. | 无法将文件夹移动到其自身中。 |
| P0 | `monocode-core/src/files.rs:392` | Cannot paste a folder into itself. | 无法将文件夹粘贴到其自身中。 |
| P0 | `monocode-core/src/files.rs:420` | Cannot paste a folder into itself. | 无法将文件夹粘贴到其自身中。 |
| P0 | `monocode-core/src/files.rs:437` | This isn’t available for projects on another machine yet. | 暂不支持其他机器上的项目。 |
| P0 | `monocode-core/src/files.rs:472` | This isn’t available for projects on another machine yet. | 暂不支持其他机器上的项目。 |
| P0 | `monocode-core/src/files.rs:486` | Could not reveal in Finder. | 无法在访达中显示。 |
| P0 | `monocode-core/src/files.rs:514` | Could not open the containing folder. | 无法打开所在文件夹。 |
| P0 | `monocode-core/src/files/document.rs:139` | Not a regular file | 不是普通文件 |
| P0 | `monocode-core/src/files/document.rs:173` | File is too large to preview (maximum 10 MB). | 文件过大，无法预览（最大 10 MB）。 |
| P0 | `monocode-core/src/files/document.rs:304` | Text exceeds the editor size limit. | 文本超出编辑器大小限制。 |
| P0 | `monocode-core/src/files/document.rs:308` | The file changed on disk. Reload it before saving your edits. | 文件已在磁盘上更改。请重新加载后再保存编辑。 |
| P0 | `monocode-core/src/files/document.rs:320` | The file changed on disk. Reload it before saving your edits. | 文件已在磁盘上更改。请重新加载后再保存编辑。 |
| P0 | `monocode-core/src/files/document.rs:350` | The file changed on disk. Reload it before saving your edits. | 文件已在磁盘上更改。请重新加载后再保存编辑。 |
| P0 | `monocode-core/src/scm.rs:311` | No changes to summarize | 没有可总结的更改 |
| P0 | `monocode-core/src/scm.rs:346` | No commits to include in a pull request | 没有可包含在拉取请求中的提交 |
| P0 | `monocode-core/src/scm.rs:368` | GitHub repository lookup is local only | GitHub 仓库查询仅限本地 |
| P0 | `monocode-core/src/scm.rs:390` | Pull request title cannot be empty | 拉取请求标题不能为空 |
| P0 | `monocode-core/src/scm.rs:979` | Commit message cannot be empty | 提交信息不能为空 |
| P0 | `monocode-core/src/scm.rs:1044` | GitHub did not return a repository | GitHub 未返回仓库 |
| P0 | `monocode-core/src/scm.rs:1052` | GitHub did not return a repository | GitHub 未返回仓库 |
| P0 | `monocode-core/src/scm.rs:1062` | GitHub did not return a repository | GitHub 未返回仓库 |
| P0 | `monocode-core/src/scm.rs:1116` | gh returned no output | gh 没有输出 |
| P0 | `monocode-core/src/scm.rs:1140` | Invalid path | 路径无效 |
| P0 | `monocode-core/src/scm.rs:1144` | Invalid path | 路径无效 |
| P0 | `monocode-core/src/scm/review.rs:220` | Not a git repository | 不是 Git 仓库 |
| P0 | `monocode-core/src/scm/review.rs:255` | Not a git repository | 不是 Git 仓库 |
| P0 | `monocode-core/src/scm/review.rs:317` | Not a git repository | 不是 Git 仓库 |
| P0 | `monocode-core/src/scm/review.rs:354` | File too large | 文件过大 |
| P0 | `monocode-core/src/scm/review.rs:405` | Invalid commit | 提交无效 |
| P0 | `monocode-core/src/scm/review.rs:450` | git hash-object returned an invalid hash | git hash-object 返回了无效哈希 |
| P0 | `monocode-gpui/src/changes.rs:1911` | Cancelled | 已取消 |
| P0 | `monocode-gpui/src/conversation/btw.rs:710` | This provider account was removed. Choose another account before retrying the side question. | 该提供方账户已被移除。请选择其他账户后重试旁支提问。 |
| P0 | `monocode-gpui/src/notes.rs:831` | Source conversation no longer exists. | 来源会话已不存在。 |
| P0 | `monocode-gpui/src/settings/pages/skills.rs:162` | SKILL.md is too large to preview. | SKILL.md 过大，无法预览。 |
| P0 | `monocode-gpui/src/shell/actions.rs:39` | Actions are not available on remote projects. | 远程项目不支持操作。 |
| P0 | `monocode-gpui/src/shell/actions.rs:313` | Give the action a name and a command. | 为操作设置名称和命令。 |
| P0 | `monocode-gpui/src/shell/automation_runs.rs:58` | Automations are unavailable | 定时任务不可用 |
| P0 | `monocode-gpui/src/shell/automation_runs.rs:398` | The automation's agent is unavailable | 定时任务的代理不可用 |
| P0 | `monocode-gpui/src/shell/automation_runs.rs:401` | The automation's project folder is unavailable | 定时任务的项目文件夹不可用 |
| P0 | `monocode-gpui/src/shell/automation_runs.rs:406` | The automation's worktree is unavailable | 定时任务的工作树不可用 |
| P0 | `monocode-gpui/src/shell/orchestration.rs:73` | An orchestration is already using this checkout. | 已有一个编排正在使用此检出。 |
| P0 | `monocode-gpui/src/shell/session_groups.rs:759` | Close this session's detached file panes before deleting it | 删除此会话前，请先关闭其已分离的文件面板 |
| P0 | `monocode-gpui/src/shell/session_groups.rs:769` | Close this session's terminal panes before deleting it | 删除此会话前，请先关闭其终端面板 |
| P0 | `monocode-gpui/src/shell/session_groups.rs:785` | Could not delete a session that is still open | 无法删除仍处于打开状态的会话 |
| P0 | `monocode-gpui/src/shell/settings.rs:466` | Close the terminals using this worktree first. | 请先关闭正在使用此工作树的终端。 |
| P0 | `monocode-gpui/src/shell/settings.rs:482` | Stop the running sessions using this worktree first. | 请先停止正在使用此工作树的会话。 |
| P0 | `monocode-gpui/src/shell/settings.rs:504` | Some sessions could not be deleted, so the worktree was kept. | 部分会话无法删除，因此保留了该工作树。 |
| P1 | `monocode-core/src/accounts/login.rs:59` | Could not start {} sign-in: {e} | 无法开始 {} 登录：{e} |
| P1 | `monocode-core/src/accounts/login.rs:87` | Sign-in cancelled | 已取消登录 |
| P1 | `monocode-core/src/accounts/login.rs:160` | Provider output exceeded its limit | 提供方输出超出限制 |
| P1 | `monocode-core/src/accounts/transfer.rs:17` | Provider accounts are not supported for this provider | 该提供方不支持提供方账户 |
| P1 | `monocode-core/src/accounts/transfer/codex.rs:16` | Invalid Codex thread id | Codex 线程 ID 无效 |
| P1 | `monocode-core/src/accounts/transfer/codex.rs:30` | Not a saved Codex rollout file | 不是已保存的 Codex rollout 文件 |
| P1 | `monocode-core/src/accounts/transfer/codex.rs:136` | INSERT INTO thread_spawn_edges(parent_thread_id, child_thread_id, status) VALUES (?1, ?2, ?3) ON CONFLICT(child_thread_id) DO UPDATE SET status=excluded.status WHERE parent_thread_id=excluded.parent_thread_id | INSERT INTO thread_spawn_edges(parent_thread_id, child_thread_id, status) VALUES (?1, ?2, ?3) ON CONFLICT(child_thread_id) DO UPDATE SET status=excluded.status WHERE parent_thread_id=excluded.parent_thread_id |
| P1 | `monocode-core/src/app_update/install.rs:64` | This installation cannot install native updates | 此安装无法安装原生更新 |
| P1 | `monocode-core/src/app_update/install.rs:109` | The update is not a type-2 AppImage | 该更新不是 type-2 AppImage |
| P1 | `monocode-core/src/app_update/install.rs:148` | The update archive contains an invalid app path | 更新包包含无效的应用路径 |
| P1 | `monocode-core/src/app_update/install.rs:154` | The update archive contains an unsupported entry | 更新包包含不受支持的条目 |
| P1 | `monocode-core/src/app_update/install.rs:158` | Expanded update exceeds its size limit | 解压后的更新超出大小限制 |
| P1 | `monocode-core/src/app_update/install.rs:161` | The update archive escaped its staging directory | 更新包越出了其暂存目录 |
| P1 | `monocode-core/src/app_update/install.rs:193` | The downloaded app has a different identity or version | 下载的应用身份或版本不一致 |
| P1 | `monocode-core/src/catalog.rs:103` | Invalid remote model catalog | 无效的远程模型目录 |
| P1 | `monocode-core/src/catalog.rs:647` | Model catalog exceeded 2 MiB | 模型目录超过 2 MiB |
| P1 | `monocode-core/src/catalog.rs:836` | Codex model catalog repeated a page cursor | Codex 模型目录重复了分页游标 |
| P1 | `monocode-core/src/cli.rs:69` | CLI command timed out | CLI 命令超时 |
| P1 | `monocode-core/src/cli.rs:92` | Enter an absolute path to the CLI executable. | 请输入 CLI 可执行文件的绝对路径。 |
| P1 | `monocode-core/src/cli.rs:99` | CLI executable does not exist. | CLI 可执行文件不存在。 |
| P1 | `monocode-core/src/cli.rs:110` | Codex CLI returned an invalid version. | Codex CLI 返回了无效的版本号。 |
| P1 | `monocode-core/src/files/remote.rs:106` | Invalid workspace arguments | 工作区参数无效 |
| P1 | `monocode-core/src/files/remote.rs:140` | Files can only be copied or moved within one machine. | 文件只能在同一台机器内复制或移动。 |
| P1 | `monocode-core/src/git.rs:37` | This isn’t available for projects on another machine yet. | 暂不支持其他机器上的项目。 |
| P1 | `monocode-core/src/git.rs:147` | Not a commit | 不是提交 |
| P1 | `monocode-core/src/git.rs:259` | Enter a valid branch name | 请输入有效的分支名称 |
| P1 | `monocode-core/src/git.rs:363` | This branch already has a working copy. Select it from the picker. | 该分支已有工作树。请从选择器中选择它。 |
| P1 | `monocode-core/src/git/naming.rs:124` | The worktree no longer uses its temporary branch | 工作树已不再使用其临时分支 |
| P1 | `monocode-core/src/harness_updates.rs:107` | No updater for harness | 没有可用于 harness 的更新程序 |
| P1 | `monocode-core/src/inbox.rs:945` | This issue has no pull request diff | 此问题没有拉取请求差异 |
| P1 | `monocode-core/src/inbox/avatar.rs:10` | Invalid avatar URL | 头像 URL 无效 |
| P1 | `monocode-core/src/inbox/avatar.rs:26` | Avatar is too large | 头像过大 |
| P1 | `monocode-core/src/inbox/azure_devops.rs:160` | Azure DevOps did not return the current user | Azure DevOps 未返回当前用户 |
| P1 | `monocode-core/src/inbox/azure_devops.rs:356` | Comment cannot be empty | 评论不能为空 |
| P1 | `monocode-core/src/inbox/azure_devops.rs:731` | Azure DevOps did not return that pull request | Azure DevOps 未返回该拉取请求 |
| P1 | `monocode-core/src/inbox/azure_devops.rs:864` | Azure DevOps did not return that work item | Azure DevOps 未返回该工作项 |
| P1 | `monocode-core/src/inbox/azure_devops.rs:1482` | Unknown Azure DevOps task kind | 未知的 Azure DevOps 任务类型 |
| P1 | `monocode-core/src/inbox/azure_devops.rs:1489` | Invalid Azure DevOps item number | Azure DevOps 项目编号无效 |
| P1 | `monocode-core/src/inbox/azure_devops.rs:1499` | Invalid Azure DevOps project | Azure DevOps 项目无效 |
| P1 | `monocode-core/src/inbox/azure_devops.rs:1524` | Invalid Azure DevOps repository | Azure DevOps 仓库无效 |
| P1 | `monocode-core/src/inbox/azure_devops.rs:1591` | Azure DevOps did not return the current user | Azure DevOps 未返回当前用户 |
| P1 | `monocode-core/src/inbox/azure_devops.rs:1646` | Azure DevOps personal access token is invalid or lacks permission | Azure DevOps 个人访问令牌无效或权限不足 |
| P1 | `monocode-core/src/inbox/azure_devops.rs:1649` | Azure DevOps did not find that item | Azure DevOps 未找到该项 |
| P1 | `monocode-core/src/inbox/azure_devops.rs:1655` | Could not reach Azure DevOps | 无法连接 Azure DevOps |
| P1 | `monocode-core/src/inbox/azure_devops.rs:1704` | Azure DevOps URL is invalid | Azure DevOps URL 无效 |
| P1 | `monocode-core/src/inbox/azure_devops.rs:1724` | Azure DevOps URL is invalid | Azure DevOps URL 无效 |
| P1 | `monocode-core/src/inbox/azure_devops.rs:1730` | Azure DevOps URL is invalid | Azure DevOps URL 无效 |
| P1 | `monocode-core/src/inbox/azure_devops.rs:1750` | Azure DevOps URL is invalid | Azure DevOps URL 无效 |
| P1 | `monocode-core/src/inbox/azure_devops.rs:1755` | Azure DevOps URL must include your organization or collection | Azure DevOps URL 必须包含你的组织或集合 |
| P1 | `monocode-core/src/inbox/azure_devops.rs:1803` | Could not read git remotes | 无法读取 Git 远程仓库 |
| P1 | `monocode-core/src/inbox/github.rs:173` | Unknown GitHub task kind | 未知的 GitHub 任务类型 |
| P1 | `monocode-core/src/inbox/github.rs:222` | Unknown GitHub task kind | 未知的 GitHub 任务类型 |
| P1 | `monocode-core/src/inbox/github.rs:225` | GitHub task number must be positive | GitHub 任务编号必须为正数 |
| P1 | `monocode-core/src/inbox/github.rs:244` | GitHub pull request number must be positive | GitHub 拉取请求编号必须为正数 |
| P1 | `monocode-core/src/inbox/github.rs:257` | Unknown GitHub pull request action | 未知的 GitHub 拉取请求操作 |
| P1 | `monocode-core/src/inbox/github.rs:284` | Unknown GitHub task kind | 未知的 GitHub 任务类型 |
| P1 | `monocode-core/src/inbox/github.rs:287` | Invalid GitHub item number | GitHub 项目编号无效 |
| P1 | `monocode-core/src/inbox/github.rs:447` | Unknown GitHub task kind | 未知的 GitHub 任务类型 |
| P1 | `monocode-core/src/inbox/github.rs:450` | Invalid GitHub item number | GitHub 项目编号无效 |
| P1 | `monocode-core/src/inbox/github.rs:486` | Unknown GitHub task kind | 未知的 GitHub 任务类型 |
| P1 | `monocode-core/src/inbox/github.rs:489` | Invalid GitHub item number | GitHub 项目编号无效 |
| P1 | `monocode-core/src/inbox/github.rs:493` | Comment cannot be empty | 评论不能为空 |
| P1 | `monocode-core/src/inbox/github.rs:537` | Invalid review thread | 审查线程无效 |
| P1 | `monocode-core/src/inbox/github.rs:621` | GitHub did not return a comment URL | GitHub 未返回评论 URL |
| P1 | `monocode-core/src/inbox/github.rs:627` | GitHub did not return a repository | GitHub 未返回仓库 |
| P1 | `monocode-core/src/inbox/github.rs:637` | GitHub did not return a repository | GitHub 未返回仓库 |
| P1 | `monocode-core/src/inbox/github.rs:1029` | Invalid pull request number | 拉取请求编号无效 |
| P1 | `monocode-core/src/inbox/github.rs:1077` | Pull request is missing base or head commit | 拉取请求缺少基础或头部提交 |
| P1 | `monocode-core/src/inbox/github.rs:1095` | GitHub pull request number must be positive | GitHub 拉取请求编号必须为正数 |
| P1 | `monocode-core/src/inbox/github.rs:1152` | Pull request is missing head commit | 拉取请求缺少头部提交 |
| P1 | `monocode-core/src/inbox/gitlab.rs:139` | GitLab did not return the current user | GitLab 未返回当前用户 |
| P1 | `monocode-core/src/inbox/gitlab.rs:312` | Comment cannot be empty | 评论不能为空 |
| P1 | `monocode-core/src/inbox/gitlab.rs:362` | Unknown GitLab task kind | 未知的 GitLab 任务类型 |
| P1 | `monocode-core/src/inbox/gitlab.rs:369` | Invalid GitLab item number | GitLab 项目编号无效 |
| P1 | `monocode-core/src/inbox/gitlab.rs:462` | Invalid GitLab project | GitLab 项目无效 |
| P1 | `monocode-core/src/inbox/gitlab.rs:468` | GitLab did not return that item | GitLab 未返回该项 |
| P1 | `monocode-core/src/inbox/gitlab.rs:812` | GitLab access token is invalid or lacks permission | GitLab 访问令牌无效或权限不足 |
| P1 | `monocode-core/src/inbox/gitlab.rs:818` | Could not reach GitLab | 无法连接 GitLab |
| P1 | `monocode-core/src/inbox/gitlab.rs:885` | GitLab URL is invalid | GitLab URL 无效 |
| P1 | `monocode-core/src/inbox/gitlab.rs:914` | Could not read git remotes | 无法读取 Git 远程仓库 |
| P1 | `monocode-core/src/inbox/jira.rs:130` | Enter the email address of your Atlassian account | 请输入你的 Atlassian 账户邮箱地址 |
| P1 | `monocode-core/src/inbox/jira.rs:142` | Jira did not return the current user | Jira 未返回当前用户 |
| P1 | `monocode-core/src/inbox/jira.rs:204` | Comment cannot be empty | 评论不能为空 |
| P1 | `monocode-core/src/inbox/jira.rs:213` | Could not post Jira comment | 无法发布 Jira 评论 |
| P1 | `monocode-core/src/inbox/jira.rs:287` | Jira email or API token is invalid | Jira 邮箱或 API 令牌无效 |
| P1 | `monocode-core/src/inbox/jira.rs:293` | Could not reach Jira | 无法连接 Jira |
| P1 | `monocode-core/src/inbox/jira.rs:375` | Jira project pagination did not advance | Jira 项目分页未能前进 |
| P1 | `monocode-core/src/inbox/jira.rs:546` | Missing Jira issue | 缺少 Jira 问题 |
| P1 | `monocode-core/src/inbox/jira.rs:822` | Enter your Jira site (e.g. yourteam.atlassian.net) | 请输入 Jira 站点（例如 yourteam.atlassian.net） |
| P1 | `monocode-core/src/inbox/jira.rs:838` | Jira site is invalid | Jira 站点无效 |
| P1 | `monocode-core/src/inbox/linear.rs:149` | Missing Linear issue | 缺少 Linear 问题 |
| P1 | `monocode-core/src/inbox/linear.rs:159` | Missing Linear issue | 缺少 Linear 问题 |
| P1 | `monocode-core/src/inbox/linear.rs:174` | Missing Linear issue | 缺少 Linear 问题 |
| P1 | `monocode-core/src/inbox/linear.rs:178` | Comment cannot be empty | 评论不能为空 |
| P1 | `monocode-core/src/inbox/linear.rs:182` | Invalid Linear comment | Linear 评论无效 |
| P1 | `monocode-core/src/inbox/linear.rs:311` | Could not reach Linear | 无法连接 Linear |
| P1 | `monocode-core/src/inbox/linear.rs:567` | Could not post Linear comment | 无法发布 Linear 评论 |
| P1 | `monocode-core/src/inbox/media.rs:33` | That media host is not allowed | 不允许该媒体主机 |
| P1 | `monocode-core/src/inbox/media.rs:51` | Could not fetch media | 无法获取媒体 |
| P1 | `monocode-core/src/inbox/media.rs:63` | Too many media redirects | 媒体重定向次数过多 |
| P1 | `monocode-core/src/inbox/media.rs:83` | That URL is not image or video media | 该 URL 不是图片或视频媒体 |
| P1 | `monocode-core/src/inbox/media.rs:110` | Media response was empty | 媒体响应为空 |
| P1 | `monocode-core/src/inbox/media.rs:125` | That media host is not allowed | 不允许该媒体主机 |
| P1 | `monocode-core/src/inbox/media.rs:133` | Media URL is invalid | 媒体 URL 无效 |
| P1 | `monocode-core/src/inbox/media.rs:139` | Media URL is invalid | 媒体 URL 无效 |
| P1 | `monocode-core/src/inbox/media.rs:146` | Media URL is invalid | 媒体 URL 无效 |
| P1 | `monocode-core/src/inbox/media.rs:149` | Media URL is invalid | 媒体 URL 无效 |
| P1 | `monocode-core/src/inbox/media.rs:158` | Media URL is invalid | 媒体 URL 无效 |
| P1 | `monocode-core/src/inbox/media.rs:163` | Media URL is invalid | 媒体 URL 无效 |
| P1 | `monocode-core/src/inbox/media.rs:176` | Media redirect is missing a Location header | 媒体重定向缺少 Location 标头 |
| P1 | `monocode-core/src/inbox/media.rs:182` | Insecure media redirect | 不安全的媒体重定向 |
| P1 | `monocode-core/src/mcp.rs:34` | Add one server at a time | 每次只能添加一个服务器 |
| P1 | `monocode-core/src/mcp.rs:38` | Name does not match the mcpServers entry | 名称与 mcpServers 条目不匹配 |
| P1 | `monocode-core/src/mcp.rs:45` | Server name cannot be empty or contain control characters | 服务器名称不能为空，也不能包含控制字符 |
| P1 | `monocode-core/src/mcp.rs:55` | Server configuration must be an object | 服务器配置必须是对象 |
| P1 | `monocode-core/src/mcp.rs:73` | Use either a command array or separate args | 请使用命令数组或单独的参数，二者选其一 |
| P1 | `monocode-core/src/mcp.rs:88` | Server needs either a command or a URL | 服务器需要命令或 URL |
| P1 | `monocode-core/src/mcp.rs:107` | Project directory does not exist | 项目目录不存在 |
| P1 | `monocode-core/src/mcp.rs:115` | Unsupported scope for this provider | 该提供方不支持此作用域 |
| P1 | `monocode-core/src/mcp.rs:118` | Claude Desktop local configuration requires a command | Claude Desktop 本地配置需要命令 |
| P1 | `monocode-core/src/mcp.rs:124` | Invalid OpenCode MCP scope | OpenCode MCP 作用域无效 |
| P1 | `monocode-core/src/mcp.rs:144` | Unsupported MCP provider | 不支持的 MCP 提供方 |
| P1 | `monocode-core/src/mcp.rs:216` | OpenCode local server type must be local | OpenCode 本地服务器类型必须为 local |
| P1 | `monocode-core/src/mcp.rs:242` | OpenCode command must contain non-empty strings | OpenCode 命令必须包含非空字符串 |
| P1 | `monocode-core/src/mcp.rs:245` | Use either env or environment | 请使用 env 或 environment，二者选其一 |
| P1 | `monocode-core/src/mcp.rs:255` | environment values must be strings | environment 的值必须是字符串 |
| P1 | `monocode-core/src/mcp.rs:266` | OpenCode remote server type must be remote | OpenCode 远程服务器类型必须为 remote |
| P1 | `monocode-core/src/mcp.rs:321` | Existing OpenCode config uses the 2.x MCP layout | 现有 OpenCode 配置使用 2.x 版 MCP 布局 |
| P1 | `monocode-core/src/mcp.rs:330` | Existing OpenCode config uses the 1.x MCP layout | 现有 OpenCode 配置使用 1.x 版 MCP 布局 |
| P1 | `monocode-core/src/mcp.rs:787` | Invalid Claude MCP scope | Claude MCP 作用域无效 |
| P1 | `monocode-core/src/mcp.rs:804` | Codex CLI adds user-scoped servers only | Codex CLI 仅添加用户级服务器 |
| P1 | `monocode-core/src/mcp.rs:808` | Unsupported MCP provider | 不支持的 MCP 提供方 |
| P1 | `monocode-core/src/mcp.rs:829` | Local server type must be stdio | 本地服务器类型必须为 stdio |
| P1 | `monocode-core/src/mcp.rs:892` | Invalid MCP server name | MCP 服务器名称无效 |
| P1 | `monocode-core/src/mcp.rs:897` | Unsupported MCP provider | 不支持的 MCP 提供方 |
| P1 | `monocode-core/src/mcp.rs:913` | Invalid MCP server name | MCP 服务器名称无效 |
| P1 | `monocode-core/src/mcp.rs:916` | Invalid MCP scope | MCP 作用域无效 |
| P1 | `monocode-core/src/mobile/host.rs:214` | Invalid push token | 推送令牌无效 |
| P1 | `monocode-core/src/mobile/host.rs:220` | Invalid push token | 推送令牌无效 |
| P1 | `monocode-core/src/mobile/host.rs:365` | Enable mobile access first | 请先启用移动访问 |
| P1 | `monocode-core/src/mobile/host.rs:414` | Invalid mobile catalog | 移动端目录无效 |
| P1 | `monocode-core/src/mobile/host.rs:576` | Desktop mobile identity is missing. Remove paired devices before creating a new identity. | 缺少桌面端移动身份。请先移除已配对设备，再创建新身份。 |
| P1 | `monocode-core/src/mobile/host.rs:596` | Invitation expired | 邀请已过期 |
| P1 | `monocode-core/src/mobile/host.rs:638` | Update MonoCode on both devices | 请在两台设备上更新 MonoCode |
| P1 | `monocode-core/src/mobile/host.rs:643` | Invalid mobile parameters | 移动端参数无效 |
| P1 | `monocode-core/src/mobile/host.rs:648` | Mobile access disabled | 移动访问已禁用 |
| P1 | `monocode-core/src/mobile/host.rs:690` | Unsupported mobile operation | 不支持的移动端操作 |
| P1 | `monocode-core/src/mobile/host.rs:700` | Desktop is busy; try again | 桌面端忙碌，请重试 |
| P1 | `monocode-core/src/mobile/host.rs:723` | Device revoked | 设备已撤销 |
| P1 | `monocode-core/src/mobile/host.rs:732` | Update MonoCode on both devices | 请在两台设备上更新 MonoCode |
| P1 | `monocode-core/src/mobile/host.rs:735` | Unsupported mobile operation | 不支持的移动端操作 |
| P1 | `monocode-core/src/mobile/host.rs:747` | Mobile access disabled | 移动访问已禁用 |
| P1 | `monocode-core/src/mobile/host.rs:755` | Device revoked or not paired | 设备已撤销或未配对 |
| P1 | `monocode-core/src/mobile/host.rs:765` | Desktop is busy; try again | 桌面端忙碌，请重试 |
| P1 | `monocode-core/src/mobile/host.rs:794` | Desktop is unavailable | 桌面端不可用 |
| P1 | `monocode-core/src/mobile/router.rs:93` | Router did not answer NAT-PMP | 路由器未响应 NAT-PMP |
| P1 | `monocode-core/src/mobile/router.rs:104` | Invalid NAT-PMP response | NAT-PMP 响应无效 |
| P1 | `monocode-core/src/mobile/router.rs:108` | Router is behind another NAT. Add a reachable remote address. | 路由器位于另一层 NAT 之后。请添加可访问的远程地址。 |
| P1 | `monocode-core/src/mobile/router.rs:114` | Invalid NAT-PMP mapping | NAT-PMP 映射无效 |
| P1 | `monocode-core/src/mobile/router.rs:127` | Router is behind another NAT. Add a reachable remote address. | 路由器位于另一层 NAT 之后。请添加可访问的远程地址。 |
| P1 | `monocode-core/src/mobile/router.rs:206` | Router setup failed | 路由器设置失败 |
| P1 | `monocode-core/src/mono/api.rs:20` | Unknown app action. Run app help | 未知的应用操作。请运行 app help |
| P1 | `monocode-core/src/mono/api.rs:37` | before must be a turn ID | before 必须为轮次 ID |
| P1 | `monocode-core/src/mono/api.rs:76` | modelSettings must be an object of strings | modelSettings 必须为字符串对象 |
| P1 | `monocode-core/src/mono/api.rs:79` | An unsent draft cannot send a completion notification | 未发送的草稿无法发送完成通知 |
| P1 | `monocode-core/src/mono/api.rs:87` | Unknown runtimeMode | 未知的 runtimeMode |
| P1 | `monocode-core/src/mono/api.rs:93` | workspaceMode must be current or worktree | workspaceMode 必须为 current 或 worktree |
| P1 | `monocode-core/src/mono/api.rs:99` | placement must be tab, right or down | placement 必须为 tab、right 或 down |
| P1 | `monocode-core/src/mono/api.rs:104` | besideSessionId requires placement right or down | besideSessionId 需要 placement 为 right 或 down |
| P1 | `monocode-core/src/mono/api.rs:115` | tags must be an array of up to 20 short strings | tags 必须为最多 20 个短字符串组成的数组 |
| P1 | `monocode-core/src/mono/bridge.rs:145` | Invalid app request | 应用请求无效 |
| P1 | `monocode-core/src/mono/bridge.rs:161` | Invalid app capability | 应用能力无效 |
| P1 | `monocode-core/src/mono/bridge.rs:213` | Input too large | 输入过大 |
| P1 | `monocode-core/src/mono/bridge.rs:235` | App access requires a local endpoint | 应用访问需要本地端点 |
| P1 | `monocode-core/src/mono/bridge.rs:268` | App response unavailable | 应用响应不可用 |
| P1 | `monocode-core/src/mono/bridge.rs:413` | Oversized or incomplete MCP frame | MCP 帧过大或不完整 |
| P1 | `monocode-core/src/mono/cards.rs:19` | Card type must be pr, session, choices or habit | 卡片类型必须为 pr、session、choices 或 habit |
| P1 | `monocode-core/src/mono/cards.rs:44` | repo must be owner/name | repo 必须为 owner/name 格式 |
| P1 | `monocode-core/src/mono/files.rs:187` | Not a Mono id | 不是有效的 Mono ID |
| P1 | `monocode-core/src/mono/habits.rs:49` | Choose hourly, daily, weekdays or weekly, a valid 24-hour time, minute 0–59 and weekday 0–6 | 请选择每小时、每天、工作日或每周，并填写有效的 24 小时制时间、0–59 分钟和 0–6 的星期 |
| P1 | `monocode-core/src/mono/habits.rs:102` | No next habit run found | 未找到下一次习惯执行 |
| P1 | `monocode-core/src/mono/habits.rs:155` | A habit needs a name and instructions | 习惯需要名称和说明 |
| P1 | `monocode-core/src/mono/habits.rs:239` | At most 20 habits per Mono | 每个 Mono 最多 20 个习惯 |
| P1 | `monocode-core/src/mono/habits.rs:248` | Habits kept changing; try again | 习惯持续变更，请重试 |
| P1 | `monocode-core/src/mono/heartbeat.rs:56` | Heartbeat state kept changing; try again | 心跳状态持续变更，请重试 |
| P1 | `monocode-core/src/mono/memory.rs:41` | A memory fact must contain 1–1000 characters | 记忆条目必须为 1–1000 个字符 |
| P1 | `monocode-core/src/mono/memory.rs:44` | until must be a date like 2026-10-31 | until 必须为类似 2026-10-31 的日期 |
| P1 | `monocode-core/src/mono/memory.rs:61` | Use a topic name containing letters, numbers, spaces, dots or dashes | 主题名称请使用字母、数字、空格、点或短横线 |
| P1 | `monocode-core/src/mono/memory.rs:111` | Memory changed; reload before editing this fact | 记忆已变更，请重新加载后再编辑此条目 |
| P1 | `monocode-core/src/mono/memory.rs:147` | find must not be empty | find 不能为空 |
| P1 | `monocode-core/src/mono/memory.rs:157` | Read memory and quote text matching exactly one live entry | 请读取记忆，并引用与且仅与一条有效条目匹配的文本 |
| P1 | `monocode-core/src/mono/memory.rs:251` | Memory kept changing; try again | 记忆持续变更，请重试 |
| P1 | `monocode-core/src/mono/memory.rs:262` | Use a few specific words to search memory | 请使用几个具体词语搜索记忆 |
| P1 | `monocode-core/src/orchestration.rs:73` | Task plan is too large. | 任务计划过大。 |
| P1 | `monocode-core/src/orchestration.rs:87` | Provide a title and 1–12 assignments. | 请提供标题和 1–12 项任务分配。 |
| P1 | `monocode-core/src/orchestration.rs:149` | Task dependencies contain a cycle or unknown task ID. | 任务依赖包含循环或未知的任务 ID。 |
| P1 | `monocode-core/src/project_appearance.rs:205` | Choose an image smaller than 30 MB. | 请选择小于 30 MB 的图片。 |
| P1 | `monocode-core/src/provider.rs:496` | The saved Mono Codex context could not be resumed. Retry to keep its saved context. | 无法恢复已保存的 Mono Codex 上下文。请重试以保留其已保存的上下文。 |
| P1 | `monocode-core/src/provider.rs:916` | Claude Code did not confirm context compaction | Claude Code 未确认上下文压缩 |
| P1 | `monocode-core/src/provider.rs:1325` | Background text response exceeded its limit | 后台文本响应超出限制 |
| P1 | `monocode-core/src/provider.rs:1388` | Stopped | 已停止 |
| P1 | `monocode-core/src/provider.rs:1580` | Stopped | 已停止 |
| P1 | `monocode-core/src/provider.rs:1656` | Stopped | 已停止 |
| P1 | `monocode-core/src/provider.rs:1659` | Stopped | 已停止 |
| P1 | `monocode-core/src/provider.rs:1688` | Stopped | 已停止 |
| P1 | `monocode-core/src/provider.rs:1691` | Background text request timed out | 后台文本请求超时 |
| P1 | `monocode-core/src/provider.rs:1750` | Stopped | 已停止 |
| P1 | `monocode-core/src/provider.rs:1755` | Stopped | 已停止 |
| P1 | `monocode-core/src/provider.rs:1802` | Stopped | 已停止 |
| P1 | `monocode-core/src/provider.rs:1826` | Stopped | 已停止 |
| P1 | `monocode-core/src/provider.rs:1831` | Command discovery timed out | 命令发现超时 |
| P1 | `monocode-core/src/provider.rs:1844` | Model discovery timed out | 模型发现超时 |
| P1 | `monocode-core/src/provider/acp.rs:823` | Devin is not logged in. Run devin auth login in a terminal, then retry. | Devin 未登录。请在终端中运行 devin auth login，然后重试。 |
| P1 | `monocode-core/src/provider/commands.rs:152` | Send a message before compacting this chat. | 压缩此会话前请先发送一条消息。 |
| P1 | `monocode-core/src/provider/opencode.rs:199` | Stopped | 已停止 |
| P1 | `monocode-core/src/provider/opencode.rs:313` | OpenCode background service did not report a password. | OpenCode 后台服务未返回密码。 |
| P1 | `monocode-core/src/provider/opencode.rs:381` | Stopped | 已停止 |
| P1 | `monocode-core/src/provider/opencode.rs:384` | OpenCode server exited before it was ready | OpenCode 服务器在就绪前退出 |
| P1 | `monocode-core/src/provider/opencode.rs:393` | OpenCode server exited before reporting a URL | OpenCode 服务器在报告 URL 前退出 |
| P1 | `monocode-core/src/provider/opencode.rs:398` | OpenCode server startup timed out | OpenCode 服务器启动超时 |
| P1 | `monocode-core/src/provider/opencode.rs:416` | Stopped | 已停止 |
| P1 | `monocode-core/src/provider/opencode.rs:452` | Stopped | 已停止 |
| P1 | `monocode-core/src/provider/opencode.rs:456` | OpenCode server exited | OpenCode 服务器已退出 |
| P1 | `monocode-core/src/provider/opencode.rs:537` | OpenCode event stream ended unexpectedly. | OpenCode 事件流意外结束。 |
| P1 | `monocode-core/src/provider/opencode.rs:549` | OpenCode event stream startup timed out | OpenCode 事件流启动超时 |
| P1 | `monocode-core/src/provider/opencode.rs:552` | OpenCode compaction timed out | OpenCode 压缩超时 |
| P1 | `monocode-core/src/provider/opencode.rs:555` | Background text request timed out | 后台文本请求超时 |
| P1 | `monocode-core/src/provider/opencode/client.rs:107` | OpenCode event stream ended unexpectedly. | OpenCode 事件流意外结束。 |
| P1 | `monocode-core/src/provider/opencode/client.rs:172` | Stopped | 已停止 |
| P1 | `monocode-core/src/provider/opencode/client.rs:230` | OpenCode event stream closed during startup | OpenCode 事件流在启动期间关闭 |
| P1 | `monocode-core/src/provider/opencode/events.rs:17` | OpenCode compaction was interrupted | OpenCode 压缩已中断 |
| P1 | `monocode-core/src/provider/pi.rs:118` | Pi model discovery timed out | Pi 模型发现超时 |
| P1 | `monocode-core/src/provider/pi.rs:291` | OMP command failed | OMP 命令失败 |
| P1 | `monocode-core/src/provider/questions.rs:56` | Codex sent an unsupported user-input request. | Codex 发送了不支持的用户输入请求。 |
| P1 | `monocode-core/src/provider/questions.rs:60` | The provider requested secret input, which cannot be collected in the conversation. | 提供方请求机密输入，无法在会话中收集。 |
| P1 | `monocode-core/src/provider/questions.rs:79` | Codex sent an unsupported user-input question. | Codex 发送了不支持的用户输入问题。 |
| P1 | `monocode-core/src/provider/questions.rs:97` | Provider sent duplicate question IDs | 提供方发送了重复的问题 ID |
| P1 | `monocode-core/src/provider/rewind.rs:49` | This provider does not support editing the last turn | 该提供方不支持编辑上一轮 |
| P1 | `monocode-core/src/provider/rewind.rs:86` | Pi resumed a different session; history was preserved | Pi 恢复了其他会话；历史记录已保留 |
| P1 | `monocode-core/src/provider/rewind.rs:89` | Stop the current turn before editing the last message | 编辑上一条消息前请先停止当前轮次 |
| P1 | `monocode-core/src/provider/rewind.rs:95` | Edit cancelled | 已取消编辑 |
| P1 | `monocode-core/src/provider/rewind.rs:107` | Codex resumed a different thread; history was preserved | Codex 恢复了其他线程；历史记录已保留 |
| P1 | `monocode-core/src/provider/rewind.rs:115` | Stop the current turn before editing the last message | 编辑上一条消息前请先停止当前轮次 |
| P1 | `monocode-core/src/provider/rewind.rs:222` | Provider rejected rewind | 提供方拒绝回退 |
| P1 | `monocode-core/src/remote.rs:181` | Use HTTPS, or an HTTP loopback address forwarded through SSH | 请使用 HTTPS，或通过 SSH 转发的 HTTP 本地回环地址 |
| P1 | `monocode-core/src/remote.rs:189` | Host URL must contain only the scheme, hostname, and port | 主机 URL 只能包含协议、主机名和端口 |
| P1 | `monocode-core/src/remote.rs:197` | Remote connection store is invalid | 远程连接存储无效 |
| P1 | `monocode-core/src/remote.rs:260` | The host request did not complete. Retry to confirm its result. | 主机请求未完成。请重试以确认结果。 |
| P1 | `monocode-core/src/remote.rs:271` | Host response is too large | 主机响应过大 |
| P1 | `monocode-core/src/remote.rs:322` | Enter the device token issued by monocode-host pair | 请输入 monocode-host pair 颁发的设备令牌 |
| P1 | `monocode-core/src/remote.rs:332` | This host uses an incompatible protocol version | 此主机使用的协议版本不兼容 |
| P1 | `monocode-core/src/remote.rs:401` | Unsupported remote operation | 不支持的远程操作 |
| P1 | `monocode-core/src/remote.rs:443` | Host identity changed. Add this machine again before continuing. | 主机身份已变更。请先重新添加此机器再继续。 |
| P1 | `monocode-core/src/remote.rs:601` | This host uses an incompatible protocol version | 此主机使用的协议版本不兼容 |
| P1 | `monocode-core/src/remote.rs:623` | The installed host package still lacks Explorer and Changes. Install a newer MonoCode release with updated host packages. | 已安装的主机包仍缺少资源管理器和变更功能。请安装包含更新主机包的较新 MonoCode 版本。 |
| P1 | `monocode-core/src/remote/attachments.rs:119` | Image is larger than 20 MB. | 图片大于 20 MB。 |
| P1 | `monocode-core/src/remote/attachments.rs:142` | Invalid image transfer | 图片传输无效 |
| P1 | `monocode-core/src/remote/protocol.rs:95` | Session sync base does not match | 会话同步基线不匹配 |
| P1 | `monocode-core/src/remote/protocol.rs:136` | Invalid session sync response | 会话同步响应无效 |
| P1 | `monocode-core/src/remote/protocol.rs:171` | Session transfer has too many pieces | 会话传输分片过多 |
| P1 | `monocode-core/src/remote/protocol.rs:188` | Session transfer has an unexpected length | 会话传输长度异常 |
| P1 | `monocode-core/src/remote/protocol.rs:191` | Session transfer is too large | 会话传输过大 |
| P1 | `monocode-core/src/remote/protocol.rs:195` | Invalid session transfer data | 会话传输数据无效 |
| P1 | `monocode-core/src/remote/ssh.rs:93` | Connection cancelled | 已取消连接 |
| P1 | `monocode-core/src/remote/ssh.rs:126` | Invalid SSH prompt response | SSH 提示响应无效 |
| P1 | `monocode-core/src/remote/ssh.rs:339` | Connection cancelled | 已取消连接 |
| P1 | `monocode-core/src/remote/ssh.rs:503` | Connection cancelled | 已取消连接 |
| P1 | `monocode-core/src/remote/ssh_askpass.rs:73` | SSH prompt exceeded its size limit | SSH 提示超出大小限制 |
| P1 | `monocode-core/src/resources.rs:193` | Could not read process usage | 无法读取进程用量 |
| P1 | `monocode-core/src/resources.rs:281` | The owning agent has exited or changed | 所属代理已退出或已变更 |
| P1 | `monocode-core/src/resources.rs:284` | Use Stop agent for the agent process | 请对代理进程使用“停止代理” |
| P1 | `monocode-core/src/resources.rs:287` | This process has exited or changed; refresh the list | 此进程已退出或已变更；请刷新列表 |
| P1 | `monocode-core/src/resources.rs:290` | This process is no longer owned by MonoCode | 此进程已不再由 MonoCode 管理 |
| P1 | `monocode-core/src/skills.rs:612` | Use a lowercase name with letters, numbers, and hyphens. | 请使用由小写字母、数字和连字符组成的名称。 |
| P1 | `monocode-core/src/store.rs:402` | Start a new remote conversation to change provider | 若要更改提供方，请开始新的远程会话 |
| P1 | `monocode-core/src/store.rs:781` | Remote transcripts are owned by the host | 远程转录内容由主机管理 |
| P1 | `monocode-core/src/store/app_access.rs:44` | Request ID was already used with different input | 请求 ID 已用于不同的输入 |
| P1 | `monocode-core/src/store/edit.rs:102` | This provider does not support editing the last turn | 该提供方不支持编辑上一轮 |
| P1 | `monocode-core/src/store/edit.rs:106` | Conversation changed; reopen it before editing | 会话已变更，请重新打开后再编辑 |
| P1 | `monocode-core/src/store/edit.rs:120` | Codex did not expose an exact user turn to edit | Codex 未提供可编辑的确切用户轮次 |
| P1 | `monocode-core/src/store/edit.rs:144` | This message has attachment links without a saved attachment manifest and cannot be edited safely | 此消息包含附件链接但没有已保存的附件清单，无法安全编辑 |
| P1 | `monocode-core/src/store/edit.rs:199` | Conversation changed; its history was preserved | 会话已变更，历史记录已保留 |
| P1 | `monocode-core/src/store/notes.rs:343` | Invalid note ID | 笔记 ID 无效 |
| P1 | `monocode-core/src/store/notes.rs:428` | Content is too large | 内容过大 |
| P1 | `monocode-core/src/store/notes.rs:492` | Content is too large | 内容过大 |
| P1 | `monocode-core/src/store/notes.rs:543` | Note no longer exists | 笔记已不存在 |
| P1 | `monocode-core/src/store/notes.rs:548` | Drop an image file. | 拖入图片文件。 |
| P1 | `monocode-core/src/store/notes.rs:551` | Image is too large (maximum 20 MB). | 图片过大（最大 20 MB）。 |
| P1 | `monocode-core/src/store/notes.rs:559` | Drop a PNG, JPG, GIF, WebP, or SVG image. | 请拖入 PNG、JPG、GIF、WebP 或 SVG 图片。 |
| P1 | `monocode-core/src/store/notes.rs:609` | Invalid note image path | 笔记图片路径无效 |
| P1 | `monocode-core/src/store/notes.rs:616` | Invalid note image path | 笔记图片路径无效 |
| P1 | `monocode-core/src/store/notes.rs:623` | Note image was not found | 未找到笔记图片 |
| P1 | `monocode-core/src/store/remote_legacy.rs:260` | This legacy request is already assigned to another tab | 此旧版请求已分配给另一个标签页 |
| P1 | `monocode-core/src/store/shared/blocks.rs:512` | Invalid transcript update | 转录更新无效 |
| P1 | `monocode-core/src/store/shared/blocks.rs:522` | Invalid attachment manifest; history was preserved | 附件清单无效；历史记录已保留 |
| P1 | `monocode-core/src/store/shared/edit.rs:13` | Conversation metadata changed; its history was preserved | 会话元数据已变更，历史记录已保留 |
| P1 | `monocode-core/src/store/shared/edit.rs:53` | This provider does not support editing the last turn | 该提供方不支持编辑上一轮 |
| P1 | `monocode-core/src/store/shared/edit.rs:61` | Editing a turn across a provider handoff is unavailable | 无法跨提供方交接编辑轮次 |
| P1 | `monocode-core/src/store/shared/edit.rs:65` | Conversation changed; reopen it before editing | 会话已变更，请重新打开后再编辑 |
| P1 | `monocode-core/src/store/shared/edit.rs:76` | This contextual user message cannot be edited | 此上下文用户消息无法编辑 |
| P1 | `monocode-core/src/store/shared/edit.rs:148` | This message has attachment links without a saved attachment manifest and cannot be edited safely | 此消息包含附件链接但没有已保存的附件清单，无法安全编辑 |
| P1 | `monocode-core/src/store/shared/edit.rs:151` | No editable prompt text or attachments | 没有可编辑的提示文本或附件 |
| P1 | `monocode-core/src/usage.rs:314` | Codex returned an unknown reset result | Codex 返回了未知的重置结果 |
| P1 | `monocode-core/src/usage/claude.rs:123` | Could not remove the account's Claude Keychain credentials | 无法移除账户的 Claude 钥匙串凭据 |
| P1 | `monocode-core/src/usage/claude.rs:127` | Removing Claude credentials timed out | 移除 Claude 凭据超时 |
| P1 | `monocode-core/src/visual.rs:81` | Invalid visual event handler | 无效的视觉内容事件处理程序 |
| P1 | `monocode-core/src/visual.rs:89` | Visual event payload is too large | 视觉内容事件负载过大 |
| P1 | `monocode-core/src/visual.rs:96` | Visual stopped after an execution error; reload it to continue | 视觉内容因执行错误已停止；请重新加载以继续 |
| P1 | `monocode-core/src/visual.rs:113` | Visual component tree exceeds 1 MiB | 视觉内容组件树超过 1 MiB |
| P1 | `monocode-core/src/visual.rs:142` | This visual control is disabled | 此视觉内容控件已禁用 |
| P1 | `monocode-core/src/visual.rs:166` | Invalid value for this visual control | 此视觉内容控件的值无效 |
| P1 | `monocode-core/src/visual/model.rs:29` | Visual title must contain 1–160 characters | Visual 标题必须为 1–160 个字符 |
| P1 | `monocode-core/src/visual/model.rs:318` | Visual tree exceeds 512 nodes or 16 levels | Visual 树超过 512 个节点或 16 层 |
| P1 | `monocode-core/src/visual/model.rs:335` | Grid columns must be 1–12 | 网格列数必须为 1–12 |
| P1 | `monocode-core/src/visual/model.rs:376` | Gauge max must exceed min | 仪表最大值必须大于最小值 |
| P1 | `monocode-core/src/visual/model.rs:386` | Donuts need 1–12 slices | 环形图需要 1–12 个切片 |
| P1 | `monocode-core/src/visual/model.rs:393` | A donut needs at least one positive slice | 环形图至少需要一个正值切片 |
| P1 | `monocode-core/src/visual/model.rs:407` | Heatmaps need 1–32 rows of 1–128 values | 热力图需要 1–32 行，每行 1–128 个值 |
| P1 | `monocode-core/src/visual/model.rs:410` | Heatmap rows must have equal lengths | 热力图各行长度必须相同 |
| P1 | `monocode-core/src/visual/model.rs:415` | Heatmap labels must match its rows and columns | 热力图标签必须与其行和列匹配 |
| P1 | `monocode-core/src/visual/model.rs:440` | Table needs 1–24 columns and at most 250 rows | 表格需要 1–24 列，且最多 250 行 |
| P1 | `monocode-core/src/visual/model.rs:447` | Every table row must match its columns | 每个表格行必须与其列匹配 |
| P1 | `monocode-core/src/visual/model.rs:462` | Charts need 1–8 series and at most 512 labels | 图表需要 1–8 个系列，且最多 512 个标签 |
| P1 | `monocode-core/src/visual/model.rs:466` | Chart series need 1–512 values and matching labels | 图表系列需要 1–512 个值和匹配的标签 |
| P1 | `monocode-core/src/visual/model.rs:471` | Chart series must have equal lengths | 图表系列长度必须相同 |
| P1 | `monocode-core/src/visual/model.rs:475` | Visual data point budget exceeded | 超出 Visual 数据点预算 |
| P1 | `monocode-core/src/visual/model.rs:502` | Slider max must exceed min | 滑块最大值必须大于最小值 |
| P1 | `monocode-core/src/visual/model.rs:528` | Select needs 1–24 options and a valid selected index | 选择器需要 1–24 个选项和有效的选中索引 |
| P1 | `monocode-core/src/visual/model.rs:541` | Tabs need 1–12 labels and a valid selected index | 标签页需要 1–12 个标签和有效的选中索引 |
| P1 | `monocode-core/src/visual/model.rs:556` | Canvas shape budget exceeded | 超出画布形状预算 |
| P1 | `monocode-core/src/visual/model.rs:571` | Scene object budget exceeded | 超出场景对象预算 |
| P1 | `monocode-core/src/visual/model.rs:582` | Camera eye and target must differ | 相机位置与目标必须不同 |
| P1 | `monocode-core/src/visual/model.rs:586` | Camera must not point exactly along the vertical axis | 相机不能恰好沿竖直轴指向 |
| P1 | `monocode-core/src/visual/model.rs:600` | A data row may hold at most 512 values | 每个数据行最多只能包含 512 个值 |
| P1 | `monocode-core/src/visual/model.rs:604` | Visual data point budget exceeded | 超出 Visual 数据点预算 |
| P1 | `monocode-core/src/visual/model.rs:624` | Visual text budget exceeded | 超出 Visual 文本预算 |
| P1 | `monocode-core/src/visual/model.rs:627` | Visual text may not contain NUL | Visual 文本不能包含 NUL |
| P1 | `monocode-core/src/visual/model.rs:668` | Polyline needs 2–1024 points | 折线需要 2–1024 个点 |
| P1 | `monocode-core/src/visual/model.rs:684` | Visual geometry vertex budget exceeded | 超出 Visual 几何顶点预算 |
| P1 | `monocode-core/src/visual/model.rs:704` | Meshes need 3–2048 vertices and 1–4096 triangles | 网格需要 3–2048 个顶点和 1–4096 个三角面 |
| P1 | `monocode-core/src/visual/model.rs:716` | Mesh triangle references a missing vertex | 网格三角面引用了不存在的顶点 |
| P1 | `monocode-core/src/visual/model.rs:721` | Scene line needs 2–1024 points | 场景线需要 2–1024 个点 |
| P1 | `monocode-core/src/visual/model.rs:735` | Visual geometry budget exceeded | 超出 Visual 几何预算 |
| P1 | `monocode-core/src/visual/model.rs:746` | Invalid visual event handler | 无效的视觉内容事件处理程序 |
| P1 | `monocode-core/src/visual_bridge.rs:249` | A visual session turn is already active | 视觉内容会话轮次已在进行中 |
| P1 | `monocode-core/src/visual_bridge.rs:291` | The session turn has ended | 会话轮次已结束 |
| P1 | `monocode-core/src/visual_bridge.rs:301` | Visual source exceeds 64 KiB | 视觉内容源码超过 64 KiB |
| P1 | `monocode-core/src/visual_bridge.rs:315` | Visual title exceeds 160 characters | 视觉内容标题超过 160 个字符 |
| P1 | `monocode-core/src/visual_bridge.rs:344` | Invalid visual request | 无效的视觉内容请求 |
| P1 | `monocode-core/src/visual_bridge.rs:365` | Invalid visual capability | 无效的视觉内容能力 |
| P1 | `monocode-core/src/visual_bridge.rs:371` | Invalid request id | 无效的请求 ID |
| P1 | `monocode-core/src/visual_bridge.rs:388` | Request id already used for another visual | 该请求 ID 已用于其他视觉内容 |
| P1 | `monocode-core/src/visual_bridge.rs:413` | Visual publication is in progress; retry the same request id | 视觉内容发布进行中；请使用相同的请求 ID 重试 |
| P1 | `monocode-core/src/visual_bridge.rs:416` | This turn has reached its visual publication limit | 本轮已达到视觉内容发布上限 |
| P1 | `monocode-core/src/visual_bridge.rs:429` | Visual receipt capacity reached | 视觉内容回执容量已满 |
| P1 | `monocode-core/src/visual_bridge.rs:448` | The session turn has ended | 会话轮次已结束 |
| P1 | `monocode-core/src/visual_bridge.rs:453` | The session turn has ended | 会话轮次已结束 |
| P1 | `monocode-core/src/visual_bridge.rs:458` | Visual publication was not saved | 视觉内容发布未保存 |
| P1 | `monocode-core/src/visual_bridge.rs:462` | Visual publication timed out | 视觉内容发布超时 |
| P1 | `monocode-core/src/visual_bridge.rs:485` | Visual source exceeds 64 KiB | 视觉内容源码超过 64 KiB |
| P1 | `monocode-core/src/visual_bridge.rs:496` | Visual input must be an object | 视觉内容输入必须是对象 |
| P1 | `monocode-core/src/visual_bridge.rs:511` | Request id must contain 1–128 bytes | 请求 ID 必须为 1–128 字节 |
| P1 | `monocode-core/src/visual_bridge.rs:536` | Visual endpoint must be loopback | 视觉内容端点必须是环回地址 |
| P1 | `monocode-core/src/visual_bridge.rs:614` | Usage: monocode-gpui visual docs | 用法：monocode-gpui visual docs |
| P1 | `monocode-core/src/visual_bridge.rs:619` | Expected visual docs, visual check or visual show | 应为 visual docs、visual check 或 visual show |
| P1 | `monocode-core/src/visual_bridge.rs:641` | Visual input exceeds 1 MiB | 视觉内容输入超过 1 MiB |
| P1 | `monocode-core/src/visual_bridge.rs:666` | Visual input must be an object | 视觉内容输入必须是对象 |
| P1 | `monocode-core/src/visual_bridge.rs:775` | Unknown native visual tool | 未知的原生视觉内容工具 |
| P1 | `monocode-core/src/visual_bridge.rs:807` | Oversized or incomplete MCP frame | MCP 帧过大或不完整 |
| P1 | `monocode-core/src/worktree_management.rs:49` | The main working copy cannot be deleted | 无法删除主工作树 |
| P1 | `monocode-core/src/worktree_management.rs:52` | Create a branch for this detached worktree before deleting it. | 删除此分离的工作树前，请先为其创建分支。 |
| P1 | `monocode-core/src/worktree_management.rs:55` | This worktree is locked. Unlock it in Git before deleting it. | 此工作树已锁定。请先在 Git 中解锁再删除。 |
| P1 | `monocode-gpui/src/composer_completion.rs:456` | Stopped | 已停止 |
| P1 | `monocode-gpui/src/conversation/mobile.rs:46` | This session’s working copy was removed. Select a branch or worktree on desktop to continue. | 该会话的工作副本已被移除。请在桌面端选择分支或工作树后继续。 |
| P1 | `monocode-gpui/src/conversation/mobile.rs:50` | This session is still opening on desktop. Try again in a moment. | 该会话仍在桌面端打开中，请稍后重试。 |
| P1 | `monocode-gpui/src/conversation/mobile.rs:65` | This session is no longer paused by a usage limit | 该会话已不再因用量限制而暂停 |
| P1 | `monocode-gpui/src/conversation/mobile.rs:68` | This session changed. Wait for it to refresh and try again. | 该会话已变化。请等待刷新后重试。 |
| P1 | `monocode-gpui/src/conversation/mobile.rs:345` | Choose an answer or skip the question | 请选择答案或跳过此问题 |
| P1 | `monocode-gpui/src/conversation/mobile.rs:398` | Choose an answer or skip the question | 请选择答案或跳过此问题 |
| P1 | `monocode-gpui/src/inbox.rs:890` | Enter an API token | 输入 API 令牌 |
| P1 | `monocode-gpui/src/inbox.rs:914` | GitHub is not connected. Run gh auth login in a terminal, then check again. | GitHub 未连接。请在终端运行 gh auth login，然后重新检查。 |
| P1 | `monocode-gpui/src/markdown/mermaid.rs:177` | Diagram is too large to preview. You can still copy its source. | 图表过大，无法预览。你仍可复制其源代码。 |
| P1 | `monocode-gpui/src/markdown/mermaid.rs:183` | Diagram has too many nodes or connections to preview. | 图表节点或连线过多，无法预览。 |
| P1 | `monocode-gpui/src/markdown/mermaid.rs:202` | Diagram has invalid dimensions. | 图表尺寸无效。 |
| P1 | `monocode-gpui/src/markdown/mermaid_input.rs:19` | Diagram style command exceeds the parser budget. | 图表样式命令超出解析器限制。 |
| P1 | `monocode-gpui/src/markdown/mermaid_input.rs:56` | Diagram exceeds the parser expansion budget. | 图表超出解析器展开限制。 |
| P1 | `monocode-gpui/src/markdown/mermaid_input.rs:135` | Diagram contains an unsupported or unsafe style value. | 图表包含不受支持或不安全的样式值。 |
| P1 | `monocode-gpui/src/mobile/project.rs:88` | That is outside the project | 该路径不在项目范围内 |
| P1 | `monocode-gpui/src/mobile/project.rs:159` | Not a file | 不是文件 |
| P1 | `monocode-gpui/src/mobile/project.rs:169` | Binary files cannot be edited. | 无法编辑二进制文件。 |
| P1 | `monocode-gpui/src/mobile/project.rs:171` | File is not valid UTF-8. | 文件不是有效的 UTF-8 编码。 |
| P1 | `monocode-gpui/src/mobile/project.rs:439` | Unsupported git action | 不支持的 Git 操作 |
| P1 | `monocode-gpui/src/monos/cards.rs:154` | Failed | 失败 |
| P1 | `monocode-gpui/src/monos/host.rs:54` | A habit run cannot schedule more runs | 习惯运行无法再安排更多运行 |
| P1 | `monocode-gpui/src/monos/host.rs:181` | Request ID was already used with different input | 请求 ID 已用于不同的输入 |
| P1 | `monocode-gpui/src/monos/host.rs:227` | Request ID was already used with different input | 请求 ID 已用于不同的输入 |
| P1 | `monocode-gpui/src/monos/host.rs:251` | Input must be a JSON object | 输入必须是 JSON 对象 |
| P1 | `monocode-gpui/src/monos/host.rs:410` | Session is outside the assigned project | 会话不在指定的项目范围内 |
| P1 | `monocode-gpui/src/monos/host.rs:439` | Session is outside the assigned project | 会话不在指定的项目范围内 |
| P1 | `monocode-gpui/src/monos/host.rs:451` | Session is busy or has an unsent draft | 会话忙碌或有未发送的草稿 |
| P1 | `monocode-gpui/src/monos/host.rs:544` | Session is outside this project | 会话不在此项目内 |
| P1 | `monocode-gpui/src/monos/host.rs:558` | Folder not found | 未找到文件夹 |
| P1 | `monocode-gpui/src/monos/host.rs:620` | Session is outside assigned projects | 会话不在指定项目范围内 |
| P1 | `monocode-gpui/src/monos/host.rs:667` | HTML artifacts are no longer supported. Write kind document, and show charts or visuals with visual_show in your reply. | 不再支持 HTML 产物。请编写 kind 为 document 的内容，并在回复中使用 visual_show 显示图表或视觉内容。 |
| P1 | `monocode-gpui/src/monos/host.rs:669` | Use kind document | 使用 kind document |
| P1 | `monocode-gpui/src/monos/host.rs:746` | Unknown action. Run app help to see supported actions | 未知操作。运行 app help 查看支持的操作 |
| P1 | `monocode-gpui/src/monos/mobile.rs:209` | Unknown mascot | 未知吉祥物 |
| P1 | `monocode-gpui/src/monos/mobile.rs:239` | Unknown model | 未知模型 |
| P1 | `monocode-gpui/src/monos/mobile.rs:271` | Unknown file | 未知文件 |
| P1 | `monocode-gpui/src/monos/mobile.rs:274` | Mono is no longer available | Mono 已不可用 |
| P1 | `monocode-gpui/src/monos/work.rs:68` | Document unavailable. It may have been deleted. | 文档不可用，可能已被删除。 |
| P1 | `monocode-gpui/src/notifications/platform.rs:50` | Notification settings are unavailable on this platform | 此平台不支持通知设置 |
| P1 | `monocode-gpui/src/notifications/platform_macos.rs:162` | Notifications require an app bundle | 通知需要应用包 |
| P1 | `monocode-gpui/src/notifications/platform_macos.rs:167` | Notifications are not authorized | 未授权发送通知 |
| P1 | `monocode-gpui/src/notifications/updater.rs:217` | The app is closing; the update was not installed | 应用正在关闭，更新未安装 |
| P1 | `monocode-gpui/src/project_settings.rs:278` | Could not open the image picker. | 无法打开图片选择器。 |
| P1 | `monocode-gpui/src/project_settings.rs:590` | Could not open the image picker. | 无法打开图片选择器。 |
| P1 | `monocode-gpui/src/quick_composer.rs:704` | This provider does not support attachments | 该服务商不支持附件 |
| P1 | `monocode-gpui/src/quick_composer/hotkey.rs:169` | This Quick composer shortcut is not supported. | 不支持此快速编辑框快捷键。 |
| P1 | `monocode-gpui/src/runtime/remote.rs:169` | Remote attachments have not finished uploading | 远程附件尚未上传完成 |
| P1 | `monocode-gpui/src/runtime/remote.rs:191` | Host returned a receipt for another command | 主机返回了另一条命令的回执 |
| P1 | `monocode-gpui/src/runtime/remote.rs:194` | Host returned a receipt for another session | 主机返回了另一个会话的回执 |
| P1 | `monocode-gpui/src/runtime/remote.rs:197` | Host command receipt has no revision | 主机命令回执缺少版本号 |
| P1 | `monocode-gpui/src/runtime/remote.rs:237` | Too many attachments (20 maximum) | 附件过多（最多 20 个） |
| P1 | `monocode-gpui/src/runtime/remote.rs:279` | Too many attachments (20 maximum) | 附件过多（最多 20 个） |
| P1 | `monocode-gpui/src/runtime/remote.rs:289` | Attachment belongs to another machine | 附件属于另一台机器 |
| P1 | `monocode-gpui/src/runtime/remote.rs:345` | Attachment changed during upload | 附件在上传期间发生变化 |
| P1 | `monocode-gpui/src/runtime/remote.rs:349` | Host returned an invalid attachment offset | 主机返回了无效的附件偏移量 |
| P1 | `monocode-gpui/src/runtime/remote.rs:357` | Attachment changed during upload | 附件在上传期间发生变化 |
| P1 | `monocode-gpui/src/runtime/remote.rs:535` | A remote command needs confirmation. Choose Retry before sending another message. | 远程命令需要确认。请先选择重试，再发送其他消息。 |
| P1 | `monocode-gpui/src/runtime/remote.rs:577` | Worktree belongs to another machine | 工作树属于另一台机器 |
| P1 | `monocode-gpui/src/runtime/remote.rs:766` | Steering is not supported by this remote host | 此远程主机不支持引导 |
| P1 | `monocode-gpui/src/settings/pages/connections.rs:81` | Host identity changed | 主机身份已更改 |
| P1 | `monocode-gpui/src/settings/pages/connections.rs:609` | Enter a host URL and device token. | 输入主机 URL 和设备令牌。 |
| P1 | `monocode-gpui/src/shell/mobile_host.rs:772` | Unsupported mobile operation | 不支持的移动端操作 |
| P1 | `monocode-gpui/src/shell/mobile_host.rs:1277` | Desktop is still working on this; try again | 桌面端仍在处理中，请稍后重试 |
| P1 | `monocode-gpui/src/shell/mobile_host.rs:1404` | Enter a title under 200 characters | 请输入少于 200 个字符的标题 |
| P1 | `monocode-gpui/src/shell/mobile_host.rs:1448` | A Mono's conversation can't be renamed | Mono 的会话无法重命名 |
| P1 | `monocode-gpui/src/shell/mobile_host.rs:1451` | This session can't be changed from the phone | 无法在手机上更改此会话 |
| P1 | `monocode-gpui/src/shell/mobile_host.rs:1453` | Unsupported mobile command | 不支持的移动端命令 |
| P1 | `monocode-gpui/src/shell/mobile_host.rs:1769` | This provider does not support account switching | 该提供方不支持切换账户 |
| P1 | `monocode-gpui/src/shell/mobile_host.rs:2033` | This document is no longer available | 该文档已不可用 |
| P1 | `monocode-gpui/src/shell/mobile_host.rs:2069` | Mono is no longer available | Mono 已不可用 |
| P1 | `monocode-gpui/src/shell/mobile_host.rs:2133` | Mono is no longer available | Mono 已不可用 |
| P1 | `monocode-gpui/src/shell/mobile_host.rs:2365` | Enter a message under 100,000 characters | 请输入不超过 100,000 个字符的消息 |

## 12. 通知（剩余 115｜通知偏好、收件箱（inbox））

| 优先级 | 位置（文件:行） | 原字符串 | 建议中文 |
|---|---|---|---|
| P1 | `monocode-core/src/inbox/azure_devops.rs:617` | [System.AssignedTo] = @me | [System.AssignedTo] = @me |
| P1 | `monocode-core/src/inbox/azure_devops.rs:620` | [System.State] NOT IN ('Closed', 'Done', 'Removed') | [System.State] NOT IN ('Closed', 'Done', 'Removed') |
| P1 | `monocode-core/src/inbox/azure_devops.rs:623` | [System.Id] > 0 | [System.Id] > 0 |
| P1 | `monocode-core/src/inbox/azure_devops.rs:1700` | Enter your Azure DevOps organization URL (e.g. https://dev.azure.com/myorg) | 请输入你的 Azure DevOps 组织 URL（例如 https://dev.azure.com/myorg） |
| P1 | `monocode-core/src/inbox/github.rs:1207` | SUCCESS | 成功 |
| P1 | `monocode-core/src/inbox/github.rs:1208` | FAILURE | 失败 |
| P1 | `monocode-core/src/inbox/github.rs:1208` | ERROR | 错误 |
| P1 | `monocode-core/src/inbox/github.rs:1208` | TIMED_OUT | 超时 |
| P1 | `monocode-core/src/inbox/github.rs:1208` | ACTION_REQUIRED | 需要操作 |
| P1 | `monocode-core/src/inbox/github.rs:1208` | STARTUP_FAILURE | 启动失败 |
| P1 | `monocode-core/src/inbox/github.rs:1209` | QUEUED | 排队中 |
| P1 | `monocode-core/src/inbox/github.rs:1209` | IN_PROGRESS | 进行中 |
| P1 | `monocode-core/src/inbox/github.rs:1209` | PENDING | 待处理 |
| P1 | `monocode-core/src/inbox/github.rs:1209` | WAITING | 等待中 |
| P1 | `monocode-core/src/inbox/github.rs:1209` | REQUESTED | 已请求 |
| P1 | `monocode-core/src/inbox/github.rs:1210` | NEUTRAL | 中性 |
| P1 | `monocode-core/src/inbox/github.rs:1210` | SKIPPED | 已跳过 |
| P1 | `monocode-core/src/inbox/github.rs:1211` | CANCELLED | 已取消 |
| P1 | `monocode-core/src/inbox/github.rs:1326` | GitHub did not return a work item | GitHub 未返回工作项 |
| P1 | `monocode-core/src/inbox/jira.rs:310` | Jira denied access. Check the API token's permissions | Jira 拒绝访问。请检查 API 令牌的权限 |
| P1 | `monocode-core/src/inbox/jira.rs:311` | Jira could not find that issue | Jira 找不到该问题 |
| P1 | `monocode-gpui/src/conversation/notifications.rs:62` | The provider is no longer waiting for this approval | 提供方已不再等待此审批 |
| P1 | `monocode-gpui/src/conversation/notifications.rs:73` | The provider is no longer waiting for this approval | 提供方已不再等待此审批 |
| P1 | `monocode-gpui/src/inbox.rs:403` | Not connected | 未连接 |
| P1 | `monocode-gpui/src/inbox.rs:411` | Connected | 已连接 |
| P1 | `monocode-gpui/src/inbox.rs:946` | Merge queued or auto-merge enabled. | 已加入合并队列或启用自动合并。 |
| P1 | `monocode-gpui/src/inbox/diff.rs:103` | No textual diff | 无文本差异 |
| P1 | `monocode-gpui/src/inbox/ui.rs:129` | APPROVED | 已批准 |
| P1 | `monocode-gpui/src/inbox/ui.rs:129` | Approved | 已批准 |
| P1 | `monocode-gpui/src/inbox/ui.rs:130` | CHANGES_REQUESTED | 已请求修改 |
| P1 | `monocode-gpui/src/inbox/ui.rs:130` | Changes requested | 已请求修改 |
| P1 | `monocode-gpui/src/inbox/ui.rs:131` | COMMENTED | 已评论 |
| P1 | `monocode-gpui/src/inbox/ui.rs:131` | Commented | 已评论 |
| P1 | `monocode-gpui/src/inbox/ui.rs:132` | DISMISSED | 已驳回 |
| P1 | `monocode-gpui/src/inbox/ui.rs:132` | Dismissed | 已驳回 |
| P1 | `monocode-gpui/src/inbox/ui.rs:133` | PENDING | 待处理 |
| P1 | `monocode-gpui/src/inbox/ui.rs:133` | Pending | 待处理 |
| P1 | `monocode-gpui/src/inbox/ui.rs:134` | REVIEW_REQUIRED | 需要审查 |
| P1 | `monocode-gpui/src/inbox/ui.rs:134` | Review required | 需要审查 |
| P1 | `monocode-gpui/src/inbox/ui.rs:245` | Merged | 已合并 |
| P1 | `monocode-gpui/src/inbox/ui.rs:246` | Closed | 已关闭 |
| P1 | `monocode-gpui/src/inbox/ui.rs:427` | Add connection | 添加连接 |
| P1 | `monocode-gpui/src/inbox/ui.rs:494` | Add a connection to start using the Inbox. | 添加连接以开始使用收件箱。 |
| P1 | `monocode-gpui/src/inbox/ui.rs:496` | Loading inbox… | 正在加载收件箱… |
| P1 | `monocode-gpui/src/inbox/ui.rs:500` | Open a project to fill the inbox | 打开项目以填充收件箱 |
| P1 | `monocode-gpui/src/inbox/ui.rs:502` | No items match these filters | 没有符合这些筛选条件的项目 |
| P1 | `monocode-gpui/src/inbox/ui.rs:506` | No matching issues or pull requests | 没有匹配的议题或拉取请求 |
| P1 | `monocode-gpui/src/inbox/ui.rs:838` | Unassigned | 未指派 |
| P1 | `monocode-gpui/src/inbox/ui.rs:842` | Created {} | 创建于 {} |
| P1 | `monocode-gpui/src/inbox/ui.rs:846` | Updated {} | 已更新 {} |
| P1 | `monocode-gpui/src/inbox/ui.rs:897` | Related threads | 相关讨论 |
| P1 | `monocode-gpui/src/inbox/ui.rs:1314` | Resolved | 已解决 |
| P1 | `monocode-gpui/src/inbox/ui.rs:1758` | Activity | 动态 |
| P1 | `monocode-gpui/src/inbox/ui.rs:1917` | No description | 无描述 |
| P1 | `monocode-gpui/src/inbox/ui.rs:1962` | Replying to {author} | 回复 {author} |
| P1 | `monocode-gpui/src/inbox/ui.rs:2274` | No project | 无项目 |
| P1 | `monocode-gpui/src/inbox/ui.rs:2661` | the base branch | 基础分支 |
| P1 | `monocode-gpui/src/inbox/ui.rs:2692` | The pull request will close without merging. You can reopen it later. | 拉取请求将关闭且不合并。之后可以重新打开。 |
| P1 | `monocode-gpui/src/inbox/ui.rs:2698` | The pull request will return to the open state. | 拉取请求将恢复为打开状态。 |
| P1 | `monocode-gpui/src/inbox/ui.rs:2704` | Reviewers will see that this pull request is ready for feedback. | 审查者将看到此拉取请求已可接受反馈。 |
| P1 | `monocode-gpui/src/inbox/ui.rs:2710` | Reviewers will see that this pull request is not ready to merge. | 审查者将看到此拉取请求尚未准备好合并。 |
| P1 | `monocode-gpui/src/notifications/app_update.rs:117` | What's new | 新功能 |
| P1 | `monocode-gpui/src/notifications/app_update.rs:271` | Release notes for this version are not available in this build. | 此版本的更新说明在当前构建中不可用。 |
| P1 | `monocode-gpui/src/notifications/app_update.rs:319` | What's new | 新功能 |
| P1 | `monocode-gpui/src/notifications/approvals.rs:273` | Allow | 允许 |
| P1 | `monocode-gpui/src/notifications/approvals.rs:297` | Deny | 拒绝 |
| P1 | `monocode-gpui/src/notifications/errors.rs:36` | Error | 错误 |
| P1 | `monocode-gpui/src/notifications/github_activity.rs:62` | Updated on GitHub · details unavailable | 已在 GitHub 上更新 · 详情不可用 |
| P1 | `monocode-gpui/src/notifications/github_activity.rs:64` | Metadata or status changed | 元数据或状态已更改 |
| P1 | `monocode-gpui/src/notifications/github_activity.rs:261` | GET | GET |
| P1 | `monocode-gpui/src/notifications/github_activity.rs:264` | if type ==  | if type ==  |
| P1 | `monocode-gpui/src/notifications/github_activity.rs:264` |  then map({id,sha,user:{login:.user.login},author:{login:.author.login},body:((.body //  |  then map({id,sha,user:{login:.user.login},author:{login:.author.login},body:((.body //  |
| P1 | `monocode-gpui/src/notifications/github_activity.rs:264` | )[0:256]),state,submitted_at,created_at,html_url,commit:{message:((.commit.message //  | )[0:256]),state,submitted_at,created_at,html_url,commit:{message:((.commit.message //  |
| P1 | `monocode-gpui/src/notifications/github_activity.rs:264` | )[0:256]),committer:{date:.commit.committer.date}}}) else {title,state,merged,updated_at} end | )[0:256]),committer:{date:.commit.committer.date}}}) else {title,state,merged,updated_at} end |
| P1 | `monocode-gpui/src/notifications/harness_updates.rs:171` | Update all | 全部更新 |
| P1 | `monocode-gpui/src/notifications/harness_updates.rs:212` | ✓ Updated to {version} | ✓ 已更新到 {version} |
| P1 | `monocode-gpui/src/notifications/layout_notice.rs:44` | Try the Focused layout | 试用专注布局 |
| P1 | `monocode-gpui/src/notifications/layout_notice.rs:46` | Try the Focused layout | 试用专注布局 |
| P1 | `monocode-gpui/src/notifications/layout_notice.rs:48` | A project switcher, workspace tabs and a right panel. Switch back to Classic anytime in Settings → Appearance → Layout. | 包含项目切换器、工作区标签页和右侧面板。随时可在 设置 → 外观 → 布局 中切换回经典布局。 |
| P1 | `monocode-gpui/src/notifications/layout_notice.rs:53` | Not now | 暂不 |
| P1 | `monocode-gpui/src/notifications/layout_notice.rs:57` | Try it | 试用 |
| P1 | `monocode-gpui/src/notifications/linked_activity.rs:121` | GitHub activity | GitHub 动态 |
| P1 | `monocode-gpui/src/notifications/linked_activity.rs:180` | Comment | 评论 |
| P1 | `monocode-gpui/src/notifications/platform.rs:37` | Native notifications are unavailable on this platform | 此平台不支持原生通知 |
| P1 | `monocode-gpui/src/notifications/reminders.rs:187` | Open session | 打开会话 |
| P1 | `monocode-gpui/src/notifications/reminders.rs:207` | Snooze | 稍后提醒 |
| P1 | `monocode-gpui/src/notifications/reminders.rs:224` | Dismiss | 关闭 |
| P1 | `monocode-gpui/src/notifications/reminders.rs:269` | Due reminders | 到期提醒 |
| P1 | `monocode-gpui/src/notifications/reminders.rs:295` | Couldn’t load reminders. | 无法加载提醒。 |
| P1 | `monocode-gpui/src/notifications/reminders.rs:302` | Retry | 重试 |
| P1 | `monocode-gpui/src/notifications/reminders.rs:330` | Desktop alerts are off. Enable in Settings. | 桌面提醒已关闭。请在设置中开启。 |
| P1 | `monocode-gpui/src/notifications/updater.rs:295` | Checking… | 检查中… |
| P1 | `monocode-gpui/src/notifications/updater.rs:304` | You’re on the latest version. | 你已使用最新版本。 |
| P1 | `monocode-gpui/src/notifications/updater.rs:321` | Installing… | 正在安装… |
| P1 | `monocode-gpui/src/settings/notification_preferences.rs:357` | Permission needed | 需要授权 |
| P1 | `monocode-gpui/src/settings/notification_preferences.rs:365` | Open System Settings | 打开系统设置 |
| P1 | `monocode-gpui/src/settings/notification_preferences.rs:377` | Not available on this platform | 此平台不可用 |
| P1 | `monocode-gpui/src/settings/notification_preferences.rs:470` | Until resumed | 直到恢复 |
| P1 | `monocode-gpui/src/settings/notification_preferences.rs:471` | Choose date and time | 选择日期和时间 |
| P1 | `monocode-gpui/src/settings/notification_preferences.rs:557` | Muted until resumed | 已静音，直到恢复 |
| P1 | `monocode-gpui/src/settings/notification_preferences.rs:586` | Resume notifications | 恢复通知 |
| P1 | `monocode-gpui/src/settings/notification_preferences.rs:650` | Select all projects | 选择所有项目 |
| P1 | `monocode-gpui/src/settings/notification_preferences.rs:694` | All notifications paused | 已暂停所有通知 |
| P1 | `monocode-gpui/src/settings/notification_preferences.rs:696` | All categories enabled | 已启用所有类别 |
| P1 | `monocode-gpui/src/settings/notification_preferences.rs:702` | Your category choices apply when notifications resume. You can edit them while muted. | 恢复通知后将应用你选择的类别。静音期间仍可编辑。 |
| P1 | `monocode-gpui/src/settings/notification_preferences.rs:879` | Open a project or connect an Inbox provider to configure its notifications. | 打开项目或连接收件箱服务商以配置其通知。 |
| P1 | `monocode-gpui/src/settings/notification_preferences.rs:881` | Project notifications | 项目通知 |
| P1 | `monocode-gpui/src/settings/notification_preferences.rs:881` | Choose sounds, banners and sidebar indicators by category. Mute pauses them without changing your choices. Unread items stay marked in Inbox. | 按类别选择声音、横幅和侧边栏指示器。静音会暂停这些提示，但不会更改你的选择。未读项目会在收件箱中保持标记。 |
| P1 | `monocode-gpui/src/settings/notification_preferences.rs:929` | Mute all notifications until | 静音所有通知直到 |
| P1 | `monocode-gpui/src/settings/notification_preferences.rs:937` | Time · Local time, 24-hour | 时间 · 本地时间，24 小时制 |
| P1 | `monocode-gpui/src/settings/notification_preferences.rs:974` | Cancel | 取消 |
| P1 | `monocode-gpui/src/settings/notification_preferences.rs:989` | Mute until then | 静音至该时间 |
| P1 | `monocode-gpui/src/settings/pages/inbox.rs:66` | Installation guide | 安装指南 |
| P1 | `monocode-gpui/src/settings/pages/inbox.rs:70` | Check again | 再次检查 |
| P1 | `monocode-gpui/src/shell/notifications.rs:685` | Session reminder | 会话提醒 |

## 13. 其他（剩余 174｜Mono、移动端/远程、Provider/核心 crate 等未归入上述模块的文案）

| 优先级 | 位置（文件:行） | 原字符串 | 建议中文 |
|---|---|---|---|
| P1 | `monocode-core/src/catalog.rs:554` | Off | 关闭 |
| P1 | `monocode-core/src/catalog/claude.rs:81` | Context | 上下文 |
| P1 | `monocode-core/src/external_editor.rs:29` | Visual Studio Code | Visual Studio Code |
| P1 | `monocode-core/src/external_editor.rs:42` | Visual Studio Code Insiders | Visual Studio Code Insiders |
| P1 | `monocode-core/src/external_editor.rs:64` | VSCodium | VSCodium |
| P1 | `monocode-core/src/external_editor.rs:77` | Cursor | Cursor |
| P1 | `monocode-core/src/external_editor.rs:90` | Zed | Zed |
| P1 | `monocode-core/src/external_editor.rs:102` | Windsurf | Windsurf |
| P1 | `monocode-core/src/external_editor.rs:114` | Sublime Text | Sublime Text |
| P1 | `monocode-core/src/files.rs:461` | No application could open this file. | 没有应用能打开此文件。 |
| P1 | `monocode-core/src/files/document.rs:150` | File is too large to preview (maximum 32 MB). | 文件过大，无法预览（最大 32 MB）。 |
| P1 | `monocode-core/src/files/document.rs:159` | File is too large to preview (maximum 32 MB). | 文件过大，无法预览（最大 32 MB）。 |
| P1 | `monocode-core/src/files/document.rs:209` | Not a readable image. | 不是可读取的图片。 |
| P1 | `monocode-core/src/files/document.rs:229` | Not a readable image. | 不是可读取的图片。 |
| P1 | `monocode-core/src/files/document.rs:239` | Binary files cannot be edited. | 无法编辑二进制文件。 |
| P1 | `monocode-core/src/files/document.rs:244` | This file is not UTF-8 text. | 该文件不是 UTF-8 文本。 |
| P1 | `monocode-core/src/files/document.rs:249` | This file contains lines too long to edit (maximum 16 KB per line). | 该文件包含过长、无法编辑的行（每行最大 16 KB）。 |
| P1 | `monocode-core/src/git.rs:396` | HEAD | HEAD |
| P1 | `monocode-core/src/git.rs:433` | Worktree created, but could not be found. Refresh the working copies. | 工作树已创建，但找不到它。请刷新工作树。 |
| P1 | `monocode-core/src/harness_updates.rs:59` | CLI returned no version | CLI 未返回版本号 |
| P1 | `monocode-core/src/harness_updates.rs:75` | npm registry returned no version | npm 注册表未返回版本号 |
| P1 | `monocode-core/src/mobile/host.rs:205` | Mobile service unavailable | 移动端服务不可用 |
| P1 | `monocode-core/src/mobile/host.rs:265` | Off | 关闭 |
| P1 | `monocode-core/src/mobile/host.rs:341` | Mobile access disabled | 移动访问已禁用 |
| P1 | `monocode-core/src/mobile/host.rs:480` | Desktop closed | 桌面端已关闭 |
| P1 | `monocode-core/src/mobile/router.rs:165` | Off | 关闭 |
| P1 | `monocode-core/src/mobile/router.rs:168` | Asking the router… | 正在询问路由器… |
| P1 | `monocode-core/src/mobile/router.rs:173` | Open | 打开 |
| P1 | `monocode-core/src/mono/bridge.rs:118` | MONOCODE_APP_ENDPOINT | MONOCODE_APP_ENDPOINT |
| P1 | `monocode-core/src/mono/bridge.rs:119` | MONOCODE_APP_TOKEN | MONOCODE_APP_TOKEN |
| P1 | `monocode-core/src/mono/bridge.rs:120` | MONOCODE_APP_SESSION | MONOCODE_APP_SESSION |
| P1 | `monocode-core/src/mono/heartbeat.rs:294` | Untitled | 未命名 |
| P1 | `monocode-core/src/mono/memory.rs:163` | - ~~{old}~~ · superseded {day} | - ~~{old}~~ · 已被取代 {day} |
| P1 | `monocode-core/src/mono/memory.rs:295` | MEMORY.md | MEMORY.md |
| P1 | `monocode-core/src/mono/work.rs:76` | Agent session | 代理会话 |
| P1 | `monocode-core/src/orchestration.rs:100` | Task IDs must be unique and contain only letters, numbers, '-' and '_'. | 任务 ID 必须唯一，且只能包含字母、数字、“-”和“_”。 |
| P1 | `monocode-core/src/provider.rs:538` | Answer the supplied text request directly. Do not call tools or inspect the workspace. | 直接回答提供的文本请求。不要调用工具，也不要检查工作区。 |
| P1 | `monocode-core/src/provider.rs:676` | Thinking… | 思考中… |
| P1 | `monocode-core/src/provider.rs:975` | Waiting for background tasks… | 正在等待后台任务… |
| P1 | `monocode-core/src/provider.rs:1031` | Allow file changes? | 允许文件更改？ |
| P1 | `monocode-core/src/provider.rs:1033` | Allow additional permissions? | 允许额外权限？ |
| P1 | `monocode-core/src/provider.rs:1035` | Allow this command? | 允许此命令？ |
| P1 | `monocode-core/src/provider.rs:1717` | provider-frame method={method} type={} status={} id={} output_bytes={} keys={:?} legacy={} | provider 帧 method={method} type={} status={} id={} output_bytes={} keys={:?} legacy={} |
| P1 | `monocode-core/src/provider/acp.rs:436` | Devin no longer offers the model "{model}"; using its current model. Pick another model to change it. | Devin 不再提供模型 "{model}"，已改用其当前模型。如需更改，请选择其他模型。 |
| P1 | `monocode-core/src/provider/acp.rs:669` | Allow file changes? | 允许文件更改？ |
| P1 | `monocode-core/src/provider/acp.rs:670` | Allow this command? | 允许此命令？ |
| P1 | `monocode-core/src/provider/devin.rs:218` | Fusion | 融合 |
| P1 | `monocode-core/src/provider/devin.rs:503` | Lead | 主代理 |
| P1 | `monocode-core/src/provider/devin.rs:525` | Sidekick | 副手 |
| P1 | `monocode-core/src/provider/follow_up.rs:65` | Ultrathink: | Ultrathink： |
| P1 | `monocode-core/src/provider/follow_up.rs:172` | Timed out waiting for the provider to accept this follow-up | 等待提供方接受此追问超时 |
| P1 | `monocode-core/src/provider/lifecycle.rs:15` | This MCP server requested a form or browser sign-in that MonoCode does not support yet. Complete it in the server's own interface. | 该 MCP 服务器请求了 MonoCode 暂不支持的表单或浏览器登录。请在服务器自己的界面中完成。 |
| P1 | `monocode-core/src/provider/lifecycle.rs:46` | Ultrathink: | Ultrathink： |
| P1 | `monocode-core/src/provider/limits.rs:25` | Claude Code reached its usage limit. Choose another available model or retry when the limit resets. | Claude Code 已达到使用上限。请选择其他可用模型，或等待限额重置后重试。 |
| P1 | `monocode-core/src/provider/opencode/client.rs:345` | OpenCode returned no session id | OpenCode 未返回会话 ID |
| P1 | `monocode-core/src/provider/opencode/events.rs:892` | OpenCode has a question | OpenCode 有一个问题 |
| P1 | `monocode-core/src/provider/pi.rs:352` | Provider command catalog returned no commands array | 提供方命令目录未返回 commands 数组 |
| P1 | `monocode-core/src/provider/pi.rs:650` | Retrying… | 正在重试… |
| P1 | `monocode-core/src/provider/pi.rs:692` | Extension error | 扩展错误 |
| P1 | `monocode-core/src/provider/pi.rs:738` | Advisor reviewed this turn | 顾问已审查本轮 |
| P1 | `monocode-core/src/provider/rewind.rs:98` | Pi did not expose the forked session | Pi 未暴露分支会话 |
| P1 | `monocode-core/src/provider/rewind.rs:152` | No user message to edit | 没有可编辑的用户消息 |
| P1 | `monocode-core/src/remote.rs:44` | Machine is no longer connected | 机器已断开连接 |
| P1 | `monocode-core/src/remote.rs:61` | Connection setup has expired | 连接设置已过期 |
| P1 | `monocode-core/src/remote.rs:95` | Remote connections are unavailable | 远程连接不可用 |
| P1 | `monocode-core/src/remote.rs:256` | Machine is unreachable. Check the host and SSH tunnel, then reconnect. | 无法连接到机器。请检查主机和 SSH 隧道，然后重新连接。 |
| P1 | `monocode-core/src/remote.rs:283` | Invalid host response | 主机响应无效 |
| P1 | `monocode-core/src/remote.rs:503` | Another SSH connection is being set up. Finish or cancel it first. | 另一个 SSH 连接正在设置中。请先完成或取消它。 |
| P1 | `monocode-core/src/remote.rs:517` | Updating MonoCode Host on the machine… | 正在更新此机器上的 MonoCode Host… |
| P1 | `monocode-core/src/remote.rs:535` | Reconnecting to the machine… | 正在重新连接到此机器… |
| P1 | `monocode-core/src/remote.rs:540` | Installing or starting MonoCode Host… | 正在安装或启动 MonoCode Host… |
| P1 | `monocode-core/src/remote.rs:556` | Pairing this desktop with the host… | 正在将此桌面与主机配对… |
| P1 | `monocode-core/src/remote.rs:591` | Opening the secure connection… | 正在打开安全连接… |
| P1 | `monocode-core/src/remote/protocol.rs:87` | Invalid session snapshot | 会话快照无效 |
| P1 | `monocode-core/src/remote/ssh.rs:36` | Enter an SSH hostname or alias, such as user@my-mac-mini, and a valid port. | 请输入 SSH 主机名或别名（例如 user@my-mac-mini）以及有效端口。 |
| P1 | `monocode-core/src/remote/ssh.rs:73` | Connecting to SSH and setting up MonoCode Host… | 正在连接 SSH 并设置 MonoCode Host… |
| P1 | `monocode-core/src/remote/ssh.rs:102` | Connected | 已连接 |
| P1 | `monocode-core/src/remote/ssh.rs:266` | Checking the remote machine… | 正在检查远程设备… |
| P1 | `monocode-core/src/remote/ssh.rs:652` | MonoCode desktop | MonoCode 桌面端 |
| P1 | `monocode-core/src/response.rs:205` | it was stopped | 它已被停止 |
| P1 | `monocode-core/src/response.rs:206` | the app quit or restarted while it was running | 应用在其运行期间退出或重启 |
| P1 | `monocode-core/src/response.rs:220` | it was stopped | 它已被停止 |
| P1 | `monocode-core/src/response.rs:221` | it was interrupted during a tool call | 它在工具调用期间被中断 |
| P1 | `monocode-core/src/response.rs:229` | (no written reply on its latest turn) | （最新一轮没有文字回复） |
| P1 | `monocode-core/src/response.rs:245` | [the start of this message was cut; open the session to read it in full] | [消息开头已被截断；请打开会话查看完整内容] |
| P1 | `monocode-core/src/response.rs:298` | Review that work: what is wrong, what is missing, and what you would have done differently. Fix anything you agree is broken or incomplete. If you would leave it, say so and stop. Do not redo the task from scratch unless the work is actually wrong. Read the listed files before changing anything. | 审查这项工作：哪里有问题、缺了什么，以及你会怎样做得不同。修复你认为有错误或不完整的部分。如果你会保留现状，请说明并停止。除非工作确实有误，否则不要从头重做任务。修改任何内容前，请先阅读列出的文件。 |
| P1 | `monocode-core/src/response.rs:299` | (no user message on this turn) | （本轮没有用户消息） |
| P1 | `monocode-core/src/response.rs:300` | (no written summary — inspect the files) | （没有文字摘要，请检查文件） |
| P1 | `monocode-core/src/scm.rs:422` | gh returned no pull request URL | gh 未返回拉取请求 URL |
| P1 | `monocode-core/src/store/app_access.rs:52` | The session created by this request was removed | 此请求创建的会话已被移除 |
| P1 | `monocode-core/src/store/edit.rs:167` | Clear queued messages and saved drafts before editing the last message | 编辑上一条消息前，请清除排队消息和已保存草稿 |
| P1 | `monocode-core/src/store/edit.rs:184` | Provider session changed; cancel the edit and reopen this conversation | 提供方会话已变更，请取消编辑并重新打开此会话 |
| P1 | `monocode-core/src/store/remote.rs:64` | Machine is no longer connected. Reconnect in Settings → Connections. | 设备已断开连接。请在设置 → 连接中重新连接。 |
| P1 | `monocode-core/src/store/remote.rs:276` | New {} session | 新建 {} 会话 |
| P1 | `monocode-core/src/store/remote.rs:350` | Remote session | 远程会话 |
| P1 | `monocode-core/src/store/remote_legacy.rs:278` | SELECT title,provider,cwd,provider_id,updated_at,0,archived,pinned,work_item FROM native_sessions WHERE id=?1 AND cwd >= 'remote://' AND cwd < 'remote:/0' | SELECT title,provider,cwd,provider_id,updated_at,0,archived,pinned,work_item FROM native_sessions WHERE id=?1 AND cwd >= 'remote://' AND cwd < 'remote:/0' |
| P1 | `monocode-core/src/store/shared/blocks.rs:441` | Transcript changed; refusing to overwrite a different conversation revision | 转录内容已变更，拒绝覆盖其他会话版本 |
| P1 | `monocode-core/src/store/shared/blocks.rs:501` | Card references changed; the original conversation was preserved | 卡片引用已变更，已保留原会话 |
| P1 | `monocode-core/src/store/shared/edit.rs:34` | Clear queued messages and saved drafts before editing the last message | 编辑上一条消息前，请清除排队消息和已保存草稿 |
| P1 | `monocode-core/src/store/shared/edit.rs:126` | Codex user-turn boundaries are unavailable; history was preserved | Codex 用户轮次边界不可用；历史记录已保留 |
| P1 | `monocode-core/src/tool.rs:77` | Tasks | 任务 |
| P1 | `monocode-core/src/tool.rs:78` | Agent | 代理 |
| P1 | `monocode-core/src/tool/presentation.rs:284` | Run | 运行 |
| P1 | `monocode-core/src/tool/presentation.rs:808` | Find | 查找 |
| P1 | `monocode-core/src/tool/tasks.rs:64` | Complete | 已完成 |
| P1 | `monocode-core/src/tool/tasks.rs:279` | Subagent | 子代理 |
| P1 | `monocode-core/src/usage.rs:36` | Resets now | 立即重置 |
| P1 | `monocode-core/src/usage/opencode.rs:37` | OpenCode Go not connected | OpenCode Go 未连接 |
| P1 | `monocode-core/src/usage/opencode.rs:81` | No OpenCode Go subscription | 没有 OpenCode Go 订阅 |
| P1 | `monocode-core/src/usage/opencode.rs:85` | OpenCode Go sign-in expired | OpenCode Go 登录已过期 |
| P1 | `monocode-core/src/visual.rs:237` | Visual execution exceeded its 60 ms time budget | 视觉内容执行超出 60 ms 时间限制 |
| P1 | `monocode-core/src/visual.rs:252` | Visual execution exceeded its 60 ms time budget | 视觉内容执行超出 60 ms 时间限制 |
| P1 | `monocode-core/src/visual/model.rs:25` | Visual id must contain 1–96 ASCII letters, digits, underscores or hyphens | Visual ID 必须包含 1–96 个 ASCII 字母、数字、下划线或连字符 |
| P1 | `monocode-core/src/visual_bridge.rs:311` | Visual id must be 1–96 ASCII letters, numbers, underscores, or hyphens | 视觉内容 ID 必须为 1–96 个 ASCII 字母、数字、下划线或连字符 |
| P1 | `monocode-core/src/visual_bridge.rs:391` | Visual publication is still in progress; retry the same request id | 视觉内容发布仍在进行中；请使用相同的请求 ID 重试 |
| P1 | `monocode-core/src/visual_bridge.rs:772` | source must be a JavaScript string | source 必须是 JavaScript 字符串 |
| P1 | `monocode-gpui/src/arcade.rs:324` | esc · release | esc · 松开 |
| P1 | `monocode-gpui/src/editor_syntax.rs:570` | Unexpected end of file | 文件意外结束 |
| P1 | `monocode-gpui/src/editor_syntax.rs:572` | Unexpected end of line | 行意外结束 |
| P1 | `monocode-gpui/src/image_lightbox.rs:414` | Couldn’t load image | 无法加载图片 |
| P1 | `monocode-gpui/src/monos/cards.rs:152` | Needs input | 需要输入 |
| P1 | `monocode-gpui/src/monos/cards.rs:253` | Agent session | 代理会话 |
| P1 | `monocode-gpui/src/monos/dashboard.rs:376` | Contributions | 贡献 |
| P1 | `monocode-gpui/src/monos/dashboard.rs:376` | None | 无 |
| P1 | `monocode-gpui/src/monos/dashboard.rs:390` | Lines | 行数 |
| P1 | `monocode-gpui/src/monos/dashboard.rs:680` | in the last 6 months | 最近 6 个月 |
| P1 | `monocode-gpui/src/monos/dashboard.rs:883` | Nothing new yet today. | 今天暂无新内容。 |
| P1 | `monocode-gpui/src/monos/files.rs:78` | Who it is, and what it should always keep in mind | 它是谁，以及始终应记住的事项 |
| P1 | `monocode-gpui/src/monos/files.rs:103` | Loading… | 加载中… |
| P1 | `monocode-gpui/src/monos/filters.rs:98` | Reset filters | 重置筛选 |
| P1 | `monocode-gpui/src/monos/floating.rs:398` | Loading conversation… | 正在加载会话… |
| P1 | `monocode-gpui/src/monos/floating.rs:463` | Show here | 在此显示 |
| P1 | `monocode-gpui/src/monos/host.rs:187` | Request is still running; retry with the same request ID | 请求仍在运行；请使用相同的请求 ID 重试 |
| P1 | `monocode-gpui/src/monos/host.rs:598` | Document not found | 未找到文档 |
| P1 | `monocode-gpui/src/monos/memory_ui.rs:130` | Loading… | 加载中… |
| P1 | `monocode-gpui/src/monos/memory_ui.rs:141` | Nothing remembered yet | 尚无记忆内容 |
| P1 | `monocode-gpui/src/monos/memory_ui.rs:188` | Something it should remember | 它应当记住的内容 |
| P1 | `monocode-gpui/src/monos/panels.rs:292` | Working | 工作中 |
| P1 | `monocode-gpui/src/monos/panels.rs:293` | Needs approval | 需要批准 |
| P1 | `monocode-gpui/src/monos/panels.rs:299` | Unavailable | 不可用 |
| P1 | `monocode-gpui/src/monos/panels.rs:492` | Mono name | Mono 名称 |
| P1 | `monocode-gpui/src/monos/panels.rs:689` | Custom color | 自定义颜色 |
| P1 | `monocode-gpui/src/monos/panels.rs:1288` | Ask {} to hand work to a sub-agent on one of your projects, like a bug fix or a review, and it shows up here. | 让 {} 将工作交给你某个项目中的子代理，例如修复 bug 或审查，完成后会显示在这里。 |
| P1 | `monocode-gpui/src/monos/panels.rs:1754` | Settings | 设置 |
| P1 | `monocode-gpui/src/monos/panels.rs:1931` | General | 通用 |
| P1 | `monocode-gpui/src/monos/panels.rs:1965` | Permissions, {} | 权限，{} |
| P1 | `monocode-gpui/src/monos/panels.rs:1998` | Add project | 添加项目 |
| P1 | `monocode-gpui/src/monos/panels.rs:2003` | Group in a folder | 归入文件夹 |
| P1 | `monocode-gpui/src/monos/panels.rs:2003` | Sessions it starts go in a “{}” folder in your project sidebar. | 它启动的会话将放入项目侧栏中的“{}”文件夹。 |
| P1 | `monocode-gpui/src/monos/panels.rs:2026` | Reset | 重置 |
| P1 | `monocode-gpui/src/monos/panels.rs:2026` | Reset | 重置 |
| P1 | `monocode-gpui/src/monos/panels.rs:2280` | Same as {} | 与 {} 相同 |
| P1 | `monocode-gpui/src/monos/panels.rs:2295` | Same as {} | 与 {} 相同 |
| P1 | `monocode-gpui/src/monos/panels.rs:2296` | Model default | 模型默认值 |
| P1 | `monocode-gpui/src/monos/panels.rs:2358` | Same as {} | 与 {} 相同 |
| P1 | `monocode-gpui/src/monos/panels.rs:2401` | Same as {} | 与 {} 相同 |
| P1 | `monocode-gpui/src/monos/panels.rs:2403` | Model default | 模型默认值 |
| P1 | `monocode-gpui/src/monos/panels.rs:2517` | Open project… | 打开项目… |
| P1 | `monocode-gpui/src/monos/panels.rs:2556` | Add project | 添加项目 |
| P1 | `monocode-gpui/src/monos/scheduler.rs:350` | Ask {} to put recurring work on a schedule, like a morning digest or a weekly report. | 让 {} 将周期性工作安排为定时任务，例如晨间摘要或每周报告。 |
| P1 | `monocode-gpui/src/monos/scheduler.rs:371` | Starting… | 启动中… |
| P1 | `monocode-gpui/src/monos/scheduler.rs:375` | Paused · {} | 已暂停 · {} |
| P1 | `monocode-gpui/src/monos/scheduler.rs:572` | This habit is no longer available. | 此习惯已不可用。 |
| P1 | `monocode-gpui/src/monos/scheduler.rs:596` | Paused | 已暂停 |
| P1 | `monocode-gpui/src/monos/scheduler.rs:624` | Running now | 正在运行 |
| P1 | `monocode-gpui/src/monos/scheduler.rs:640` | It hasn't run yet. | 尚未运行。 |
| P1 | `monocode-gpui/src/monos/scheduler.rs:705` | Couldn't finish | 未能完成 |
| P1 | `monocode-gpui/src/monos/scheduler.rs:1394` | Habit timed out while waiting for work or an answer | 习惯在等待工作或回复时超时 |
| P1 | `monocode-gpui/src/monos/scheduler.rs:1439` | The app closed before this run finished | 应用在此次运行完成前已关闭 |
| P1 | `monocode-gpui/src/monos/scheduler.rs:1498` | Heartbeat | 心跳 |
| P1 | `monocode-gpui/src/monos/status.rs:98` | Quit MonoCode | 退出 MonoCode |
| P1 | `monocode-gpui/src/project_theme.rs:430` | Theme Colors | 主题颜色 |
| P1 | `monocode-gpui/src/terminal.rs:1374` | Terminal | 终端 |
| P1 | `monocode-gpui/src/visuals/charts.rs:944` | Value | 值 |

## 14. 总数与优先级

- 剩余 **1334** 处：**P0 469**，**P1 865**；另有 121 处已在 `feature/i18n`（合并后自动消化，其中应用菜单 67 处全部在内）。
- 建议顺序：① 合并 `feature/i18n`；② 清 P0：设置（含账号）→ 文档/变更 → 侧边栏剩余 → 输入框剩余 → 定时任务 → 笔记 → P0 错误提示；③ P1 视 1.0 范围再定，core 里的校验错误建议改为“错误码 + gpui 层翻译”，不要在 core 里直接写中文。
