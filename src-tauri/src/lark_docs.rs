use crate::lark;
use serde_json::{json, Value};

// 飞书高级功能：云文档、知识库、多维表格
// 这些功能通过 lark-cli 的扩展命令实现

pub fn tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "type": "function",
            "function": {
                "name": "lark_docs_list",
                "description": "列出飞书云空间（Drive）根目录或指定文件夹里的文件和文档。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "folder_token": { "type": "string", "description": "文件夹 token，可选，默认列出根目录" },
                        "page_size": { "type": "integer", "description": "返回条数，1-50，默认 20" }
                    }
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "lark_docs_read",
                "description": "读取飞书云文档内容，返回 Markdown 文本。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "doc_token": { "type": "string", "description": "文档 token" }
                    },
                    "required": ["doc_token"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "lark_docs_create",
                "description": "创建新的飞书云文档，正文使用 Markdown。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "title": { "type": "string", "description": "文档标题" },
                        "content": { "type": "string", "description": "文档正文（Markdown）" },
                        "folder_token": { "type": "string", "description": "目标文件夹 token，可选" }
                    },
                    "required": ["title"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "lark_wiki_search",
                "description": "搜索飞书云文档和知识库（Wiki）内容，返回标题、链接和 token。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "搜索关键词" },
                        "page_size": { "type": "integer", "description": "返回条数，1-50，默认 20" }
                    },
                    "required": ["query"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "lark_wiki_read",
                "description": "读取飞书知识库页面内容。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "node_token": { "type": "string", "description": "Wiki 节点 token" }
                    },
                    "required": ["node_token"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "lark_bitable_list",
                "description": "列出飞书多维表格（Bitable）记录。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "app_token": { "type": "string", "description": "多维表格 app token" },
                        "table_id": { "type": "string", "description": "数据表 ID" },
                        "page_size": { "type": "integer", "description": "返回条数，1-100，默认 20" }
                    },
                    "required": ["app_token", "table_id"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "lark_bitable_create_record",
                "description": "在飞书多维表格中创建新记录。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "app_token": { "type": "string", "description": "多维表格 app token" },
                        "table_id": { "type": "string", "description": "数据表 ID" },
                        "fields": { "type": "object", "description": "记录字段键值对" }
                    },
                    "required": ["app_token", "table_id", "fields"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "lark_task_create",
                "description": "创建飞书任务。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "summary": { "type": "string", "description": "任务标题" },
                        "description": { "type": "string", "description": "任务描述" },
                        "due_time": { "type": "string", "description": "截止时间，ISO 8601 格式" },
                        "assignee": { "type": "string", "description": "负责人 open_id（ou_ 开头），可选" }
                    },
                    "required": ["summary"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "lark_task_list",
                "description": "列出我的飞书任务（待办、已完成）。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "completed": { "type": "boolean", "description": "是否已完成，默认 false（待办）" },
                        "page_size": { "type": "integer", "description": "返回条数，1-50，默认 20" }
                    }
                }
            }
        }),
    ]
}

fn to_args(cmd: Vec<&str>) -> Vec<String> {
    cmd.into_iter().map(String::from).collect()
}

fn read_wiki_node(args: &Value, lark_cli: &str) -> String {
    let token = args
        .get("node_token")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    if token.is_empty() {
        return "缺少参数 node_token".to_string();
    }

    let node_args = to_args(vec![
        "wiki",
        "+node-get",
        "--format",
        "json",
        "--node-token",
        token,
    ]);
    let node_json = match lark::execute_cli_raw(&node_args, lark_cli) {
        Ok(out) => out,
        Err(err) => return err,
    };
    let value: Value = match serde_json::from_str(&node_json) {
        Ok(value) => value,
        Err(_) => return node_json,
    };
    let obj_type = value["data"]["obj_type"].as_str().unwrap_or("");
    let obj_token = value["data"]["obj_token"].as_str().unwrap_or("");
    if obj_token.is_empty() {
        return node_json;
    }
    if obj_type != "docx" && obj_type != "doc" {
        return format!("该 Wiki 节点类型为 {obj_type}，暂不支持读取正文。\n{node_json}");
    }

    let fetch_args = to_args(vec!["docs", "+fetch", "--doc-format", "markdown", "--doc", obj_token]);
    lark::execute_cli(&fetch_args, lark_cli)
}

pub fn execute(name: &str, args: &Value, lark_cli: &str) -> String {
    if name == "lark_wiki_read" {
        return read_wiki_node(args, lark_cli);
    }

    // 构建 lark-cli 命令参数
    let cli_args: Vec<String> = match name {
        "lark_docs_list" => {
            let mut cmd = to_args(vec!["drive", "files", "list", "--format", "json"]);
            if let Some(folder) = args
                .get("folder_token")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
            {
                cmd.push("--folder-token".into());
                cmd.push(folder.to_string());
            }
            if let Some(size) = args.get("page_size").and_then(Value::as_u64) {
                cmd.push("--page-size".into());
                cmd.push(size.clamp(1, 200).to_string());
            }
            cmd
        }
        "lark_docs_read" => {
            let token = args.get("doc_token").and_then(Value::as_str).unwrap_or("");
            to_args(vec!["docs", "+fetch", "--doc-format", "markdown", "--doc", token])
        }
        "lark_docs_create" => {
            let title = args.get("title").and_then(Value::as_str).unwrap_or("");
            let mut cmd = to_args(vec!["docs", "+create", "--title", title]);
            if let Some(content) = args
                .get("content")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
            {
                cmd.push("--doc-format".into());
                cmd.push("markdown".into());
                cmd.push("--content".into());
                cmd.push(content.to_string());
            }
            if let Some(folder) = args
                .get("folder_token")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
            {
                cmd.push("--parent-token".into());
                cmd.push(folder.to_string());
            }
            cmd
        }
        "lark_wiki_search" => {
            let query = args.get("query").and_then(Value::as_str).unwrap_or("");
            let mut cmd = to_args(vec!["docs", "+search", "--format", "json", "--query", query]);
            if let Some(size) = args.get("page_size").and_then(Value::as_u64) {
                cmd.push("--page-size".into());
                cmd.push(size.clamp(1, 20).to_string());
            }
            cmd
        }
        "lark_bitable_list" => {
            let app_token = args.get("app_token").and_then(Value::as_str).unwrap_or("");
            let table_id = args.get("table_id").and_then(Value::as_str).unwrap_or("");
            let mut cmd = to_args(vec![
                "base",
                "+record-list",
                "--format",
                "json",
                "--base-token",
                app_token,
                "--table-id",
                table_id,
            ]);
            if let Some(size) = args.get("page_size").and_then(Value::as_u64) {
                cmd.push("--limit".into());
                cmd.push(size.clamp(1, 200).to_string());
            }
            cmd
        }
        "lark_bitable_create_record" => {
            let app_token = args.get("app_token").and_then(Value::as_str).unwrap_or("");
            let table_id = args.get("table_id").and_then(Value::as_str).unwrap_or("");
            let Some(fields) = args.get("fields").filter(|value| value.is_object()) else {
                return "参数 fields 必须是 JSON 对象".to_string();
            };
            let payload = format!("{{\"create_records\":[{}]}}", fields);
            to_args(vec![
                "base",
                "+record-batch-create",
                "--format",
                "json",
                "--base-token",
                app_token,
                "--table-id",
                table_id,
                "--json",
                &payload,
            ])
        }
        "lark_task_create" => {
            let summary = args.get("summary").and_then(Value::as_str).unwrap_or("");
            let mut cmd = to_args(vec!["task", "+create", "--format", "json", "--summary", summary]);
            if let Some(desc) = args.get("description").and_then(Value::as_str) {
                cmd.push("--description".into());
                cmd.push(desc.to_string());
            }
            if let Some(due) = args.get("due_time").and_then(Value::as_str) {
                cmd.push("--due".into());
                cmd.push(due.to_string());
            }
            if let Some(assignee) = args
                .get("assignee")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
            {
                cmd.push("--assignee".into());
                cmd.push(assignee.to_string());
            }
            cmd
        }
        "lark_task_list" => {
            let completed = args.get("completed").and_then(Value::as_bool).unwrap_or(false);
            let mut cmd = to_args(vec!["task", "+get-my-tasks", "--format", "json"]);
            if completed {
                cmd.push("--complete".into());
            }
            if let Some(size) = args.get("page_size").and_then(Value::as_u64) {
                cmd.push("--page-limit".into());
                cmd.push(size.clamp(1, 40).to_string());
            }
            cmd
        }
        other => return format!("未知工具: {other}"),
    };

    // 调用 lark-cli
    lark::execute_cli(&cli_args, lark_cli)
}
