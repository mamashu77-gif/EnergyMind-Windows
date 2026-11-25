use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;

// MCP (Model Context Protocol) 服务器配置
#[derive(Debug, Clone)]
pub struct McpServer {
    pub name: String,
    pub url: String,
    pub auth_type: McpAuthType,
    pub enabled: bool,
}

#[derive(Debug, Clone)]
pub enum McpAuthType {
    None,
    BearerToken(String),
    OAuth { client_id: String, client_secret: String },
}

static MCP_SERVERS: std::sync::LazyLock<Mutex<HashMap<String, McpServer>>> = std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));

pub fn tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "type": "function",
            "function": {
                "name": "mcp_list_servers",
                "description": "列出已配置的 MCP 服务器。",
                "parameters": {
                    "type": "object",
                    "properties": {}
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "mcp_add_server",
                "description": "添加 MCP 服务器配置。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "name": { "type": "string", "description": "服务器名称" },
                        "url": { "type": "string", "description": "服务器 URL，如 https://mcp.example.com" },
                        "auth_type": { "type": "string", "enum": ["none", "bearer", "oauth"], "description": "认证类型" },
                        "token": { "type": "string", "description": "Bearer token（auth_type=bearer 时必填）" },
                        "client_id": { "type": "string", "description": "OAuth client_id（auth_type=oauth 时必填）" },
                        "client_secret": { "type": "string", "description": "OAuth client_secret（auth_type=oauth 时必填）" }
                    },
                    "required": ["name", "url", "auth_type"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "mcp_remove_server",
                "description": "移除 MCP 服务器配置。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "name": { "type": "string", "description": "服务器名称" }
                    },
                    "required": ["name"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "mcp_call_tool",
                "description": "调用 MCP 服务器上的工具。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "server": { "type": "string", "description": "服务器名称" },
                        "tool": { "type": "string", "description": "工具名称" },
                        "arguments": { "type": "object", "description": "工具参数" }
                    },
                    "required": ["server", "tool"]
                }
            }
        }),
    ]
}

pub fn init() {
    // 从配置文件加载 MCP 服务器
    let config_path = dirs::config_dir()
        .map(|d| d.join("EnergyMind").join("mcp_servers.json"));
    
    if let Some(path) = config_path {
        if path.exists() {
            if let Ok(content) = std::fs::read_to_string(&path) {
                if let Ok(servers) = serde_json::from_str::<Vec<McpServerConfig>>(&content) {
                    let mut map = MCP_SERVERS.lock().unwrap_or_else(|e| e.into_inner());
                    for cfg in servers {
                        map.insert(cfg.name.clone(), cfg.into());
                    }
                }
            }
        }
    }
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct McpServerConfig {
    name: String,
    url: String,
    auth_type: String,
    token: Option<String>,
    client_id: Option<String>,
    client_secret: Option<String>,
    enabled: bool,
}

impl From<McpServerConfig> for McpServer {
    fn from(cfg: McpServerConfig) -> Self {
        let auth_type = match cfg.auth_type.as_str() {
            "bearer" => McpAuthType::BearerToken(cfg.token.unwrap_or_default()),
            "oauth" => McpAuthType::OAuth {
                client_id: cfg.client_id.unwrap_or_default(),
                client_secret: cfg.client_secret.unwrap_or_default(),
            },
            _ => McpAuthType::None,
        };
        
        McpServer {
            name: cfg.name,
            url: cfg.url,
            auth_type,
            enabled: cfg.enabled,
        }
    }
}

fn save_servers() -> Result<(), String> {
    let config_dir = dirs::config_dir()
        .ok_or("无法定位配置目录")?
        .join("EnergyMind");
    
    std::fs::create_dir_all(&config_dir)
        .map_err(|e| format!("创建配置目录失败: {}", e))?;
    
    let path = config_dir.join("mcp_servers.json");
    
    let servers: Vec<McpServerConfig> = {
        let map = MCP_SERVERS.lock().unwrap_or_else(|e| e.into_inner());
        map.values().map(|s| {
            let (auth_type, token, client_id, client_secret) = match &s.auth_type {
                McpAuthType::None => ("none".to_string(), None, None, None),
                McpAuthType::BearerToken(t) => ("bearer".to_string(), Some(t.clone()), None, None),
                McpAuthType::OAuth { client_id, client_secret } => (
                    "oauth".to_string(),
                    None,
                    Some(client_id.clone()),
                    Some(client_secret.clone()),
                ),
            };
            
            McpServerConfig {
                name: s.name.clone(),
                url: s.url.clone(),
                auth_type,
                token,
                client_id,
                client_secret,
                enabled: s.enabled,
            }
        }).collect()
    };
    
    let content = serde_json::to_string_pretty(&servers)
        .map_err(|e| format!("序列化配置失败: {}", e))?;
    
    std::fs::write(&path, content)
        .map_err(|e| format!("保存配置失败: {}", e))?;
    
    Ok(())
}

pub fn execute(name: &str, args: &Value) -> String {
    match name {
        "mcp_list_servers" => {
            let map = MCP_SERVERS.lock().unwrap_or_else(|e| e.into_inner());
            let servers: Vec<Value> = map.values().map(|s| {
                json!({
                    "name": s.name,
                    "url": s.url,
                    "auth_type": match s.auth_type {
                        McpAuthType::None => "none",
                        McpAuthType::BearerToken(_) => "bearer",
                        McpAuthType::OAuth { .. } => "oauth",
                    },
                    "enabled": s.enabled,
                })
            }).collect();
            
            json!({
                "ok": true,
                "count": servers.len(),
                "servers": servers,
            }).to_string()
        }
        
        "mcp_add_server" => {
            let name = args.get("name").and_then(Value::as_str).unwrap_or("");
            let url = args.get("url").and_then(Value::as_str).unwrap_or("");
            let auth_type = args.get("auth_type").and_then(Value::as_str).unwrap_or("none");
            
            if name.is_empty() || url.is_empty() {
                return json!({"ok": false, "error": "需要 name 和 url 参数"}).to_string();
            }
            
            let auth = match auth_type {
                "bearer" => {
                    let token = args.get("token").and_then(Value::as_str).unwrap_or("");
                    if token.is_empty() {
                        return json!({"ok": false, "error": "bearer 认证需要 token 参数"}).to_string();
                    }
                    McpAuthType::BearerToken(token.to_string())
                }
                "oauth" => {
                    let client_id = args.get("client_id").and_then(Value::as_str).unwrap_or("");
                    let client_secret = args.get("client_secret").and_then(Value::as_str).unwrap_or("");
                    if client_id.is_empty() || client_secret.is_empty() {
                        return json!({"ok": false, "error": "oauth 认证需要 client_id 和 client_secret"}).to_string();
                    }
                    McpAuthType::OAuth {
                        client_id: client_id.to_string(),
                        client_secret: client_secret.to_string(),
                    }
                }
                _ => McpAuthType::None,
            };
            
            let server = McpServer {
                name: name.to_string(),
                url: url.to_string(),
                auth_type: auth,
                enabled: true,
            };
            
            {
                let mut map = MCP_SERVERS.lock().unwrap_or_else(|e| e.into_inner());
                map.insert(name.to_string(), server);
            }
            
            if let Err(e) = save_servers() {
                return json!({"ok": false, "error": format!("保存配置失败: {}", e)}).to_string();
            }
            
            json!({
                "ok": true,
                "message": format!("MCP 服务器 {} 添加成功", name),
            }).to_string()
        }
        
        "mcp_remove_server" => {
            let name = args.get("name").and_then(Value::as_str).unwrap_or("");
            if name.is_empty() {
                return json!({"ok": false, "error": "需要 name 参数"}).to_string();
            }
            
            let removed = {
                let mut map = MCP_SERVERS.lock().unwrap_or_else(|e| e.into_inner());
                map.remove(name).is_some()
            };
            
            if !removed {
                return json!({"ok": false, "error": format!("服务器 {} 不存在", name)}).to_string();
            }
            
            if let Err(e) = save_servers() {
                return json!({"ok": false, "error": format!("保存配置失败: {}", e)}).to_string();
            }
            
            json!({
                "ok": true,
                "message": format!("MCP 服务器 {} 已移除", name),
            }).to_string()
        }
        
        "mcp_call_tool" => {
            let server_name = args.get("server").and_then(Value::as_str).unwrap_or("");
            let tool_name = args.get("tool").and_then(Value::as_str).unwrap_or("");
            let tool_args = args.get("arguments").cloned().unwrap_or(json!({}));
            
            if server_name.is_empty() || tool_name.is_empty() {
                return json!({"ok": false, "error": "需要 server 和 tool 参数"}).to_string();
            }
            
            let server = {
                let map = MCP_SERVERS.lock().unwrap_or_else(|e| e.into_inner());
                map.get(server_name).cloned()
            };
            
            let Some(server) = server else {
                return json!({"ok": false, "error": format!("服务器 {} 不存在", server_name)}).to_string();
            };
            
            if !server.enabled {
                return json!({"ok": false, "error": format!("服务器 {} 已禁用", server_name)}).to_string();
            }
            
            // 构建 MCP 请求
            let request = json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "tools/call",
                "params": {
                    "name": tool_name,
                    "arguments": tool_args,
                }
            });
            
            // 发送 HTTP 请求
            let client = reqwest::blocking::Client::new();
            let mut req = client.post(&server.url)
                .json(&request);
            
            // 添加认证
            req = match &server.auth_type {
                McpAuthType::None => req,
                McpAuthType::BearerToken(token) => req.bearer_auth(token),
                McpAuthType::OAuth { .. } => {
                    return json!({"ok": false, "error": "OAuth 认证暂未实现"}).to_string();
                }
            };
            
            match req.send() {
                Ok(resp) => {
                    if resp.status().is_success() {
                        match resp.json::<Value>() {
                            Ok(result) => json!({
                                "ok": true,
                                "server": server_name,
                                "tool": tool_name,
                                "result": result,
                            }).to_string(),
                            Err(e) => json!({"ok": false, "error": format!("解析响应失败: {}", e)}).to_string(),
                        }
                    } else {
                        json!({"ok": false, "error": format!("服务器返回错误: {}", resp.status())}).to_string()
                    }
                }
                Err(e) => json!({"ok": false, "error": format!("请求失败: {}", e)}).to_string(),
            }
        }
        
        other => json!({"ok": false, "error": format!("未知工具: {}", other)}).to_string(),
    }
}
