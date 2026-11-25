use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DynamicSkill {
    pub id: String,
    pub name: String,
    pub description: String,
    pub tools: Vec<DynamicTool>,
    pub detail: Option<String>,
    pub path: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DynamicTool {
    pub name: String,
    pub description: String,
    pub parameters: Value,
    pub script_path: PathBuf,
    pub script_type: ScriptType,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ScriptType {
    Python,
    PowerShell,
    Batch,
}

fn skills_dir() -> PathBuf {
    let home = std::env::var("USERPROFILE").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home)
        .join(".EnergyMind")
        .join("skills")
}

fn parse_skill_md(path: &PathBuf) -> Option<(String, String, Option<String>)> {
    let content = std::fs::read_to_string(path).ok()?;
    
    // 解析 YAML frontmatter
    let mut name = String::new();
    let mut description = String::new();
    let mut in_frontmatter = false;
    let mut detail_lines = Vec::new();
    let mut in_detail = false;
    
    for line in content.lines() {
        if line == "---" {
            if !in_frontmatter {
                in_frontmatter = true;
                continue;
            } else {
                in_frontmatter = false;
                in_detail = true;
                continue;
            }
        }
        
        if in_frontmatter {
            if line.starts_with("name:") {
                name = line.trim_start_matches("name:").trim().to_string();
            } else if line.starts_with("description:") {
                description = line.trim_start_matches("description:").trim().to_string();
            }
        } else if in_detail {
            detail_lines.push(line);
        }
    }
    
    if name.is_empty() {
        return None;
    }
    
    let detail = if detail_lines.is_empty() {
        None
    } else {
        Some(detail_lines.join("\n"))
    };
    
    Some((name, description, detail))
}

fn detect_script_type(path: &PathBuf) -> Option<ScriptType> {
    let ext = path.extension()?.to_str()?;
    match ext {
        "py" => Some(ScriptType::Python),
        "ps1" => Some(ScriptType::PowerShell),
        "bat" | "cmd" => Some(ScriptType::Batch),
        _ => None,
    }
}

pub fn load_dynamic_skills() -> Vec<DynamicSkill> {
    let dir = skills_dir();
    if !dir.exists() {
        return Vec::new();
    }
    
    let mut skills = Vec::new();
    
    // 遍历技能目录
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let skill_path = entry.path();
            if !skill_path.is_dir() {
                continue;
            }
            
            let skill_id = skill_path.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_string();
            
            // 查找 SKILL.md
            let skill_md = skill_path.join("SKILL.md");
            if !skill_md.exists() {
                continue;
            }
            
            // 解析 SKILL.md
            let Some((name, description, detail)) = parse_skill_md(&skill_md) else {
                continue;
            };
            
            // 查找脚本文件
            let scripts_dir = skill_path.join("scripts");
            let mut tools = Vec::new();
            
            if scripts_dir.exists() {
                if let Ok(script_entries) = std::fs::read_dir(&scripts_dir) {
                    for script_entry in script_entries.flatten() {
                        let script_path = script_entry.path();
                        if !script_path.is_file() {
                            continue;
                        }
                        
                        let Some(script_type) = detect_script_type(&script_path) else {
                            continue;
                        };
                        
                        let tool_name = script_path.file_stem()
                            .and_then(|n| n.to_str())
                            .unwrap_or("")
                            .to_string();
                        
                        // 从脚本文件生成工具定义
                        // 这里简化处理，实际应该解析脚本中的参数定义
                        tools.push(DynamicTool {
                            name: format!("{}_{}", skill_id, tool_name),
                            description: format!("{} - {}", name, tool_name),
                            parameters: serde_json::json!({
                                "type": "object",
                                "properties": {},
                            }),
                            script_path,
                            script_type,
                        });
                    }
                }
            }
            
            skills.push(DynamicSkill {
                id: skill_id,
                name,
                description,
                tools,
                detail,
                path: skill_path,
            });
        }
    }
    
    skills
}

pub fn execute_dynamic_tool(tool: &DynamicTool, args: &Value) -> String {
    use std::process::Command;
    
    #[cfg(windows)]
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    
    let mut cmd = match tool.script_type {
        ScriptType::Python => {
            let python = crate::runner::find_exe("python.exe")
                .or_else(|| crate::runner::find_exe("python"))
                .unwrap_or_else(|| PathBuf::from("python"));
            let mut c = Command::new(python);
            c.arg(&tool.script_path);
            c
        }
        ScriptType::PowerShell => {
            let mut c = Command::new("powershell.exe");
            c.arg("-NoProfile")
                .arg("-NonInteractive")
                .arg("-ExecutionPolicy")
                .arg("Bypass")
                .arg("-File")
                .arg(&tool.script_path);
            c
        }
        ScriptType::Batch => {
            let mut c = Command::new("cmd.exe");
            c.arg("/C").arg(&tool.script_path);
            c
        }
    };
    
    // 添加参数
    if let Some(obj) = args.as_object() {
        for (key, value) in obj {
            if let Some(s) = value.as_str() {
                cmd.arg(format!("--{}", key));
                cmd.arg(s);
            }
        }
    }
    
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    
    match cmd.output() {
        Ok(output) => {
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            
            if output.status.success() {
                if stdout.is_empty() {
                    serde_json::json!({"ok": true, "output": "执行成功"}).to_string()
                } else {
                    stdout
                }
            } else {
                let detail = if stderr.is_empty() { stdout } else { stderr };
                serde_json::json!({"ok": false, "error": detail}).to_string()
            }
        }
        Err(e) => {
            serde_json::json!({"ok": false, "error": format!("无法启动脚本: {}", e)}).to_string()
        }
    }
}
