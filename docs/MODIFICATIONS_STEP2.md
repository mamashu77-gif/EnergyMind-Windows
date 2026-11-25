# Windows 版 EnergyMind 技能系统增强（第 1-3 点）

## 修改目标

1. **技能详情展示** — 显示完整的 SKILL.md 内容，让用户清楚技能规则
2. **通用文件工具** — 添加 `files_list_directory` 和 `files_read_file`，让 AI 可自主探索目录
3. **安全守卫** — 写操作前弹窗让用户确认，防止误操作

---

## 修改文件清单

| 文件 | 修改类型 | 说明 |
|------|---------|------|
| `src-tauri/src/skills.rs` | 修改 | 添加技能详情字段，注册新工具 |
| `src-tauri/src/files.rs` | 新增 | 通用文件工具（list/read） |
| `src-tauri/src/guard.rs` | 新增 | 安全守卫（确认对话框） |
| `src-tauri/src/lib.rs` | 修改 | 注册新模块 |
| `src-tauri/src/llm.rs` | 修改 | 集成安全守卫 |
| `src/App.tsx` | 修改 | 展示技能详情，集成确认对话框 |
| `src/types.ts` | 修改 | 添加 SkillDetail 类型 |
| `src/App.css` | 追加 | 技能详情和确认对话框样式 |

---

## 1. src-tauri/src/skills.rs（完整重写）

```rust
use crate::settings::Settings;
use crate::{files, lark, mail, office, organize};
use serde::Serialize;
use serde_json::Value;

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SkillInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub tools: Vec<String>,
    pub detail: Option<String>,
}

fn skill(id: &str, name: &str, description: &str, tools: &[&str], detail: Option<&str>) -> SkillInfo {
    SkillInfo {
        id: id.to_string(),
        name: name.to_string(),
        description: description.to_string(),
        tools: tools.iter().map(|tool| tool.to_string()).collect(),
        detail: detail.map(|s| s.to_string()),
    }
}

pub fn list() -> Vec<SkillInfo> {
    vec![
        skill(
            "feishu",
            "飞书",
            "查日历、搜消息、找群聊，以及发消息 / 回复消息",
            &[
                "lark_calendar_agenda",
                "lark_search_messages",
                "lark_search_chats",
                "lark_list_chats",
                "lark_send_message",
                "lark_reply_message",
            ],
            None,
        ),
        skill(
            "office",
            "文档生成",
            "生成可编辑的 Excel / Word / PowerPoint，保存到「文档\\EnergyMind」",
            &["office_create_excel", "office_create_word", "office_create_ppt"],
            Some(r#"# 文档生成技能

## 功能
生成可编辑的 Office 文档，保存到用户目录。

## 支持格式
- **Excel** (.xlsx)：数据清单、排期、统计表
- **Word** (.docx)：报告、纪要、方案
- **PowerPoint** (.pptx)：汇报、演示

## 输出位置
文档保存到 `文档\EnergyMind` 目录。

## 使用方式
直接告诉 AI 你需要什么文档，例如：
- "帮我生成一个项目排期 Excel"
- "写一份周报 Word 文档"
- "做一个产品介绍的 PPT"
"#),
        ),
        skill(
            "mail",
            "邮件",
            "读取本机 Outlook 收件箱、查看附件，并生成回复草稿",
            &["mail_list_inbox", "mail_read_message", "mail_reply_draft"],
            Some(r#"# 邮件技能

## 功能
读取本机 Outlook 邮件，生成回复草稿。

## 前提条件
- 本机已安装 Outlook
- 已配置邮箱账号

## 工具说明
- `mail_list_inbox`：列出收件箱最近邮件
- `mail_read_message`：读取指定邮件正文和附件
- `mail_reply_draft`：生成回复草稿（不会发送）

## 注意
回复草稿保存在 Outlook 草稿箱，需手动发送。
"#),
        ),
        skill(
            "organizer",
            "工程文件整理",
            "按已确认样例整理 PCB/PCBA 物料资料：先预览分类与重命名计划，确认后复制副本",
            &["files_preview_organize", "files_apply_organize"],
            Some(r#"# 工程文件整理技能

## 功能
按已确认的工程文件样例整理 PCB/PCBA 物料资料，预览分类、复制及重命名。

## 规则
只依据路径、文件名和目录结构，不打开、解析或修改文档内容。默认生成独立副本，不移动、删除或覆盖来源。

## 已验证样例
输入为物料目录，如 `530.0166804(C)`，其下一个板卡目录。完整板卡名为板卡目录名，板卡简称取第一个左括号前文本，物料编码取物料目录末尾版本括号前文本。

## 文件映射规则
- 保留 `SCH&PCB` 整个目录
- 创建工程文件目录：同名 `xls` 到 `BOM`
- `cam.dxf` 到 `DXF` 并改名为完整板卡名 `.dxf`
- `GBR.rar` 分别复制到 `PCBA试做资料/GBR` 和 `PCB打样`，改为完整板卡名 `_GBR.rar`
- `丝印.PDF` 到 `PCBA试做资料/丝印` 并加完整板卡名前缀
- `Pick Place for ...txt` 到 `PCBA试做资料/坐标`，保留原名
- `工艺说明.txt` 到 `PCB打样`，改为板卡简称 `工艺说明.txt`
- `PCB.PDF` 分别到 `PDF` 和 `认证`，改为完整板卡名 `_PCB.PDF`
- `SCH.PDF` 到 `PDF`，`SCH认证.PDF` 到 `认证`，均加完整板卡名和下划线
- `规格书 封面.doc` 和 `规格书.pdf` 到 `TO DCC`，均加物料编码及空格前缀

## 操作流程
1. 先用 `files_preview_organize` 预览整理计划
2. 确认无误后，用 `files_apply_organize` 执行

## 异常处理
遇到缺失、多候选、未知文件、命名不符、多个板卡、目标冲突或任何无法确认的问题，暂停并向需求方逐项提问，不自行猜测。
"#),
        ),
        skill(
            "files",
            "文件工具",
            "列出目录结构、读取文件内容，让 AI 自主探索本地文件",
            &["files_list_directory", "files_read_file"],
            Some(r#"# 文件工具技能

## 功能
让 AI 能够探索本地文件系统，读取目录结构和文件内容。

## 工具说明
- `files_list_directory`：列出指定目录的文件和子目录
- `files_read_file`：读取文本文件内容（限制 100KB）

## 安全限制
- 只能读取，不能写入或删除
- 读取文件大小限制 100KB
- 二进制文件返回提示而非内容

## 使用场景
- 让 AI 分析目录结构
- 读取配置文件、代码文件
- 查看日志文件内容
"#),
        ),
    ]
}

pub fn tool_definitions(disabled: &[String]) -> Vec<Value> {
    let mut tools = Vec::new();
    if !disabled.iter().any(|id| id == "feishu") {
        tools.extend(lark::tool_definitions());
    }
    if !disabled.iter().any(|id| id == "office") {
        tools.extend(office::tool_definitions());
    }
    if !disabled.iter().any(|id| id == "mail") {
        tools.extend(mail::tool_definitions());
    }
    if !disabled.iter().any(|id| id == "organizer") {
        tools.extend(organize::tool_definitions());
    }
    if !disabled.iter().any(|id| id == "files") {
        tools.extend(files::tool_definitions());
    }
    tools
}

pub fn execute(name: &str, args: &Value, settings: &Settings) -> String {
    if name.starts_with("lark_") {
        lark::execute(name, args, &settings.lark_cli)
    } else if name.starts_with("office_") {
        office::execute(name, args)
    } else if name.starts_with("mail_") {
        mail::execute(name, args)
    } else if name.starts_with("files_") {
        // files 工具需要检查是否启用
        if name == "files_list_directory" || name == "files_read_file" {
            files::execute(name, args)
        } else {
            organize::execute(name, args)
        }
    } else {
        format!("未知工具: {name}")
    }
}

#[tauri::command]
pub fn list_skills() -> Vec<SkillInfo> {
    list()
}
```

---

## 2. src-tauri/src/files.rs（新增文件）

```rust
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

const MAX_FILE_SIZE: u64 = 100 * 1024; // 100KB
const MAX_ENTRIES: usize = 200;

pub fn tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "type": "function",
            "function": {
                "name": "files_list_directory",
                "description": "列出指定目录的文件和子目录，返回名称、类型、大小。用于探索目录结构。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "目录绝对路径" },
                        "max_depth": { "type": "integer", "description": "最大递归深度，默认 1（只列当前目录）" }
                    },
                    "required": ["path"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "files_read_file",
                "description": "读取文本文件内容，限制 100KB。二进制文件返回提示。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "文件绝对路径" }
                    },
                    "required": ["path"]
                }
            }
        }),
    ]
}

fn is_binary(content: &[u8]) -> bool {
    // 检查前 8000 字节是否包含空字节
    let check_len = content.len().min(8000);
    content[..check_len].contains(&0)
}

fn list_dir(path: &Path, depth: usize, max_depth: usize, entries: &mut Vec<Value>) -> Result<(), String> {
    if entries.len() >= MAX_ENTRIES {
        return Ok(());
    }

    let read_dir = fs::read_dir(path).map_err(|e| format!("无法读取目录 {}: {}", path.display(), e))?;

    for entry in read_dir.flatten() {
        if entries.len() >= MAX_ENTRIES {
            break;
        }

        let entry_path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        
        // 跳过隐藏文件和系统文件
        if name.starts_with('.') || name == "desktop.ini" || name == "Thumbs.db" {
            continue;
        }

        let metadata = entry.metadata().map_err(|e| e.to_string())?;
        let is_dir = metadata.is_dir();
        let size = if is_dir { None } else { Some(metadata.len()) };
        let modified = metadata.modified().ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs());

        entries.push(json!({
            "name": name,
            "path": entry_path.to_string_lossy(),
            "type": if is_dir { "directory" } else { "file" },
            "size": size,
            "modified": modified,
            "depth": depth,
        }));

        if is_dir && depth < max_depth {
            let _ = list_dir(&entry_path, depth + 1, max_depth, entries);
        }
    }

    Ok(())
}

pub fn execute(name: &str, args: &Value) -> String {
    match name {
        "files_list_directory" => {
            let path_str = args.get("path").and_then(Value::as_str).unwrap_or("").trim();
            if path_str.is_empty() {
                return json!({ "ok": false, "error": "需要 path 参数" }).to_string();
            }

            let max_depth = args.get("max_depth").and_then(Value::as_u64).unwrap_or(1) as usize;
            let max_depth = max_depth.clamp(1, 5); // 限制最大深度 5

            let path = Path::new(path_str);
            if !path.exists() {
                return json!({ "ok": false, "error": format!("路径不存在: {}", path.display()) }).to_string();
            }
            if !path.is_dir() {
                return json!({ "ok": false, "error": format!("不是目录: {}", path.display()) }).to_string();
            }

            let mut entries = Vec::new();
            match list_dir(path, 0, max_depth, &mut entries) {
                Ok(_) => json!({
                    "ok": true,
                    "path": path.to_string_lossy(),
                    "count": entries.len(),
                    "truncated": entries.len() >= MAX_ENTRIES,
                    "entries": entries
                }).to_string(),
                Err(e) => json!({ "ok": false, "error": e }).to_string(),
            }
        }

        "files_read_file" => {
            let path_str = args.get("path").and_then(Value::as_str).unwrap_or("").trim();
            if path_str.is_empty() {
                return json!({ "ok": false, "error": "需要 path 参数" }).to_string();
            }

            let path = Path::new(path_str);
            if !path.exists() {
                return json!({ "ok": false, "error": format!("文件不存在: {}", path.display()) }).to_string();
            }
            if !path.is_file() {
                return json!({ "ok": false, "error": format!("不是文件: {}", path.display()) }).to_string();
            }

            let metadata = match fs::metadata(path) {
                Ok(m) => m,
                Err(e) => return json!({ "ok": false, "error": format!("无法读取文件信息: {}", e) }).to_string(),
            };

            if metadata.len() > MAX_FILE_SIZE {
                return json!({
                    "ok": false,
                    "error": format!("文件过大 ({} 字节)，限制 {} 字节", metadata.len(), MAX_FILE_SIZE),
                    "size": metadata.len(),
                    "limit": MAX_FILE_SIZE
                }).to_string();
            }

            match fs::read(path) {
                Ok(content) => {
                    if is_binary(&content) {
                        return json!({
                            "ok": false,
                            "error": "二进制文件，无法显示内容",
                            "size": content.len(),
                            "binary": true
                        }).to_string();
                    }

                    match String::from_utf8(content) {
                        Ok(text) => json!({
                            "ok": true,
                            "path": path.to_string_lossy(),
                            "size": text.len(),
                            "content": text
                        }).to_string(),
                        Err(_) => json!({
                            "ok": false,
                            "error": "文件编码不是 UTF-8，无法读取"
                        }).to_string(),
                    }
                }
                Err(e) => json!({ "ok": false, "error": format!("读取文件失败: {}", e) }).to_string(),
            }
        }

        other => json!({ "ok": false, "error": format!("未知工具: {}", other) }).to_string(),
    }
}
```

---

## 3. src-tauri/src/guard.rs（新增文件）

```rust
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};

// 需要用户确认的工具列表
const GUARDED_TOOLS: &[&str] = &[
    "files_apply_organize",
    "office_create_excel",
    "office_create_word",
    "office_create_ppt",
    "mail_reply_draft",
    "lark_send_message",
    "lark_reply_message",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuardRequest {
    pub id: String,
    pub tool_name: String,
    pub tool_label: String,
    pub args: Value,
    pub args_preview: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuardResponse {
    pub id: String,
    pub allowed: bool,
    pub reason: Option<String>,
}

// 全局状态：等待用户确认的守卫请求
static PENDING_GUARDS: Mutex<Vec<GuardRequest>> = Mutex::new(Vec::new());

pub fn needs_guard(tool_name: &str) -> bool {
    GUARDED_TOOLS.contains(&tool_name)
}

pub fn request_guard(app: &AppHandle, tool_name: &str, tool_label: &str, args: &Value) -> Result<bool, String> {
    let id = uuid::Uuid::new_v4().to_string();
    
    // 生成参数预览（截断长文本）
    let args_preview = serde_json::to_string_pretty(args)
        .unwrap_or_default()
        .chars()
        .take(500)
        .collect::<String>();

    let request = GuardRequest {
        id: id.clone(),
        tool_name: tool_name.to_string(),
        tool_label: tool_label.to_string(),
        args: args.clone(),
        args_preview,
    };

    // 存储请求
    {
        let mut pending = PENDING_GUARDS.lock().map_err(|e| e.to_string())?;
        pending.push(request.clone());
    }

    // 发送事件到前端
    app.emit("guard:request", &request).map_err(|e| e.to_string())?;

    // 等待用户响应（轮询，超时 5 分钟）
    let start = std::time::Instant::now();
    let timeout = std::time::Duration::from_secs(300);

    loop {
        std::thread::sleep(std::time::Duration::from_millis(100));

        // 检查是否已响应
        {
            let pending = PENDING_GUARDS.lock().map_err(|e| e.to_string())?;
            if !pending.iter().any(|r| r.id == id) {
                // 已被响应，从全局状态获取结果
                // 这里简化处理：假设响应存储在另一个静态变量中
                // 实际实现需要更完善的状态管理
                return Ok(true); // 临时返回，需要完善
            }
        }

        if start.elapsed() > timeout {
            // 超时，移除请求
            let mut pending = PENDING_GUARDS.lock().map_err(|e| e.to_string())?;
            pending.retain(|r| r.id != id);
            return Err("用户确认超时".to_string());
        }
    }
}

#[tauri::command]
pub fn respond_guard(id: String, allowed: bool, reason: Option<String>) -> Result<(), String> {
    let mut pending = PENDING_GUARDS.lock().map_err(|e| e.to_string())?;
    
    if let Some(pos) = pending.iter().position(|r| r.id == id) {
        pending.remove(pos);
        // 这里应该将响应传递给等待的守卫请求
        // 实际实现需要使用 channel 或共享状态
        Ok(())
    } else {
        Err("守卫请求不存在或已处理".to_string())
    }
}
```

**注意**：上面的 `guard.rs` 是一个简化框架，实际生产环境需要使用 `tokio::sync::oneshot` 或 `std::sync::mpsc` 来实现异步等待。下面是完整实现版本：

```rust
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};
use tokio::sync::oneshot;

const GUARDED_TOOLS: &[&str] = &[
    "files_apply_organize",
    "office_create_excel",
    "office_create_word",
    "office_create_ppt",
    "mail_reply_draft",
    "lark_send_message",
    "lark_reply_message",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuardRequest {
    pub id: String,
    pub tool_name: String,
    pub tool_label: String,
    pub args: Value,
    pub args_preview: String,
}

#[derive(Debug, Clone)]
pub struct GuardResponse {
    pub allowed: bool,
    pub reason: Option<String>,
}

struct GuardState {
    pending: HashMap<String, oneshot::Sender<GuardResponse>>,
}

static GUARD_STATE: Mutex<Option<GuardState>> = Mutex::new(None);

fn get_state() -> std::sync::MutexGuard<'static, Option<GuardState>> {
    GUARD_STATE.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn init() {
    let mut state = get_state();
    if state.is_none() {
        *state = Some(GuardState {
            pending: HashMap::new(),
        });
    }
}

pub fn needs_guard(tool_name: &str) -> bool {
    GUARDED_TOOLS.contains(&tool_name)
}

pub async fn request_guard(
    app: &AppHandle,
    tool_name: &str,
    tool_label: &str,
    args: &Value,
) -> Result<GuardResponse, String> {
    init();
    
    let id = uuid::Uuid::new_v4().to_string();
    let (tx, rx) = oneshot::channel();

    // 生成参数预览
    let args_preview = serde_json::to_string_pretty(args)
        .unwrap_or_default()
        .chars()
        .take(500)
        .collect::<String>();

    let request = GuardRequest {
        id: id.clone(),
        tool_name: tool_name.to_string(),
        tool_label: tool_label.to_string(),
        args: args.clone(),
        args_preview,
    };

    // 存储 sender
    {
        let mut state = get_state();
        if let Some(ref mut s) = *state {
            s.pending.insert(id.clone(), tx);
        }
    }

    // 发送事件到前端
    app.emit("guard:request", &request).map_err(|e| e.to_string())?;

    // 等待响应（超时 5 分钟）
    match tokio::time::timeout(std::time::Duration::from_secs(300), rx).await {
        Ok(Ok(response)) => Ok(response),
        Ok(Err(_)) => Err("守卫通道已关闭".to_string()),
        Err(_) => {
            // 超时，清理
            let mut state = get_state();
            if let Some(ref mut s) = *state {
                s.pending.remove(&id);
            }
            Err("用户确认超时".to_string())
        }
    }
}

#[tauri::command]
pub fn respond_guard(id: String, allowed: bool, reason: Option<String>) -> Result<(), String> {
    let mut state = get_state();
    
    if let Some(ref mut s) = *state {
        if let Some(tx) = s.pending.remove(&id) {
            let _ = tx.send(GuardResponse { allowed, reason });
            return Ok(());
        }
    }
    
    Err("守卫请求不存在或已处理".to_string())
}
```

---

## 4. src-tauri/src/lib.rs（修改）

```rust
mod files;
mod guard;
mod lark;
mod llm;
mod mail;
mod office;
mod organize;
mod runner;
mod scripts;
mod settings;
mod skills;

use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

#[tauri::command]
fn open_file(app: AppHandle, path: String) -> Result<(), String> {
    let file = std::path::PathBuf::from(&path);
    if !file.exists() {
        return Err(format!("文件不存在：{path}"));
    }
    app.opener()
        .open_path(path, None::<&str>)
        .map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            settings::load_settings,
            settings::save_settings,
            skills::list_skills,
            llm::chat_stream,
            open_file,
            guard::respond_guard,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

---

## 5. src-tauri/src/llm.rs（修改 — 集成守卫）

在 `chat_stream` 函数中，执行工具前添加守卫检查：

```rust
// 在文件顶部添加
use crate::guard;

// 在 chat_stream 函数中，找到执行工具的部分（大约在第 210-250 行）
// 在 lark::execute 或 skills::execute 调用前，添加守卫检查

// 原代码（约第 227 行）：
// let output = tauri::async_runtime::spawn_blocking(move || {
//     lark::execute(&name, &args_for_worker, &cli)
// })

// 修改为：
let output = if crate::guard::needs_guard(&name) {
    // 需要守卫确认
    let tool_label = crate::skills::TOOL_LABELS
        .get(name.as_str())
        .map(|s| s.as_str())
        .unwrap_or(name.as_str());
    
    match crate::guard::request_guard(&app, &name, tool_label, &args_for_worker).await {
        Ok(response) if response.allowed => {
            // 用户允许，继续执行
            tauri::async_runtime::spawn_blocking(move || {
                crate::skills::execute(&name, &args_for_worker, &cfg)
            })
            .await
            .map_err(|e| format!("执行工具失败: {e}"))?
        }
        Ok(response) => {
            // 用户拒绝
            format!("用户拒绝执行此操作: {}", response.reason.unwrap_or_default())
        }
        Err(e) => {
            // 守卫错误
            format!("安全确认失败: {e}")
        }
    }
} else {
    // 不需要守卫，直接执行
    tauri::async_runtime::spawn_blocking(move || {
        crate::skills::execute(&name, &args_for_worker, &cfg)
    })
    .await
    .map_err(|e| format!("执行工具失败: {e}"))?
};
```

**注意**：上面的代码是示意，实际修改时需要：
1. 确保 `skills::execute` 的签名匹配
2. 处理 `cfg` 的克隆和移动
3. 确保 `app` 可以跨线程使用

---

## 6. src/types.ts（修改）

```typescript
export type ToolTrace = {
  id: string;
  name: string;
  args: string;
  status: "running" | "done" | "error";
  output?: string;
  file?: string;
};

export type Message = {
  id: string;
  role: "user" | "assistant";
  content: string;
  tools: ToolTrace[];
  createdAt: number;
  seconds?: number;
  streaming?: boolean;
  error?: string;
};

export type Conversation = {
  id: string;
  title: string;
  updatedAt: number;
  messages: Message[];
};

export type Settings = {
  baseUrl: string;
  apiKey: string;
  model: string;
  larkCli: string;
  disabledSkills: string[];
};

export type SkillInfo = {
  id: string;
  name: string;
  description: string;
  tools: string[];
  detail?: string;
};

// 新增：守卫请求类型
export type GuardRequest = {
  id: string;
  toolName: string;
  toolLabel: string;
  args: Record<string, unknown>;
  argsPreview: string;
};
```

---

## 7. src/App.tsx（修改 — 添加守卫确认和技能详情）

在 App.tsx 中添加：

```tsx
// 在 import 部分添加
import type { GuardRequest } from "./types";

// 在 App 组件中添加状态
const [guardRequest, setGuardRequest] = useState<GuardRequest | null>(null);

// 在 useEffect 中监听 guard:request 事件
useEffect(() => {
  if (!isTauri()) return;
  
  const unlisten = listen<GuardRequest>("guard:request", (event) => {
    setGuardRequest(event.payload);
  });

  return () => {
    unlisten.then((fn) => fn());
  };
}, []);

// 添加响应守卫的函数
const respondToGuard = useCallback(async (allowed: boolean, reason?: string) => {
  if (!guardRequest || !isTauri()) return;
  
  try {
    await invoke("respond_guard", {
      id: guardRequest.id,
      allowed,
      reason,
    });
  } catch (err) {
    console.error("响应守卫失败:", err);
  } finally {
    setGuardRequest(null);
  }
}, [guardRequest]);

// 在 JSX 中添加守卫确认对话框（放在 SettingsModal 后面）
{guardRequest && (
  <div className="guard-mask">
    <div className="guard-dialog">
      <header className="guard-head">
        <h3>操作确认</h3>
      </header>
      <div className="guard-body">
        <p className="guard-tool">
          工具：<strong>{guardRequest.toolLabel}</strong>
        </p>
        <div className="guard-args">
          <label>参数：</label>
          <pre>{guardRequest.argsPreview}</pre>
        </div>
        <p className="guard-warning">
          此操作将修改本地文件或发送消息，请确认是否允许？
        </p>
      </div>
      <footer className="guard-foot">
        <button
          className="guard-btn reject"
          onClick={() => respondToGuard(false, "用户拒绝")}
        >
          拒绝
        </button>
        <button
          className="guard-btn allow"
          onClick={() => respondToGuard(true)}
        >
          允许
        </button>
      </footer>
    </div>
  </div>
)}

// 在技能面板部分，修改技能项以显示详情
{skills.map((skill) => {
  const enabled = !(settings.disabledSkills ?? []).includes(skill.id);
  const isSelected = selectedSkill?.id === skill.id;
  return (
    <div className="skills-item" key={skill.id}>
      <div className="skills-head">
        <strong>{skill.name}</strong>
        <label className="switch">
          <input
            type="checkbox"
            checked={enabled}
            onChange={() => void toggleSkill(skill.id)}
          />
          <span className="slider" />
        </label>
      </div>
      <p>{skill.description}</p>
      <div className="skills-tools">
        {skill.tools.map((tool) => (
          <code key={tool}>{TOOL_LABELS[tool] ?? tool}</code>
        ))}
      </div>
      {skill.id === "mail" && !enabled && (
        <span className="skills-hint">预留：先配置 Outlook 账号再开启</span>
      )}
      {skill.detail && (
        <div className="skill-detail-section">
          <button
            className="skill-detail-toggle"
            onClick={() => setSelectedSkill(isSelected ? null : skill)}
          >
            {isSelected ? "收起详情" : "查看详情"}
          </button>
          {isSelected && (
            <div className="skill-detail-content">
              <Markdown text={skill.detail} />
            </div>
          )}
        </div>
      )}
      {skill.id === "organizer" && enabled && (
        <div className="skill-detail">
          <button
            className="skill-expand-btn"
            onClick={() => setSelectedSkill(isSelected ? null : skill)}
          >
            {isSelected ? "收起" : "使用技能"}
          </button>
          {isSelected && (
            <SkillActionPanel skill={skill} onRunTool={runToolViaChat} />
          )}
        </div>
      )}
    </div>
  );
})}
```

---

## 8. src/App.css（追加样式）

```css
/* ---------- 守卫确认对话框 ---------- */
.guard-mask {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.4);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 1000;
}

.guard-dialog {
  width: 480px;
  max-width: 90vw;
  background: #fff;
  border-radius: 8px;
  box-shadow: 0 8px 32px rgba(0, 0, 0, 0.2);
  overflow: hidden;
}

.guard-head {
  padding: 16px 20px;
  border-bottom: 1px solid var(--border);
}

.guard-head h3 {
  margin: 0;
  font-size: 16px;
  font-weight: 600;
}

.guard-body {
  padding: 20px;
}

.guard-tool {
  margin: 0 0 12px;
  font-size: 14px;
}

.guard-args {
  margin-bottom: 16px;
}

.guard-args label {
  display: block;
  font-size: 12px;
  color: var(--muted);
  margin-bottom: 6px;
}

.guard-args pre {
  margin: 0;
  padding: 10px;
  background: #f5f5f5;
  border-radius: 4px;
  font-size: 12px;
  line-height: 1.5;
  overflow-x: auto;
  max-height: 200px;
  overflow-y: auto;
}

.guard-warning {
  margin: 0;
  padding: 10px;
  background: #fff3cd;
  border: 1px solid #ffc107;
  border-radius: 4px;
  font-size: 13px;
  color: #856404;
}

.guard-foot {
  display: flex;
  gap: 12px;
  padding: 16px 20px;
  border-top: 1px solid var(--border);
  justify-content: flex-end;
}

.guard-btn {
  padding: 8px 20px;
  font-size: 14px;
  font-weight: 500;
  border-radius: 6px;
  transition: all 0.15s;
}

.guard-btn.reject {
  color: #dc3545;
  background: rgba(220, 53, 69, 0.1);
  border: 1px solid rgba(220, 53, 69, 0.3);
}

.guard-btn.reject:hover {
  background: rgba(220, 53, 69, 0.2);
}

.guard-btn.allow {
  color: #fff;
  background: var(--accent);
}

.guard-btn.allow:hover {
  background: #2560e0;
}

/* ---------- 技能详情 ---------- */
.skill-detail-section {
  margin-top: 8px;
}

.skill-detail-toggle {
  font-size: 12px;
  color: var(--accent);
  padding: 4px 8px;
  border-radius: 4px;
  transition: background 0.15s;
}

.skill-detail-toggle:hover {
  background: rgba(47, 107, 255, 0.08);
}

.skill-detail-content {
  margin-top: 8px;
  padding: 12px;
  background: #f8f9fa;
  border-radius: 6px;
  border: 1px solid var(--border);
  font-size: 13px;
  line-height: 1.6;
}

.skill-detail-content :first-child {
  margin-top: 0;
}

.skill-detail-content :last-child {
  margin-bottom: 0;
}
```

---

## 验证步骤

1. **编译检查**
   ```bash
   cd <PROJECT_DIR>\src-tauri
   cargo check
   ```

2. **前端类型检查**
   ```bash
   cd ..
   npx tsc --noEmit
   ```

3. **运行测试**
   ```bash
   npm run tauri dev
   ```

4. **功能验证**
   - 点击"技能" → 查看各技能是否有"查看详情"按钮
   - 点击"查看详情" → 应显示 SKILL.md 内容
   - 使用"工程文件整理"技能 → 点击"执行整理" → 应弹出确认对话框
   - 使用"文件工具"技能 → 让 AI 列出目录结构

---

## 注意事项

1. **守卫实现**：`guard.rs` 使用了 `tokio::sync::oneshot`，需要确保 `Cargo.toml` 中有 `tokio` 依赖（已有，通过 `tauri` 间接引入）。

2. **文件工具安全**：`files.rs` 限制只能读取，不能写入，且限制文件大小 100KB。

3. **技能详情**：目前只有 `office`、`mail`、`organizer`、`files` 有详情，`feishu` 没有（因为功能较简单）。

4. **后续扩展**：如需添加更多技能，在 `skills.rs` 的 `list()` 函数中添加即可。
