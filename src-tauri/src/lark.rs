use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MAX_OUTPUT_CHARS: usize = 8000;

pub fn tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "type": "function",
            "function": {
                "name": "lark_calendar_agenda",
                "description": "查看我飞书日历里的日程/会议。默认今天；可用 start/end 指定时间范围（ISO 8601，必须带时区偏移，如 2026-11-24T00:00:00+08:00）。回答“今天/明天有哪些会议”时必须先调用它。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "start": { "type": "string", "description": "开始时间，ISO 8601 带时区，例如 2026-11-24T00:00:00+08:00" },
                        "end": { "type": "string", "description": "结束时间，ISO 8601 带时区，例如 2026-11-25T00:00:00+08:00" }
                    }
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "lark_search_messages",
                "description": "在飞书聊天记录中按关键词检索消息，可按时间范围和会话类型过滤。用于查找某人说过什么、某项工作进展。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "搜索关键词" },
                        "start": { "type": "string", "description": "开始时间，ISO 8601 带时区" },
                        "end": { "type": "string", "description": "结束时间，ISO 8601 带时区" },
                        "chat_type": { "type": "string", "enum": ["group", "p2p"], "description": "会话类型：group 群聊 / p2p 单聊" },
                        "page_size": { "type": "integer", "description": "返回条数，1-50，默认 20" }
                    },
                    "required": ["query"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "lark_search_chats",
                "description": "按名称搜索我可见的飞书群聊，返回 chat_id 等基础信息。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "群名称关键词" }
                    },
                    "required": ["query"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "lark_list_chats",
                "description": "列出我所在的飞书群聊（最近活跃的在前）。",
                "parameters": { "type": "object", "properties": {} }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "lark_send_message",
                "description": "向飞书群聊发送一条文本消息。属于写操作：发送前先确认群聊和内容，chat_id 以 oc_ 开头（可先用 lark_search_chats 查到），未确认时先向用户确认。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "chat_id": { "type": "string", "description": "群 chat_id，oc_ 开头" },
                        "text": { "type": "string", "description": "消息正文" }
                    },
                    "required": ["chat_id", "text"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "lark_reply_message",
                "description": "回复某条飞书消息。message_id 以 om_ 开头，可通过 lark_search_messages 或聊天记录列表拿到。属于写操作，需用户确认内容。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "message_id": { "type": "string", "description": "被回复消息的 message_id，om_ 开头" },
                        "text": { "type": "string", "description": "回复正文" }
                    },
                    "required": ["message_id", "text"]
                }
            }
        }),
    ]
}

fn find_plugin_cli() -> Option<PathBuf> {
    let home = std::env::var("USERPROFILE").ok()?;
    let root = PathBuf::from(home)
        .join(".trae-cn")
        .join("plugins")
        .join("trae-remote-official")
        .join("lark");
    let mut best: Option<PathBuf> = None;
    for entry in std::fs::read_dir(root).ok()?.flatten() {
        let candidate = entry.path().join("bin").join("lark-cli.exe");
        if candidate.is_file() {
            let better = best
                .as_ref()
                .map(|b| candidate.to_string_lossy() > b.to_string_lossy())
                .unwrap_or(true);
            if better {
                best = Some(candidate);
            }
        }
    }
    best
}

#[cfg(windows)]
fn which(cmd: &str) -> Option<PathBuf> {
    let out = Command::new("where").arg(cmd).output().ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| line.strip_prefix(r"\\?\").unwrap_or(line))
        .map(PathBuf::from)
        .find(|path| path.is_file())
}

fn log(line: &str) {
    use std::io::Write;
    let Some(appdata) = std::env::var("APPDATA").ok() else {
        return;
    };
    let dir = PathBuf::from(appdata).join("com.energymind.desktop");
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("lark.log"))
    {
        let _ = writeln!(file, "{line}");
    }
}

fn resolve_cli(cli: &str) -> PathBuf {
    if cli.contains('\\') || cli.contains('/') {
        log(&format!("[resolve] 使用配置路径: {cli}"));
        return PathBuf::from(cli);
    }
    #[cfg(windows)]
    {
        // 1. 插件自带原生 exe 最可靠；2. PATH 里的 .exe；3. .cmd/.bat；
        // 绝不要使用 npm 生成的无扩展名 bash shim（会 os error 193）
        if let Some(path) = find_plugin_cli() {
            log(&format!("[resolve] 命中插件 exe: {}", path.display()));
            return path;
        }
        if let Some(path) = which(&format!("{cli}.exe")) {
            log(&format!("[resolve] 命中 PATH exe: {}", path.display()));
            return path;
        }
        for ext in [".cmd", ".bat"] {
            if let Some(path) = which(&format!("{cli}{ext}")) {
                log(&format!("[resolve] 命中脚本: {}", path.display()));
                return path;
            }
        }
        log("[resolve] 未找到原生可执行文件，回退裸名");
    }
    find_plugin_cli().unwrap_or_else(|| PathBuf::from(cli))
}

fn str_arg(args: &Value, key: &str) -> Option<String> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn truncate(text: String) -> String {
    if text.chars().count() <= MAX_OUTPUT_CHARS {
        return text;
    }
    let head: String = text.chars().take(MAX_OUTPUT_CHARS).collect();
    format!("{head}\n...(输出过长已截断)")
}

fn build_args(name: &str, args: &Value) -> Result<Vec<String>, String> {
    let mut cmd: Vec<String> = match name {
        "lark_calendar_agenda" => vec!["calendar", "+agenda", "--format", "json"],
        "lark_search_messages" => vec![
            "im",
            "+messages-search",
            "--format",
            "json",
            "--no-reactions",
        ],
        "lark_search_chats" => vec!["im", "+chat-search", "--format", "json"],
        "lark_list_chats" => vec!["im", "+chat-list", "--format", "json"],
        "lark_send_message" => vec!["im", "+messages-send", "--format", "json"],
        "lark_reply_message" => vec!["im", "+messages-reply", "--format", "json"],
        other => return Err(format!("未知工具: {other}")),
    }
    .into_iter()
    .map(str::to_string)
    .collect();

    match name {
        "lark_calendar_agenda" => {
            if let Some(start) = str_arg(args, "start") {
                cmd.push("--start".into());
                cmd.push(start);
            }
            if let Some(end) = str_arg(args, "end") {
                cmd.push("--end".into());
                cmd.push(end);
            }
        }
        "lark_search_messages" => {
            let query = str_arg(args, "query").ok_or("缺少参数 query")?;
            cmd.push("--query".into());
            cmd.push(query);
            if let Some(start) = str_arg(args, "start") {
                cmd.push("--start".into());
                cmd.push(start);
            }
            if let Some(end) = str_arg(args, "end") {
                cmd.push("--end".into());
                cmd.push(end);
            }
            if let Some(chat_type) = str_arg(args, "chat_type") {
                cmd.push("--chat-type".into());
                cmd.push(chat_type);
            }
            if let Some(size) = args.get("page_size").and_then(Value::as_u64) {
                cmd.push("--page-size".into());
                cmd.push(size.clamp(1, 50).to_string());
            }
        }
        "lark_search_chats" => {
            let query = str_arg(args, "query").ok_or("缺少参数 query")?;
            cmd.push("--query".into());
            cmd.push(query);
        }
        "lark_send_message" => {
            let chat_id = str_arg(args, "chat_id").ok_or("缺少参数 chat_id")?;
            let text = str_arg(args, "text").ok_or("缺少参数 text")?;
            cmd.push("--chat-id".into());
            cmd.push(chat_id);
            cmd.push("--text".into());
            cmd.push(text);
        }
        "lark_reply_message" => {
            let message_id = str_arg(args, "message_id").ok_or("缺少参数 message_id")?;
            let text = str_arg(args, "text").ok_or("缺少参数 text")?;
            cmd.push("--message-id".into());
            cmd.push(message_id);
            cmd.push("--text".into());
            cmd.push(text);
        }
        _ => {}
    }
    Ok(cmd)
}

pub fn execute(name: &str, args: &Value, lark_cli: &str) -> String {
    let cli = resolve_cli(lark_cli);
    let cli_args = match build_args(name, args) {
        Ok(v) => v,
        Err(e) => return format!("工具参数错误: {e}"),
    };

    let mut command = Command::new(&cli);
    command.args(&cli_args);
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);

    log(&format!(
        "[exec] {name} {} -> {}",
        cli_args.join(" "),
        cli.display()
    ));

    match command.output() {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            log(&format!(
                "[exec] 退出码 {:?} stdout={} stderr={}",
                out.status.code(),
                stdout.chars().take(300).collect::<String>(),
                stderr.chars().take(300).collect::<String>()
            ));
            if out.status.success() && !stdout.is_empty() {
                truncate(stdout)
            } else {
                let detail = if stderr.is_empty() { stdout } else { stderr };
                format!(
                    "lark-cli 执行失败（退出码 {:?}）：{}",
                    out.status.code(),
                    truncate(detail)
                )
            }
        }
        Err(e) => {
            log(&format!("[exec] 启动失败 {}: {e}", cli.display()));
            format!("无法启动 lark-cli（{}）：{e}", cli.display())
        }
    }
}

/// 执行 lark-cli 命令，成功返回 stdout，失败返回错误详情
pub fn execute_cli_raw(args: &[String], lark_cli: &str) -> Result<String, String> {
    let cli = resolve_cli(lark_cli);

    log(&format!(
        "[exec] lark-cli {} -> {}",
        args.join(" "),
        cli.display()
    ));

    let mut command = Command::new(&cli);
    command.args(args);
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);

    match command.output() {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            log(&format!(
                "[exec] 退出码 {:?} stdout={} stderr={}",
                out.status.code(),
                stdout.chars().take(300).collect::<String>(),
                stderr.chars().take(300).collect::<String>()
            ));
            if out.status.success() && !stdout.is_empty() {
                Ok(truncate(stdout))
            } else {
                let detail = if stderr.is_empty() { stdout } else { stderr };
                Err(format!(
                    "lark-cli 执行失败（退出码 {:?}）：{}",
                    out.status.code(),
                    truncate(detail)
                ))
            }
        }
        Err(e) => {
            log(&format!("[exec] 启动失败 {}: {e}", cli.display()));
            Err(format!("无法启动 lark-cli（{}）：{e}", cli.display()))
        }
    }
}

/// 执行 lark-cli 命令（供 lark_docs 模块调用）
pub fn execute_cli(args: &[String], lark_cli: &str) -> String {
    match execute_cli_raw(args, lark_cli) {
        Ok(out) => out,
        Err(e) => e,
    }
}
