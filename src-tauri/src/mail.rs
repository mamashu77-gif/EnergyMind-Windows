use crate::runner;
use crate::scripts::MAIL_PS1;
use serde_json::{json, Value};
use std::path::PathBuf;

const SCRIPT: &str = MAIL_PS1;

pub fn tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "type": "function",
            "function": {
                "name": "mail_list_inbox",
                "description": "列出本机 Outlook 收件箱最近的邮件（按收到时间倒序），返回 index 供后续读取或回信使用。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "limit": { "type": "integer", "description": "返回条数，1-50，默认 10" }
                    }
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "mail_read_message",
                "description": "读取收件箱中某封邮件的正文和附件列表，index 来自 mail_list_inbox。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "index": { "type": "integer", "description": "mail_list_inbox 返回的 index" }
                    },
                    "required": ["index"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "mail_reply_draft",
                "description": "针对某封邮件在 Outlook 草稿箱生成回复草稿（不会发送）。必须由用户明确要求回信时才调用。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "index": { "type": "integer", "description": "mail_list_inbox 返回的 index" },
                        "body": { "type": "string", "description": "回复正文（纯文本），会放在原邮件引用之前" }
                    },
                    "required": ["index", "body"]
                }
            }
        }),
    ]
}

pub fn execute(name: &str, args: &Value) -> String {
    let op = match name {
        "mail_list_inbox" => "list",
        "mail_read_message" => "read",
        "mail_reply_draft" => "reply_draft",
        other => return format!("未知工具: {other}"),
    };

    let powershell = runner::find_exe("powershell.exe")
        .unwrap_or_else(|| PathBuf::from("C:\\Windows\\System32\\WindowsPowerShell\\v1.0\\powershell.exe"));

    let payload = json!({
        "op": op,
        "args": args,
    });

    let text = runner::run_script(
        &powershell,
        &[
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ],
        ["-Request", "-Response"],
        "mail_tool.ps1",
        SCRIPT,
        &payload,
    );

    let trimmed = text.trim();
    if serde_json::from_str::<Value>(trimmed).is_ok() {
        trimmed.to_string()
    } else {
        json!({ "ok": false, "error": trimmed }).to_string()
    }
}
