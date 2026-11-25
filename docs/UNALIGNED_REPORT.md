# Windows 版复检报告（第 2 版 · 基于最新代码）

> 复检时间：2026-11-24（**第 3 版**，以当前工作区代码实测为准）
> 复检方式：`cargo check` + `npx tsc --noEmit` + 全链路静态审计（命令↔invoke、事件↔listen、工具名↔execute、guard 名单、权限、样式、编码）
> 结论：**Rust 已能编译（0 error），前端类型检查通过；但“能编译 ≠ 能跑通”：前端主样式表丢失，文件写/编辑、动态技能、MCP、云同步、视觉、定时任务等链路仍未接通。**

---

## 0. 构建检查（第 3 版实测）

| 检查 | 命令 | 结果 |
|---|---|---|
| Rust 编译 | `cargo check` | **通过，0 error** |
| 前端类型 | `npx tsc --noEmit` | 通过 |
| 前端产物路径 | `vite.config.ts` `outDir=dist`；`tauri.conf.json:10` `frontendDist=../dist`（= `dist`） | 两者一致；目录当前不存在，但 `beforeBuildCommand`（`npm run build`）会先生成，`tauri build` 正常。`energy-mind/dist` 是旧配置残留，可删 |
| 图标 | `bundle.icon` 引用的 5 个文件 | 全部存在 |

第 2 版列出的 E1–E7（`reqwest blocking`、`LazyLock`、`dirs` 依赖、`Serialize`、`paths mut`、`frontendDist`）均已修复。

**验收**：`cargo check` 0 error；`npm run tauri build` 能产出安装包。

---

## 1. 复检状态总表

| ID | 问题 | 上一版 | 最新状态 | 最新证据 |
|---|---|---|---|---|
| P0-0 | 编译失败 | — | **已修复**（第 3 版实测 0 error） | 见第 0 节 |
| P0-9 | 前端主样式表丢失 | — | **新增（第 3 版）** | `App.css` 仅 52 行；86 个类名中 71 个无样式 |
| P0-1 | 文件写/编辑路由错 | 未修复 | **未修复** | `skills.rs:357-362`、`organize.rs:89-94` |
| P0-2 | 动态技能未接线 | 未修复 | **未修复** | `skills.rs:368-371`、`skills.rs:338-365`、`dynamic_skills.rs:180` |
| P0-3 | MCP 启动不加载 / 覆盖丢配置 | 未修复 | **部分改动但未修复**（新增了 `init()` 与配置文件，仍无人调用） | `lib.rs:36-50`、`mcp.rs:88-105`、`mcp.rs:138-181` |
| P0-4 | 同步目录口径错 / 会话未实现 | 未修复 | **部分改动但未修复**（新增 OneDrive 探测，目录仍是 `%APPDATA%\EnergyMind`） | `sync.rs:184-196`、`sync.rs:200-203`、`settings.rs:58-64` |
| P0-5 | 定时任务列表必失败 | 未修复 | **未修复** | `schedule.rs:88`、`schedule.rs:128-138` |
| P0-6 | 预算超限产生非法消息序列 | 未修复 | **未修复** | `llm.rs:257-269` |
| P0-7 | 预算会话泄漏 | 未修复 | **未修复** | `llm.rs:202-212`、`llm.rs:340-343` |
| P0-8 | 图片分析未真正调用视觉模型 | 未修复 | **未修复** | `vision.rs:132-142` |
| P1-1 | 附件按钮空壳 | 未修复 | **未修复** | `App.tsx:894-896` |
| P1-2 | 无停止生成 | 未修复 | **未修复** | `lib.rs:40-48` |
| P1-3 | 无会话删除/重命名/导出 | 未修复 | **未修复** | `App.tsx` 侧栏无对应操作 |
| P1-4 | 多轮上下文丢工具结果 | 未修复 | **未修复** | `App.tsx:579-581` |
| P1-5 | `mcp_call_tool` 无确认 | 未修复 | **未修复** | `guard.rs:8-27` |
| P1-6 | MCP 协议不完整 | 未修复 | **未修复** | `mcp.rs:327-329`（OAuth 未实现、无 initialize） |
| P2-1 | Markdown 图表只支持柱状 | 未修复 | **未修复** | `markdown.tsx` Chart 组件 |
| P2-2 | Python 依赖无检测/安装 | 未修复 | **未修复** | `charts.rs:18-21`、`scripts.rs:28-30/74-75/117-118` |
| P2-3 | 动态技能参数 schema 为空 | 未修复 | **未修复** | `dynamic_skills.rs:152-159` |
| P2-4 | MCP 配置缺字段导致整体解析失败 | 未修复 | **未修复** | `mcp.rs:107-116` |

> 说明：上一版报告里写的配置目录 `%APPDATA%\com.energymind.desktop` 已按 `tauri.conf.json:5` 更正，实际 identifier 是 `com.energymind.desktop`。

---

## 2. P0 详细（含最新行号与修法）

### P0-1 文件写入/编辑仍不可用
```rust
// skills.rs:357-362
} else if name.starts_with("files_") {
    if name == "files_list_directory" || name == "files_read_file" {
        files::execute(name, args)
    } else {
        organize::execute(name, args)   // write/edit 仍掉进这里
    }
}
```
`organize::execute` 只认 `files_preview_organize` / `files_apply_organize`（`organize.rs:89-94`），其余返回“未知工具”。
**修法**：`files_*` 全部交给 `files::execute`；`organize` 只保留自己的两个名字。
**验收**：写 `D:\temp\harness_test.txt` 成功、编辑成功、无“未知工具”。

### P0-2 动态技能仍未接线
- `list_skills()` 仍只返回静态 `list()`（`skills.rs:368-371`）；
- `list_with_dynamic()`（`skills.rs:373-389`）无调用方；
- `execute()`（`skills.rs:338-365`）无动态兜底；
- `execute_dynamic_tool()`（`dynamic_skills.rs:180`）无调用方。
**修法**：`list_skills` 改调 `list_with_dynamic()`；启动时加载并缓存动态技能；`tool_definitions` 合并动态工具；`execute` 末尾兜底。
**验收**：`~/.harness/skills/demo` 重启后出现在面板，模型可调用 `demo_xxx`。

### P0-3 MCP：新增了 init，但没调用；仍会覆盖配置
```rust
// lib.rs:36-50  —— 没有 .setup(...)，全项目无 mcp::init() 调用
tauri::Builder::default()
    .plugin(tauri_plugin_opener::init())
    .plugin(tauri_plugin_dialog::init())
    .invoke_handler(tauri::generate_handler![...])
```
`mcp_add_server` 仍是“内存 map 全量写盘”（`mcp.rs:138-181`），启动不加载 → 内存为空 → 添加 B 时把 A 覆盖掉。
**修法**：`.setup(|_| { mcp::init(); Ok(()) })`；写盘前先合并磁盘现有配置；`McpServerConfig.enabled` 加 `#[serde(default)]`。
**验收**：A、B 两个服务器跨重启都在。

### P0-4 同步目录仍与设置不一致
```rust
// settings.rs:58-64  → %APPDATA%\com.energymind.desktop
let dir = app.path().app_config_dir()?;
...
// sync.rs:184-196  → %APPDATA%\EnergyMind  ❌
let settings_dir = dirs::config_dir().map(|d| d.join("EnergyMind"));
```
新增的 OneDrive 探测（`sync.rs:89-117`）可用，但设置源目录仍错；会话导出仍是占位：
```rust
// sync.rs:200-203
if include_conversations {
    exported.push("conversations (需要前端导出)");
}
```
**修法**：抽一个统一 `config_dir()`（`%APPDATA%\com.energymind.desktop`），settings / MCP / sync 共用；会话由前端传参，后端写 `conversations.json`。
**验收**：导出后 OneDrive 出现 `settings_backup.json` 且内容与真实设置一致；`conversations.json` 可导入还原。

### P0-5 定时任务列表仍必失败
创建：`let full_task_name = format!("Harness\\{}", task_name);`（`schedule.rs:88`）
查询：`run_schtasks(&["/Query", "/TN", "Harness", "/FO", "LIST"])`（`schedule.rs:128-138`）
`/TN` 是任务名不是文件夹名，实际任务叫 `Harness\xxx`。
**修法**：`/Query /FO LIST` 后按 `Harness\` 前缀过滤，或 `/TN "Harness\\*"`；解析不要 `split_whitespace().last()`。
**验收**：创建 2 个 → 列表返回 2 条 → 删除 1 条 → 剩 1 条。

### P0-6 预算超限仍拼出非法消息序列
```rust
// llm.rs:257-269
if let Err(e) = budget::check_budget(&sid) {
    let _ = app.emit("chat:tool_result", json!({ ..., "ok": false, "output": format!("预算超限: {}", e) }));
    continue;   // ❌ 只发前端事件，没有 messages.push({"role":"tool", ...})
}
```
assistant 的 `tool_calls` 已在 `llm.rs:234-238` 入栈，缺 tool 响应 → 下一轮 API 400。
**修法**：超限时也 push 一条 tool 消息，然后 `break` 并 cleanup。
**验收**：预算调到 1 次触发超限，无 400、流正常结束。

### P0-7 预算会话清理仍有遗漏
`calls.is_empty()` 的正常返回（`llm.rs:202-212`）和循环内 `?` 提前返回都不 cleanup，只有轮次耗尽才清理（`llm.rs:340-343`）。
**修法**：命令入口包一层内部函数，外层无条件 `cleanup_session(&sid)`。

### P0-8 图片“分析”仍只回 base64
```rust
// vision.rs:132-142
let base64_data = image_to_base64(&data);
json!({ "ok": true, "image_base64": base64_data, "prompt": prompt, ... })
```
文本模型无法解码 base64，等于没分析且浪费 token；`vision_compare_images` 同理。
**修法**：后端真正请求视觉模型（`content: [{type:"text"},{type:"image_url", image_url:{url:"data:image/png;base64,..."}}]`），返回文本结论；或前端直接以多模态消息发送。
**验收**：截图问“图里写了什么”，回答正确，日志有真实视觉请求。

---

## 3. 路径口径（请统一，避免再次对不上）

| 用途 | 当前代码 | 正确位置 |
|---|---|---|
| 应用设置 | `app_config_dir()`（`settings.rs:58`） | `%APPDATA%\com.energymind.desktop` |
| MCP 配置 | `dirs::config_dir()/EnergyMind`（`mcp.rs:90`） | 同上 |
| 云同步设置源 | `dirs::config_dir()/EnergyMind`（`sync.rs:184`） | 同上 |
| 动态技能 | `%USERPROFILE%\.EnergyMind\skills`（`dynamic_skills.rs`） | 可保留，但需在设置里可配 |
| 构建产物 | `dist`（`vite.config.ts` + `tauri.conf.json:10`） | 已一致，无需改 |

建议新增 `paths.rs` 统一出口，全部走 `app_config_dir()`，不要再各自 `dirs::`。

---

## 4. P1 复检（全部仍未修复）

- **P1-1 附件空壳**：`App.tsx:894-896` 无 `onClick`。
- **P1-2 无停止生成**：命令列表（`lib.rs:40-48`）无 cancel；`send()` 只能等 `chat_stream` 返回。
- **P1-3 会话管理缺失**：侧栏无删除/重命名/导出。
- **P1-4 多轮丢工具结果**：`App.tsx:579-581` 只发 `role/content`，`tool_calls` 与工具返回全部丢弃。
- **P1-5 MCP 远程写无确认**：`guard.rs:8-27` 无 `mcp_call_tool`。
- **P1-6 MCP 协议不完整**：无 `initialize` 握手 / `tools/list` / session / SSE；OAuth 直接返回“暂未实现”（`mcp.rs:327-329`）。

---

## 5. P2 复检（全部仍未修复）

- **P2-1** ```chart 只渲染柱状，`type` 被忽略（`markdown.tsx` Chart 组件）。
- **P2-2** 图表/Office/整理依赖本机 Python 及 `pandas`、`matplotlib`、`openpyxl`、`python-docx`、`python-pptx`，无检测/安装（`charts.rs:18-21`、`scripts.rs:28-30/74-75/117-118`）。
- **P2-3** 动态技能参数 schema 固定空对象（`dynamic_skills.rs:152-159`），脚本只接字符串参数。
- **P2-4** `McpServerConfig` 的 `enabled` 无 `#[serde(default)]`（`mcp.rs:107-116`），手工编辑缺字段会导致整个配置解析失败且静默忽略。

---

## 6. 修复顺序（必须按此顺序）

1. **P0-0 编译 + 打包**（E1–E7）——现在应用根本起不来。
2. **P0-3 → P0-4**（统一 `paths.rs` + MCP 启动加载 + 防覆盖）。
3. **P0-1**（文件路由，一行）。
4. **P0-2**（动态技能三处一起接）。
5. **P0-6 / P0-7**（预算消息序列 + 清理）。
6. **P0-8 + P1-1**（视觉链路 + 附件入口）。
7. **P0-5**（schtasks 查询）。
8. **P1-4**（工具上下文持久化）。
9. 其余 P1/P2。

---

## 7. ZCode 自测清单

**前置：`cargo check` 0 error、`npm run tauri build` 成功。**

- [ ] `files_write_file` 确认后文件真实生成
- [ ] `files_edit_file` 内容真实替换
- [ ] 重启后 `mcp_list_servers` 仍有已保存服务器
- [ ] 连续添加 A、B → 配置文件里 A、B 都在
- [ ] `~/.EnergyMind/skills/demo` 重启后出现在面板且可调用
- [ ] 保存设置 → `sync_export_data` → OneDrive 出现 `settings_backup.json`
- [ ] 导出结果含真实 `conversations.json`，可被 `sync_import_data` 还原
- [ ] `schedule_create_task` + `schedule_list_tasks` 能列出 `EnergyMind\demo`
- [ ] 预算设 1 次触发超限：无 400、流正常结束、无残留
- [ ] 截图问答回答正确（真实视觉请求）
- [ ] 附件按钮可选文件并随消息发送
- [ ] 长回答可“停止生成”
- [ ] 会话可删除、重命名、导出
- [ ] 第二轮追问能引用第一轮工具结果
- [ ] 调用 MCP 工具前有确认框
- [ ] 干净机器上技能面板给出依赖缺失提示

---

## 8. 备注

- P0-5、P1-6、P2-2 的对端行为需在运行态实测。
- 上一版报告中的 `%APPDATA%\com.energymind.desktop` 为笔误，已更正为 `com.energymind.desktop`。
- `frontendDist` 已与 `vite.config.ts` 的 `outDir` 对齐为 `dist`，不再是发布阻断项。

---

## 9. 第 3 版：全链路连通性检查（还没通的点）

> 判定口径：只有“前端触发 → 命令/事件 → 后端分发 → 工具实现 → 结果回前端”整条能走通才算“通”。

### 9.1 前端 ↔ 后端（命令 / 事件）：基本已通

| 链路 | 结论 |
|---|---|
| 7 个命令 ↔ `invoke` | 通：`load_settings`、`save_settings`、`get_available_models`（SettingsModal 已用）、`list_skills`、`chat_stream`、`open_file`、`respond_guard` |
| 7 个事件 ↔ `listen` | 通：`chat:delta/tool/tool_result/done`、`guard:request`、`budget:status/exceeded` |
| `chat:error` | **缺失**：后端不 emit、前端不 listen；流中错误只能以 invoke reject 出现，已输出内容与错误提示混在同一气泡 |
| capabilities | `dialog:default` 已声明，但前端从未 import `@tauri-apps/plugin-dialog`，选目录只能手输（权限冗余 + 体验缺口） |

### 9.2 前端功能断点

| # | 断点 | 证据 |
|---|---|---|
| F1 | **主样式表丢失（P0）**：`App.css` 只剩 guard/budget/skill-detail 共 52 行；App.tsx 使用的 86 个类名中 71 个无定义（app/titlebar/body/sidebar/brand/nav/conv-list/tool-chip/skill-action-panel/path-input-row…）→ 界面无布局无样式 | `src/App.css`、`src/App.tsx` |
| F2 | 附件按钮只有 `title`，无 `onClick`，点击无反应 | `App.tsx:894-896` |
| F3 | 无“停止生成”：Rust 无 cancel 命令，前端无按钮 | `lib.rs:36-50` |
| F4 | 多轮丢工具上下文：历史只回传 `role/content`，`tool_calls` 与工具结果被丢弃 | `App.tsx:579-581` |
| F5 | 会话无删除/重命名/导出；`sync_save_conversations` 需模型自带完整 data，前端从不调用 → 会话云同步是死链 | `sync.rs:255+`、侧栏 |
| F6 | 预算提示不重置：`budgetStatus` 只增不清，新会话仍显示“已超限” | `App.tsx` 预算事件 |
| F7 | 技能面板“预览/应用整理”= 发一条普通聊天让模型自己决定调工具；技能关闭或模型不选工具时按钮无效 | `App.tsx` `runToolViaChat` |
| F8 | `index.html` title 仍为 `Harness`、favicon `vite.svg`，产品名不一致 | `index.html` |

### 9.3 后端工具链断点

| # | 断点 | 证据 |
|---|---|---|
| B1 | `files_write_file` / `files_edit_file` 不可达：`skills.rs` 只把 list/read 交给 `files`，其余全丢给 `organize`；`organize` 只认 preview/apply | `skills.rs:357-362`、`organize.rs:89-94` |
| B2 | 动态技能全链未接：`list_skills` 不合并、`tool_definitions` 不合并、`execute` 无动态分支、`execute_dynamic_tool` 无调用方 | `skills.rs:338-371`、`dynamic_skills.rs:180` |
| B3 | MCP 启动不加载：`lib.rs` 无 `.setup()`，`mcp::init()` 无调用；保存为内存全量覆盖，重启丢配置；路径 `%APPDATA%\EnergyMind` 与真实设置目录不一致 | `lib.rs:36-50`、`mcp.rs:88-105/138-181` |
| B4 | `mcp_call_tool` 不在 guard 名单 → 第三方写操作无确认 | `guard.rs:8-27` |
| B5 | MCP 协议不完整：无 initialize/session/tools/list/SSE；OAuth 直接返回“暂未实现” | `mcp.rs:300+` |
| B6 | `vision_analyze_image`/`vision_compare_images` 不调视觉模型，只回 base64；base64 会整体进入工具消息 → token/内存暴涨 | `vision.rs:132-142` |
| B7 | `schedule_list_tasks` 用 `/Query /TN "EnergyMind"` 按“任务名”查，创建却在 `EnergyMind\` 文件夹 → 列表拿不到 | `schedule.rs:88/129` |
| B8 | sync 设置源读 `%APPDATA%\EnergyMind` ≠ 真实目录 → include_settings 永不导出；会话导出是占位字符串；`sync_set_folder` 不持久化，后续仍用默认目录 | `sync.rs:146-166/184/200-203` |
| B9 | 预算超限分支只 emit 结果后 `continue`，未把 tool 消息 push 回 messages（assistant.tool_calls 已入栈）→ 下一轮 API 400 | `llm.rs:257-269` |
| B10 | 正常结束直接 return，未清理预算会话（仅轮次耗尽才清） | `llm.rs:202-212` vs `341` |
| B11 | `sync_export_data`（写 OneDrive 文件）不在 guard，与 `mcp_add/remove` 的确认策略不一致 | `guard.rs:8-27` |

### 9.4 已经对上的（无需改）

- 工具名 ↔ `execute`：lark（含 `lark_list_chats`）、lark_docs（10 个）、office（3）、mail（3）、charts（2）、schedule、vision、mcp、sync、files 均有定义与分支。
- `chat:tool_result` 的 `file` 字段 ↔ 前端“打开文件”按钮。
- `runner.rs` 用 BOM + UTF-8 + JSON 文件交换，中文参数不乱码；lark 输出 12000 字符截断。
- 图标 5 个齐全；`beforeBuildCommand` 与 `outDir` 一致。

### 9.5 建议修复顺序（第 3 版）

1. F1 样式表（否则界面不可用）
2. B1 files 路由（写/编辑文件立刻可用）
3. B3 + B4 + B5 MCP（来不及就先隐藏 MCP 技能）
4. B2 动态技能
5. B8 同步路径与会话导出
6. B7 定时任务列表
7. B6 视觉
8. B9 + B10 预算
9. F2–F8 前端交互补齐
