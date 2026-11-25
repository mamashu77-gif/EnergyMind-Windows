use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};
use tokio::sync::oneshot;

const GUARDED_TOOLS: &[&str] = &[
    "files_apply_organize",
    "files_write_file",
    "files_edit_file",
    "office_create_excel",
    "office_create_word",
    "office_create_ppt",
    "mail_reply_draft",
    "lark_send_message",
    "lark_reply_message",
    "lark_docs_create",
    "lark_bitable_create_record",
    "lark_task_create",
    "schedule_create_task",
    "schedule_delete_task",
    "mcp_add_server",
    "mcp_remove_server",
    "sync_import_data",
    "skill_import",
    "skill_save",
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
    GUARDED_TOOLS.contains(&tool_name) || crate::dynamic_skills::find_tool(tool_name).is_some()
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

    {
        let mut state = get_state();
        if let Some(ref mut s) = *state {
            s.pending.insert(id.clone(), tx);
        }
    }

    app.emit("guard:request", &request).map_err(|e| e.to_string())?;

    match tokio::time::timeout(std::time::Duration::from_secs(300), rx).await {
        Ok(Ok(response)) => Ok(response),
        Ok(Err(_)) => Err("守卫通道已关闭".to_string()),
        Err(_) => {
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
