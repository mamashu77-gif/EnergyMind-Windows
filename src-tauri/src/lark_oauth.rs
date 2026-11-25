use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Mutex;

// 飞书 OAuth 配置
const LARK_OAUTH_URL: &str = "https://open.feishu.cn/open-apis/authen/v1/authorize";
const LARK_TOKEN_URL: &str = "https://open.feishu.cn/open-apis/authen/v1/oidc/access_token";
const LARK_USER_INFO_URL: &str = "https://open.feishu.cn/open-apis/authen/v1/user_info";

// 存储 OAuth 状态
static OAUTH_STATE: Mutex<Option<String>> = Mutex::new(None);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LarkOAuthToken {
    pub access_token: String,
    pub token_type: String,
    pub expires_in: u64,
    pub refresh_token: String,
    pub refresh_expires_in: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LarkUserInfo {
    pub sub: String,
    pub name: String,
    pub picture: String,
    pub email: String,
}

// 生成 OAuth 授权 URL
pub fn get_oauth_url(app_id: &str, redirect_uri: &str) -> String {
    let state = uuid::Uuid::new_v4().to_string();
    {
        let mut oauth_state = OAUTH_STATE.lock().unwrap_or_else(|e| e.into_inner());
        *oauth_state = Some(state.clone());
    }
    
    format!(
        "{}?app_id={}&redirect_uri={}&state={}",
        LARK_OAUTH_URL,
        app_id,
        urlencoding::encode(redirect_uri),
        state
    )
}

// 用授权码换取 access_token
pub async fn exchange_token(
    app_id: &str,
    app_secret: &str,
    code: &str,
) -> Result<LarkOAuthToken, String> {
    let client = reqwest::Client::new();
    
    let resp = client
        .post(LARK_TOKEN_URL)
        .json(&serde_json::json!({
            "grant_type": "authorization_code",
            "code": code,
            "app_id": app_id,
            "app_secret": app_secret,
        }))
        .send()
        .await
        .map_err(|e| format!("请求 token 失败: {}", e))?;
    
    if !resp.status().is_success() {
        let text = resp.text().await.unwrap_or_default();
        return Err(format!("获取 token 失败: {}", text));
    }
    
    let data: Value = resp.json().await.map_err(|e| e.to_string())?;
    
    if data["code"].as_i64() != Some(0) {
        return Err(format!("飞书返回错误: {}", data["msg"].as_str().unwrap_or("未知错误")));
    }
    
    let token_data = &data["data"];
    Ok(LarkOAuthToken {
        access_token: token_data["access_token"].as_str().unwrap_or("").to_string(),
        token_type: token_data["token_type"].as_str().unwrap_or("").to_string(),
        expires_in: token_data["expires_in"].as_u64().unwrap_or(0),
        refresh_token: token_data["refresh_token"].as_str().unwrap_or("").to_string(),
        refresh_expires_in: token_data["refresh_expires_in"].as_u64().unwrap_or(0),
    })
}

// 获取用户信息
pub async fn get_user_info(access_token: &str) -> Result<LarkUserInfo, String> {
    let client = reqwest::Client::new();
    
    let resp = client
        .get(LARK_USER_INFO_URL)
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|e| format!("请求用户信息失败: {}", e))?;
    
    if !resp.status().is_success() {
        return Err(format!("获取用户信息失败: {}", resp.status()));
    }
    
    let data: Value = resp.json().await.map_err(|e| e.to_string())?;
    
    if data["code"].as_i64() != Some(0) {
        return Err(format!("飞书返回错误: {}", data["msg"].as_str().unwrap_or("未知错误")));
    }
    
    let user_data = &data["data"];
    Ok(LarkUserInfo {
        sub: user_data["sub"].as_str().unwrap_or("").to_string(),
        name: user_data["name"].as_str().unwrap_or("").to_string(),
        picture: user_data["picture"].as_str().unwrap_or("").to_string(),
        email: user_data["email"].as_str().unwrap_or("").to_string(),
    })
}

// 获取用户可用模型（从公司网关）
pub async fn get_user_models(access_token: &str, gateway_url: &str) -> Result<Vec<String>, String> {
    let client = reqwest::Client::new();
    
    let url = format!("{}/models", gateway_url.trim_end_matches('/'));
    
    let resp = client
        .get(&url)
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|e| format!("请求模型列表失败: {}", e))?;
    
    if !resp.status().is_success() {
        return Err(format!("获取模型列表失败: {}", resp.status()));
    }
    
    let data: Value = resp.json().await.map_err(|e| e.to_string())?;
    
    let models = data["data"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|m| m["id"].as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();
    
    Ok(models)
}

// Tauri 命令
#[tauri::command]
pub fn get_lark_oauth_url(app_id: String, redirect_uri: String) -> String {
    get_oauth_url(&app_id, &redirect_uri)
}

#[tauri::command]
pub async fn lark_oauth_callback(
    app_id: String,
    app_secret: String,
    code: String,
) -> Result<LarkOAuthToken, String> {
    exchange_token(&app_id, &app_secret, &code).await
}

#[tauri::command]
pub async fn get_lark_user_info(access_token: String) -> Result<LarkUserInfo, String> {
    get_user_info(&access_token).await
}

#[tauri::command]
pub async fn get_gateway_models(access_token: String, gateway_url: String) -> Result<Vec<String>, String> {
    get_user_models(&access_token, &gateway_url).await
}
