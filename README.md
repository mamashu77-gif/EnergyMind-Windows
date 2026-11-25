# EnergyMind (Windows)

一个跑在 Windows 桌面上的 AI 工作助手，前端 React 19 + TypeScript，桌面壳与本地能力层使用 Tauri 2 + Rust。

## 功能

- 多轮对话：对接任意 OpenAI 兼容接口，支持流式输出与 Markdown 渲染
- 工具调用可视化：展示每次工具调用的参数、结果与耗时
- 写操作确认：改文件、发消息等敏感操作先弹窗确认
- 技能面板：按技能查看说明、启用/禁用、调整顺序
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

## 配置

首次启动后打开「设置」，填写：

- Base URL：OpenAI 兼容接口地址，结尾不需要 `/chat/completions`
- API Key：仅保存在本机应用配置目录
- 模型：从网关动态拉取，也可手动填写

仓库中的默认地址与模型名均为占位值，请替换成你自己的服务。

## 说明

- 会话、设置、日志均保存在本机，不随仓库分发
- `src-tauri/target`、`node_modules`、`dist` 等构建产物未纳入版本控制
