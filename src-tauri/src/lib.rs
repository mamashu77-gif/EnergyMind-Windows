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
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
