# EnergyMind (Windows)

一个跑在 Windows 桌面上的 AI 工作助手，前端 React 19 + TypeScript，桌面壳与本地能力层使用 Tauri 2 + Rust。

## 下载

- [Windows 0.1.6 安装包、完整发布包与使用指南](https://github.com/mamashu77-gif/EnergyMind-Windows/releases/tag/v0.1.6)
- [0.1.2 使用说明：功能、API Key、飞书、技能](docs/ENERGYMIND_使用说明.md)
- [Gitee 仓库](https://gitee.com/mashu77/energy-mind)

## 品牌图标

桌面图标以 `E` 为主体：玉石绿代表新能源与稳定，琥珀弧代表日出、增长和能量，青色节点代表 AI 连接与协作。图标做了 16/24/32/48/64/128/256 px 多尺寸适配，保证在 Windows 桌面和任务栏中仍然清晰。

图标源文件位于 `public/energymind.svg`，Windows 图标资源由 `scripts/generate_app_icons.py` 生成到 `src-tauri/icons/`。

## 功能

- 多轮对话：对接任意 OpenAI 兼容接口，支持流式输出与 Markdown 渲染
- 工具调用可视化：展示每次工具调用的参数、结果与耗时
- 写操作确认：改文件、发消息等敏感操作先弹窗确认
- 技能面板：内置 / 本地 / 团队技能，支持启用、排序、版本历史与回滚
- 飞书扫码登录：在设置里点一下按钮、用手机飞书 App 扫码即可，不用打开终端
- 会话管理：会话与设置保存在本机，不上传

内置技能（Rust 侧实现）：

| 技能 | 说明 |
|---|---|
| 飞书日历 / 消息 / 群聊 | 读取日程、搜索与发送消息 |
| 飞书云文档 / 知识库 / 多维表格 | 文档与表格读写 |
| Office 文档 | 生成 Excel / Word / PowerPoint |
| 文件工具 | 列目录、读文件、工程文件整理 |
| 邮件 | 读取 Outlook 收件箱、生成回信草稿 |
| 数据分析 | 统计、图表、波形对比 |
| 定时任务 | 基于 Windows 计划任务 |
| 预算控制 | 限制工具调用次数与时间 |
| 动态技能 | 从 `~/.EnergyMind/skills` 加载自定义技能 |
| 图片理解 | 发送图片给视觉模型分析 |
| MCP | 接入 Model Context Protocol 服务器 |
| 云同步 | 基于 OneDrive 的数据同步 |

## 技能系统

技能是「可复用的工作流程」：一个目录加一个 `SKILL.md`（YAML frontmatter + 步骤 Markdown），可选 `references/` 放模板、`scripts/` 放脚本，兼容 Agent Skills 的目录约定。

### 保存为技能

在对话里直接说：

> 把刚才的投诉处理流程保存为技能，核对报告模板和处理步骤

模型会调用 `skill_save` 生成草稿：名称、描述、触发词、可执行步骤、报告模板、需要的工具。应用弹窗让你确认后，写入本机技能目录并立即生效。

### 使用与版本

- 系统提示词只注入技能索引（名称、描述、触发词）；需要执行时模型调用 `skill_read` 读取完整步骤和模板，避免把全部技能塞进上下文。
- 每次保存自动递增 patch 版本（`1.0.0` → `1.0.1`），旧版本保留在 `.history/<version>/`，最多保留 5 个。
- 技能页展示来源和版本，可查看历史并一键恢复。
- 本地技能目录：`%USERPROFILE%\.EnergyMind\skills\<id>\`
- 团队技能目录：`%USERPROFILE%\.EnergyMind\skills\team\<id>\`（预留为只读同步区）

### 工程文件整理

- 技能面板只显示一个 `organizer`；实际实现来自 `%USERPROFILE%\.EnergyMind\skills\engineering-file-organizer` 完整包（`SKILL.md`、`rules/`、`scripts/`、`tests/`）。
- `organizer` 与 `engineering-file-organizer` 两个 id 都会读取同一份技能说明和版本历史，不再分别展示。
- 旧的独立 `organizer` 副本可归档到 `%USERPROFILE%\.EnergyMind\skills-backup\`，不要重新放回 `skills\` 目录。
- 资料缺失不阻断输出：现有资料照常分类复制；缺哪个文件就写在离它最近的目录名上，例如 `工程文件\PCBA试做资料\坐标 (缺坐标文件)`；直接上级只写缺资料的子目录名，例如 `PCBA试做资料 (缺坐标、丝印)`；顶层 `工程文件` 不加标注；整组缺失时仍生成带标注的空目录。执行后对话里会列出 `missing` 与 `annotated_folders`。
- 应用未安装技能包时，会回退到 `organize.rs` 内嵌的脚本与规则表，两者与技能包保持同源。

### 安全约定

- `skill_save` 和脚本类工具执行前都需要用户确认。
- 团队技能默认不自动执行脚本，启用前请核对来源。

## 技术栈

- 前端：React 19、TypeScript、Vite 8、`@tauri-apps/api`
- 桌面端：Tauri 2、Rust 2024 edition
- 关键依赖：`reqwest`、`serde`、`tokio`、`uuid`、`base64`、`dirs`

## 目录结构

```text
.
├─ src/                 # React 前端
│  ├─ App.tsx           # 主界面与会话逻辑
│  ├─ SettingsModal.tsx # 设置弹窗
│  ├─ markdown.tsx      # Markdown 渲染
│  ├─ storage.ts        # 本地会话存储
│  └─ types.ts          # 前端类型
├─ src-tauri/
│  ├─ src/              # Rust 能力层（见下）
│  ├─ capabilities/     # Tauri 权限声明
│  ├─ icons/            # 应用图标
│  ├─ Cargo.toml
│  └─ tauri.conf.json
├─ public/
├─ index.html
└─ package.json
```

Rust 模块：

| 模块 | 职责 |
|---|---|
| `settings.rs` | 配置读写、模型列表 |
| `llm.rs` | 流式对话与工具调用编排 |
| `skills.rs` | 技能注册表 |
| `files.rs` | 目录列举、文件读取 |
| `guard.rs` | 写操作确认 |
| `lark*.rs` | 飞书日历、消息、文档、OAuth |
| `office.rs` | Excel / Word / PPT 生成 |
| `organize.rs` | 工程文件整理 |
| `charts.rs` | 统计与图表 |
| `schedule.rs` | Windows 计划任务 |
| `budget.rs` | 调用预算控制 |
| `dynamic_skills.rs` | 动态技能加载 |
| `vision.rs` | 图片理解 |
| `mcp.rs` | MCP 服务器接入 |
| `sync.rs` | OneDrive 同步 |
| `mail.rs` | Outlook 邮件 |
| `scripts.rs` | PowerShell 脚本 |
| `runner.rs` | 外部命令执行 |

## 开发

前置条件：Node.js 18+、Rust stable、MSVC 生成工具、WebView2 Runtime。

```bash
npm install
npm run tauri dev     # 开发模式
npm run build         # 只构建前端
npm run tauri build   # 打包安装程序
```

## 安装与使用

- 面向非技术同事的安装与使用指南：[docs/WINDOWS_USER_GUIDE.md](docs/WINDOWS_USER_GUIDE.md)
- 生成可打印的 Word 指南：`python scripts/build_windows_guide.py docs/WINDOWS_USER_GUIDE.md release/EnergyMind-Windows-使用指南.docx`
- 发布包目录：`release/`（安装包、免安装版、完整 ZIP、SHA256、技能包）

## 配置

首次启动后打开「设置」，填写：

- Base URL：OpenAI 兼容接口地址，结尾不需要 `/chat/completions`
- API Key：仅保存在本机应用配置目录
- 模型：从网关动态拉取，也可手动填写

仓库中的默认地址与模型名均为占位值，请替换成你自己的服务。

## 说明

- 会话、设置、日志均保存在本机，不随仓库分发
- `src-tauri/target`、`node_modules`、`dist` 等构建产物未纳入版本控制
