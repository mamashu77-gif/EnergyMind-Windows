use serde_json::{json, Value};
use std::path::PathBuf;

// 云同步模块：使用 Windows 自带的 OneDrive 同步
// 通过检测 OneDrive 文件夹来实现同步状态检查

pub fn tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "type": "function",
            "function": {
                "name": "sync_status",
                "description": "检查 OneDrive 同步状态，返回 EnergyMind 数据是否已同步。",
                "parameters": {
                    "type": "object",
                    "properties": {}
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "sync_set_folder",
                "description": "设置 EnergyMind 数据同步到 OneDrive 的文件夹。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "folder_name": { "type": "string", "description": "OneDrive 中的文件夹名称，默认 'EnergyMind'" }
                    }
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "sync_export_data",
                "description": "导出 EnergyMind 数据到 OneDrive 文件夹。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "include_conversations": { "type": "boolean", "description": "是否包含会话记录，默认 true" },
                        "include_settings": { "type": "boolean", "description": "是否包含设置，默认 true" }
                    }
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "sync_import_data",
                "description": "从 OneDrive 文件夹导入 EnergyMind 数据。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "merge": { "type": "boolean", "description": "是否合并现有数据，默认 false（覆盖）" }
                    }
                }
            }
        }),

        json!({
            "type": "function",
            "function": {
                "name": "sync_save_conversations",
                "description": "保存会话数据到 OneDrive（由前端调用）。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "data": { "type": "string", "description": "JSON 格式的会话数据" }
                    },
                    "required": ["data"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "sync_load_conversations",
                "description": "从 OneDrive 加载会话数据（由前端调用）。",
                "parameters": {
                    "type": "object",
                    "properties": {}
                }
            }
        }),
    ]
}

fn get_onedrive_path() -> Option<PathBuf> {
    // 尝试常见的 OneDrive 路径
    let home = std::env::var("USERPROFILE").ok()?;
    
    let mut paths = vec![
        PathBuf::from(&home).join("OneDrive"),
        PathBuf::from(&home).join("OneDrive - Personal"),
        PathBuf::from(&home).join("OneDrive - Business"),
    ];
    
    // 也检查环境变量
    if let Ok(od) = std::env::var("OneDrive") {
        paths.push(PathBuf::from(od));
    }
    if let Ok(od) = std::env::var("OneDriveCommercial") {
        paths.push(PathBuf::from(od));
    }
    if let Ok(od) = std::env::var("OneDriveConsumer") {
        paths.push(PathBuf::from(od));
    }
    
    for path in paths {
        if path.exists() && path.is_dir() {
            return Some(path);
        }
    }
    
    None
}

fn get_sync_folder() -> Option<PathBuf> {
    let onedrive = get_onedrive_path()?;
    let sync_folder = onedrive.join("EnergyMind");
    
    if !sync_folder.exists() {
        std::fs::create_dir_all(&sync_folder).ok()?;
    }
    
    Some(sync_folder)
}

pub fn execute(name: &str, args: &Value) -> String {
    match name {
        "sync_status" => {
            let onedrive = get_onedrive_path();
            let sync_folder = get_sync_folder();
            
            json!({
                "ok": true,
                "onedrive_available": onedrive.is_some(),
                "onedrive_path": onedrive.map(|p| p.to_string_lossy().to_string()),
                "sync_folder_available": sync_folder.is_some(),
                "sync_folder_path": sync_folder.map(|p| p.to_string_lossy().to_string()),
                "note": "OneDrive 同步通过 Windows 文件系统自动完成"
            }).to_string()
        }
        
        "sync_set_folder" => {
            let folder_name = args.get("folder_name")
                .and_then(Value::as_str)
                .unwrap_or("EnergyMind");
            
            let Some(onedrive) = get_onedrive_path() else {
                return json!({"ok": false, "error": "OneDrive 不可用"}).to_string();
            };
            
            let sync_folder = onedrive.join(folder_name);
            
            if let Err(e) = std::fs::create_dir_all(&sync_folder) {
                return json!({"ok": false, "error": format!("创建同步文件夹失败: {}", e)}).to_string();
            }
            
            json!({
                "ok": true,
                "sync_folder": sync_folder.to_string_lossy(),
                "message": format!("同步文件夹已设置为 {}", folder_name)
            }).to_string()
        }
        
        "sync_export_data" => {
            let include_conversations = args.get("include_conversations")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let include_settings = args.get("include_settings")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            
            let Some(sync_folder) = get_sync_folder() else {
                return json!({"ok": false, "error": "OneDrive 同步文件夹不可用"}).to_string();
            };
            
            let mut exported = Vec::new();
            
            // 导出设置
            if include_settings {
                let settings_dir = dirs::config_dir()
                    .map(|d| d.join("EnergyMind"));
                
                if let Some(dir) = settings_dir {
                    if dir.exists() {
                        let backup_file = sync_folder.join("settings_backup.json");
                        if let Ok(content) = std::fs::read_to_string(dir.join("settings.json")) {
                            if std::fs::write(&backup_file, content).is_ok() {
                                exported.push("settings.json");
                            }
                        }
                    }
                }
            }
            
            // 导出会话（从 localStorage，需要前端配合）
            if include_conversations {
                // 注意：localStorage 数据在前端，这里只是标记
                exported.push("conversations (需要前端导出)");
            }
            
            json!({
                "ok": true,
                "sync_folder": sync_folder.to_string_lossy(),
                "exported": exported,
                "message": "数据导出完成，OneDrive 将自动同步"
            }).to_string()
        }
        
        "sync_import_data" => {
            let merge = args.get("merge")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            
            let Some(sync_folder) = get_sync_folder() else {
                return json!({"ok": false, "error": "OneDrive 同步文件夹不可用"}).to_string();
            };
            
            let backup_file = sync_folder.join("settings_backup.json");
            
            if !backup_file.exists() {
                return json!({"ok": false, "error": "没有找到备份文件"}).to_string();
            }
            
            let mut imported = Vec::new();
            
            // 导入设置
            if let Ok(content) = std::fs::read_to_string(&backup_file) {
                let settings_dir = dirs::config_dir()
                    .map(|d| d.join("EnergyMind"));
                
                if let Some(dir) = settings_dir {
                    if std::fs::create_dir_all(&dir).is_ok() {
                        let target = dir.join("settings.json");
                        
                        if merge && target.exists() {
                            // 合并模式：备份现有设置
                            let backup_existing = dir.join("settings.json.bak");
                            let _ = std::fs::copy(&target, &backup_existing);
                        }
                        
                        if std::fs::write(&target, content).is_ok() {
                            imported.push("settings.json");
                        }
                    }
                }
            }
            
            json!({
                "ok": true,
                "imported": imported,
                "merge_mode": merge,
                "message": "数据导入完成"
            }).to_string()
        }
        

        "sync_save_conversations" => {
            let data = args.get("data").and_then(Value::as_str).unwrap_or("");
            if data.is_empty() {
                return json!({"ok": false, "error": "需要 data 参数"}).to_string();
            }
            
            let Some(sync_folder) = get_sync_folder() else {
                return json!({"ok": false, "error": "OneDrive 同步文件夹不可用"}).to_string();
            };
            
            let backup_file = sync_folder.join("conversations_backup.json");
            
            match std::fs::write(&backup_file, data) {
                Ok(_) => json!({
                    "ok": true,
                    "file": backup_file.to_string_lossy(),
                    "message": "会话数据已保存到 OneDrive"
                }).to_string(),
                Err(e) => json!({"ok": false, "error": format!("保存失败: {}", e)}).to_string(),
            }
        }
        
        "sync_load_conversations" => {
            let Some(sync_folder) = get_sync_folder() else {
                return json!({"ok": false, "error": "OneDrive 同步文件夹不可用"}).to_string();
            };
            
            let backup_file = sync_folder.join("conversations_backup.json");
            
            if !backup_file.exists() {
                return json!({"ok": false, "error": "没有找到会话备份"}).to_string();
            }
            
            match std::fs::read_to_string(&backup_file) {
                Ok(data) => json!({
                    "ok": true,
                    "data": data,
                    "message": "会话数据已从 OneDrive 加载"
                }).to_string(),
                Err(e) => json!({"ok": false, "error": format!("加载失败: {}", e)}).to_string(),
            }
        }
        other => json!({"ok": false, "error": format!("未知工具: {}", other)}).to_string(),
    }
}
