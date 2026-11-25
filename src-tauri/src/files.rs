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
        json!({
            "type": "function",
            "function": {
                "name": "files_write_file",
                "description": "写入文本文件内容。如果文件已存在会覆盖，不存在则创建。需要用户确认。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "文件绝对路径" },
                        "content": { "type": "string", "description": "要写入的文本内容" }
                    },
                    "required": ["path", "content"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "files_edit_file",
                "description": "编辑文本文件：查找并替换指定内容。需要用户确认。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "文件绝对路径" },
                        "find": { "type": "string", "description": "要查找的文本" },
                        "replace": { "type": "string", "description": "要替换成的文本" },
                        "replace_all": { "type": "boolean", "description": "是否替换所有匹配项，默认 false（只替换第一个）" }
                    },
                    "required": ["path", "find", "replace"]
                }
            }
        }),
    ]
}

fn is_binary(content: &[u8]) -> bool {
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
            let max_depth = max_depth.clamp(1, 5);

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

        "files_write_file" => {
            let path_str = args.get("path").and_then(Value::as_str).unwrap_or("").trim();
            let content = args.get("content").and_then(Value::as_str).unwrap_or("");
            
            if path_str.is_empty() {
                return json!({ "ok": false, "error": "需要 path 参数" }).to_string();
            }

            let path = Path::new(path_str);
            
            // 检查父目录是否存在
            if let Some(parent) = path.parent() {
                if !parent.exists() {
                    return json!({ "ok": false, "error": format!("父目录不存在: {}", parent.display()) }).to_string();
                }
            }

            // 检查文件是否已存在（用于提示）
            let exists = path.exists();
            let old_size = if exists {
                fs::metadata(path).ok().map(|m| m.len())
            } else {
                None
            };

            match fs::write(path, content) {
                Ok(_) => json!({
                    "ok": true,
                    "path": path.to_string_lossy(),
                    "size": content.len(),
                    "created": !exists,
                    "overwritten": exists,
                    "old_size": old_size,
                    "message": if exists { "文件已覆盖" } else { "文件已创建" }
                }).to_string(),
                Err(e) => json!({ "ok": false, "error": format!("写入文件失败: {}", e) }).to_string(),
            }
        }

        "files_edit_file" => {
            let path_str = args.get("path").and_then(Value::as_str).unwrap_or("").trim();
            let find = args.get("find").and_then(Value::as_str).unwrap_or("");
            let replace = args.get("replace").and_then(Value::as_str).unwrap_or("");
            let replace_all = args.get("replace_all").and_then(Value::as_bool).unwrap_or(false);
            
            if path_str.is_empty() {
                return json!({ "ok": false, "error": "需要 path 参数" }).to_string();
            }
            if find.is_empty() {
                return json!({ "ok": false, "error": "需要 find 参数" }).to_string();
            }

            let path = Path::new(path_str);
            if !path.exists() {
                return json!({ "ok": false, "error": format!("文件不存在: {}", path.display()) }).to_string();
            }
            if !path.is_file() {
                return json!({ "ok": false, "error": format!("不是文件: {}", path.display()) }).to_string();
            }

            // 读取文件
            let content = match fs::read_to_string(path) {
                Ok(c) => c,
                Err(e) => return json!({ "ok": false, "error": format!("读取文件失败: {}", e) }).to_string(),
            };

            // 检查是否找到匹配项
            let count = content.matches(find).count();
            if count == 0 {
                return json!({
                    "ok": false,
                    "error": "未找到要替换的内容",
                    "find": find,
                    "file_content_preview": content.chars().take(200).collect::<String>()
                }).to_string();
            }

            // 执行替换
            let new_content = if replace_all {
                content.replace(find, replace)
            } else {
                content.replacen(find, replace, 1)
            };

            let replaced_count = if replace_all { count } else { 1 };

            // 写回文件
            match fs::write(path, &new_content) {
                Ok(_) => json!({
                    "ok": true,
                    "path": path.to_string_lossy(),
                    "find": find,
                    "replace": replace,
                    "replaced_count": replaced_count,
                    "total_matches": count,
                    "replace_all": replace_all,
                    "old_size": content.len(),
                    "new_size": new_content.len(),
                    "message": format!("成功替换 {} 处", replaced_count)
                }).to_string(),
                Err(e) => json!({ "ok": false, "error": format!("写入文件失败: {}", e) }).to_string(),
            }
        }

        other => json!({ "ok": false, "error": format!("未知工具: {}", other) }).to_string(),
    }
}
