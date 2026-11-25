use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn temp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join("EnergyMind-tools");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn find_exe(name: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let out = Command::new("where").arg(name).output().ok()?;
        if out.status.success() {
            let list = String::from_utf8_lossy(&out.stdout);
            let found = list
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(|line| line.strip_prefix(r"\\?\").unwrap_or(line))
                .map(PathBuf::from)
                .find(|path| path.is_file());
            if found.is_some() {
                return found;
            }
        }
    }
    let path = PathBuf::from(name);
    path.is_file().then_some(path)
}

/// 按位置参数运行脚本并返回 stdout（用于遵循自身命令行约定的技能脚本）。
pub fn run_script_args(
    program: &Path,
    script_name: &str,
    script_body: &str,
    args: &[&str],
) -> Result<String, String> {
    let dir = temp_dir();
    let script = dir.join(script_name);
    let need_write = std::fs::read_to_string(&script)
        .map(|old| old != script_body)
        .unwrap_or(true);
    if need_write {
        std::fs::write(&script, script_body).map_err(|e| format!("写入脚本失败: {e}"))?;
    }

    let mut command = Command::new(program);
    command
        .arg(&script)
        .args(args)
        .env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONUTF8", "1");
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);

    let out = command
        .output()
        .map_err(|e| format!("无法启动 {}：{e}", program.display()))?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();

    if out.status.success() && !stdout.is_empty() {
        Ok(stdout)
    } else {
        let detail = if stderr.is_empty() { stdout } else { stderr };
        Err(detail.chars().take(800).collect())
    }
}

/// 通过临时文件与外部脚本交换 JSON：请求写 UTF-8，响应读 UTF-8，避开控制台编码问题。
pub fn run_script(
    program: &Path,
    pre_args: &[&str],
    flags: [&str; 2],
    script_name: &str,
    script_body: &str,
    payload: &Value,
) -> String {
    let dir = temp_dir();
    let script = dir.join(script_name);
    // 带 BOM：Windows PowerShell 5.1 只有看到 BOM 才会按 UTF-8 解析脚本，
    // 否则中文会按 GBK 解码导致语法错误。
    let script_text = format!("\u{feff}{script_body}");
    let need_write = std::fs::read_to_string(&script)
        .map(|old| old != script_text)
        .unwrap_or(true);
    if need_write {
        if let Err(e) = std::fs::write(&script, script_text) {
            return format!("写入脚本失败: {e}");
        }
    }

    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let request = dir.join(format!("{stamp}-req.json"));
    let response = dir.join(format!("{stamp}-resp.json"));
    let body = serde_json::to_vec(payload).unwrap_or_default();
    if let Err(e) = std::fs::write(&request, body) {
        return format!("写入请求失败: {e}");
    }

    let mut command = Command::new(program);
    command
        .args(pre_args)
        .arg(&script)
        .arg(flags[0])
        .arg(&request)
        .arg(flags[1])
        .arg(&response);
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);

    let result = command.output();
    let _ = std::fs::remove_file(&request);
    match result {
        Ok(out) => {
            let text = std::fs::read_to_string(&response).unwrap_or_default();
            let _ = std::fs::remove_file(&response);
            if text.trim().is_empty() {
                let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
                let detail = if stderr.is_empty() { stdout } else { stderr };
                return format!(
                    "脚本未返回结果（退出码 {:?}）：{}",
                    out.status.code(),
                    detail.chars().take(600).collect::<String>()
                );
            }
            text
        }
        Err(e) => {
            let _ = std::fs::remove_file(&response);
            format!("无法启动 {}：{e}", program.display())
        }
    }
}
