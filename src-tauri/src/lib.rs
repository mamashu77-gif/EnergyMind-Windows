mod budget;
mod charts;
mod dynamic_skills;
mod files;
mod guard;
mod lark;
mod lark_oauth;
mod lark_docs;
mod llm;
mod mail;
mod office;
mod organize;
mod runner;
mod mcp;
mod schedule;
mod skill_store;
mod sync;
mod vision;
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

/// 读取 lark-cli 路径；未保存时回退到默认值。
fn lark_cli_of(app: &AppHandle) -> String {
    settings::load_settings(app.clone())
        .ok()
        .map(|s| s.lark_cli.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "lark-cli".to_string())
}

#[tauri::command]
fn lark_login_state(app: AppHandle) -> Result<serde_json::Value, String> {
    lark::login_state(&lark_cli_of(&app))
}

#[tauri::command]
fn lark_login_begin(app: AppHandle) -> Result<serde_json::Value, String> {
    lark::login_begin(&lark_cli_of(&app))
}

#[tauri::command]
fn lark_login_qrcode(app: AppHandle, verification_url: String) -> Result<String, String> {
    lark::login_qrcode(&verification_url, &lark_cli_of(&app))
}

#[tauri::command]
fn lark_login_finish(app: AppHandle, device_code: String) -> Result<serde_json::Value, String> {
    lark::login_finish(&device_code, &lark_cli_of(&app))
}

#[tauri::command]
fn lark_logout(app: AppHandle) -> Result<(), String> {
    lark::logout(&lark_cli_of(&app))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            settings::load_settings,
            settings::save_settings,
            settings::get_available_models,
            skills::list_skills,
            skills::skill_versions,
            skills::restore_skill_version,
            skills::import_skill,
            llm::chat_stream,
            open_file,
            guard::respond_guard,
            lark_oauth::get_lark_oauth_url,
            lark_oauth::lark_oauth_callback,
            lark_oauth::get_lark_user_info,
            lark_oauth::get_gateway_models,
            lark_login_state,
            lark_login_begin,
            lark_login_qrcode,
            lark_login_finish,
            lark_logout,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
