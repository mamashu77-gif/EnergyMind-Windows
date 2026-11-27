use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

fn default_base_url() -> String {
    "https://api.example.com/v1".to_string()
}

fn default_model() -> String {
    "local-model".to_string()
}

fn fallback_models() -> Vec<String> {
    vec![
        "local-model".to_string(),
        "DeepSeek-V4.1-Flash-1017".to_string(),
        "deepseek-v4.1-flash".to_string(),
        "Kimi_K3".to_string(),
    ]
}

fn available_models() -> Vec<String> {
    // 返回空列表，让前端从网关动态获取
    // 这样公司新增模型时自动显示
    Vec::new()
}

async fn fetch_models_from_gateway(base_url: &str, api_key: &str) -> Result<Vec<String>, String> {
    let url = format!("{}/models", base_url.trim_end_matches('/'));
    
    let client = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;
    
    let resp = client
        .get(&url)
        .bearer_auth(api_key)
        .send()
        .await
        .map_err(|e| format!("请求模型列表失败: {}", e))?;
    
    if !resp.status().is_success() {
        return Err(format!("网关返回错误: {}", resp.status()));
    }
    
    let data: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    
    let models = data["data"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter(|m| m["type"].as_str() != Some("image_generation"))
                .filter_map(|m| m["id"].as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();
    
    Ok(models)
}

fn default_lark_cli() -> String {
    "lark-cli".to_string()
}

// 邮件能力依赖本机 Outlook 账号，默认预留、不启用
fn default_disabled_skills() -> Vec<String> {
    vec!["mail".to_string()]
}

fn default_max_tool_rounds() -> usize {
    12
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(default = "default_base_url")]
    pub base_url: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default = "default_model")]
    pub model: String,
    #[serde(default = "default_lark_cli")]
    pub lark_cli: String,
    #[serde(default = "default_disabled_skills")]
    pub disabled_skills: Vec<String>,
    #[serde(default)]
    pub access_token: String,
    #[serde(default)]
    pub lark_app_id: String,
    #[serde(default)]
    pub lark_app_secret: String,
    #[serde(default = "default_max_tool_rounds")]
    pub max_tool_rounds: usize,
}


#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LarkOAuthConfig {
    pub app_id: String,
    pub app_secret: String,
    pub redirect_uri: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserInfo {
    pub user_id: String,
    pub name: String,
    pub email: String,
    pub avatar: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelPermission {
    pub model_id: String,
    pub model_name: String,
    pub max_tokens: u32,
    pub remaining_quota: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            base_url: default_base_url(),
            api_key: String::new(),
            model: default_model(),
            lark_cli: default_lark_cli(),
            disabled_skills: default_disabled_skills(),
            access_token: String::new(),
            lark_app_id: String::new(),
            lark_app_secret: String::new(),
            max_tool_rounds: default_max_tool_rounds(),
        }
    }
}

fn settings_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("无法定位配置目录: {e}"))?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("无法创建配置目录: {e}"))?;
    Ok(dir.join("settings.json"))
}

pub fn read(app: &AppHandle) -> Result<Settings, String> {
    let path = settings_path(app)?;
    if !path.exists() {
        return Ok(Settings::default());
    }
    let raw = std::fs::read_to_string(&path).map_err(|e| format!("读取配置失败: {e}"))?;
    if raw.trim().is_empty() {
        return Ok(Settings::default());
    }
    serde_json::from_str(&raw).map_err(|e| format!("配置文件格式错误: {e}"))
}

#[tauri::command]
pub fn load_settings(app: AppHandle) -> Result<Settings, String> {
    read(&app)
}

#[tauri::command]
pub fn save_settings(app: AppHandle, settings: Settings) -> Result<(), String> {
    let path = settings_path(&app)?;
    let raw = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    std::fs::write(&path, raw).map_err(|e| format!("保存配置失败: {e}"))
}


#[tauri::command]
pub async fn get_available_models(app: tauri::AppHandle) -> Result<Vec<String>, String> {
    let settings = read(&app)?;
    
    // If no API key, return empty list
    if settings.api_key.trim().is_empty() {
        return Ok(Vec::new());
    }
    
    // Try to fetch from gateway
    match fetch_models_from_gateway(&settings.base_url, &settings.api_key).await {
        Ok(models) => {
            if models.is_empty() {
                // If gateway returns empty, use default list
                Ok(fallback_models())
            } else {
                Ok(models)
            }
        }
        Err(_) => {
            // If fetch fails, return default list
            Ok(fallback_models())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_max_tool_rounds_supports_multistep_skills() {
        assert_eq!(Settings::default().max_tool_rounds, 12);
    }

    #[test]
    fn missing_max_tool_rounds_uses_default() {
        let settings: Settings = serde_json::from_str(
            r#"{
                "baseUrl": "https://api.example.com/v1",
                "apiKey": "test",
                "model": "test-model",
                "larkCli": "lark-cli",
                "disabledSkills": []
            }"#,
        )
        .unwrap();
        assert_eq!(settings.max_tool_rounds, 12);
    }
}
