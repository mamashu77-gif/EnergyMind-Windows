use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;

pub const ORGANIZER_BUNDLE_ID: &str = "engineering-file-organizer";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DynamicSkill {
    pub id: String,
    pub name: String,
    pub description: String,
    pub version: String,
    pub triggers: Vec<String>,
    pub declared_tools: Vec<String>,
    pub source: String,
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

pub fn skills_root() -> PathBuf {
    if let Ok(dir) = std::env::var("ENERGYMIND_SKILLS_DIR") {
        if !dir.trim().is_empty() {
            return PathBuf::from(dir);
        }
    }
    let home = std::env::var("USERPROFILE").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home)
        .join(".EnergyMind")
        .join("skills")
}

#[derive(Debug, Default)]
pub struct ParsedSkill {
    pub id: Option<String>,
    pub name: String,
    pub description: String,
    pub version: String,
    pub triggers: Vec<String>,
    pub tools: Vec<String>,
    pub detail: String,
}

pub fn parse_list(value: &str) -> Vec<String> {
    value
        .trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .split(|c| c == ',' || c == '，')
        .map(|item| item.trim().trim_matches('"').trim_matches('\'').to_string())
        .filter(|item| !item.is_empty())
        .collect()
}

pub fn parse_skill(content: &str) -> Option<ParsedSkill> {
    let mut lines = content.lines();
    if lines.next()?.trim() != "---" {
        return None;
    }

    let mut parsed = ParsedSkill {
        version: "1.0.0".to_string(),
        ..Default::default()
    };
    let mut in_frontmatter = true;
    let mut detail_lines = Vec::new();

    for line in lines {
        if in_frontmatter {
            if line.trim() == "---" {
                in_frontmatter = false;
                continue;
            }
            let Some((key, value)) = line.split_once(':') else {
                continue;
            };
            let value = value.trim().trim_matches('"');
            match key.trim() {
                "id" => parsed.id = Some(value.to_string()),
                "name" => parsed.name = value.to_string(),
                "description" => parsed.description = value.to_string(),
                "version" => {
                    if !value.is_empty() {
                        parsed.version = value.to_string();
                    }
                }
                "triggers" => parsed.triggers = parse_list(value),
                "tools" => parsed.tools = parse_list(value),
                _ => {}
            }
        } else {
            detail_lines.push(line);
        }
    }

    if parsed.name.is_empty() {
        return None;
    }

    parsed.detail = detail_lines.join("\n").trim().to_string();
    Some(parsed)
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

fn scan_skills(dir: &PathBuf, source: &str, skills: &mut Vec<DynamicSkill>) {
    if !dir.exists() {
        return;
    }

    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let skill_path = entry.path();
            if !skill_path.is_dir() {
                continue;
            }
            let folder_name = skill_path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if folder_name == "team" || folder_name.starts_with('.') {
                continue;
            }

            let skill_id = skill_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_string();

            let skill_md = skill_path.join("SKILL.md");
            if !skill_md.exists() {
                continue;
            }

            let Some(parsed) = std::fs::read_to_string(&skill_md)
                .ok()
                .and_then(|content| parse_skill(&content))
            else {
                continue;
            };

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

                        let tool_name = script_path
                            .file_stem()
                            .and_then(|n| n.to_str())
                            .unwrap_or("")
                            .to_string();
                        let parameters = if tool_name == "organize" {
                            serde_json::json!({
                                "type": "object",
                                "properties": {
                                    "source": {
                                        "type": "string",
                                        "description": "来源物料目录的绝对路径"
                                    },
                                    "output": {
                                        "type": "string",
                                        "description": "尚不存在的输出目录，不能与来源互为父子目录"
                                    },
                                    "apply": {
                                        "type": "boolean",
                                        "description": "false 仅预览；true 在确认后执行复制"
                                    },
                                    "strict": {
                                        "type": "boolean",
                                        "description": "存在未识别文件时也阻断"
                                    }
                                },
                                "required": ["source", "output"]
                            })
                        } else {
                            serde_json::json!({
                                "type": "object",
                                "properties": {},
                            })
                        };

                        tools.push(DynamicTool {
                            name: format!("{}_{}", skill_id, tool_name),
                            description: format!("{} - {}", parsed.name, tool_name),
                            parameters,
                            script_path,
                            script_type,
                        });
                    }
                }
            }

            skills.push(DynamicSkill {
                id: parsed.id.unwrap_or(skill_id),
                name: parsed.name,
                description: parsed.description,
                version: parsed.version,
                triggers: parsed.triggers,
                declared_tools: parsed.tools,
                source: source.to_string(),
                tools,
                detail: if parsed.detail.is_empty() {
                    None
                } else {
                    Some(parsed.detail)
                },
                path: skill_path,
            });
        }
    }
}

pub fn load_dynamic_skills() -> Vec<DynamicSkill> {
    let dir = skills_root();
    let mut skills = Vec::new();
    scan_skills(&dir, "local", &mut skills);
    scan_skills(&dir.join("team"), "team", &mut skills);
    skills
}

pub fn find_organizer_script() -> Option<PathBuf> {
    let mut fallback = None;
    for skill in load_dynamic_skills() {
        if skill.source == "team" || skill.id == "organizer" {
            continue;
        }
        let script = skill.path.join("scripts").join("organize.py");
        if !script.is_file() {
            continue;
        }
        if skill.id == ORGANIZER_BUNDLE_ID {
            return Some(script);
        }
        if fallback.is_none() && skill.path.join("rules").join("departments.json").is_file() {
            fallback = Some(script);
        }
    }
    fallback
}

pub fn tool_definitions_except(disabled: &[String], hidden: &[String]) -> Vec<Value> {
    let mut defs = Vec::new();
    for skill in load_dynamic_skills() {
        if disabled.iter().any(|id| id == &skill.id)
            || hidden.iter().any(|id| id == &skill.id)
        {
            continue;
        }
        for tool in &skill.tools {
            defs.push(serde_json::json!({
                "type": "function",
                "function": {
                    "name": tool.name,
                    "description": format!("[{}] {}", skill.name, tool.description),
                    "parameters": tool.parameters,
                }
            }));
        }
    }
    defs
}

pub fn find_tool(name: &str) -> Option<DynamicTool> {
    for skill in load_dynamic_skills() {
        for tool in skill.tools {
            if tool.name == name {
                return Some(tool);
            }
        }
    }
    None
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
    let organizer_script = tool
        .script_path
        .file_stem()
        .and_then(|name| name.to_str())
        == Some("organize");

    if organizer_script {
        let source = args.get("source").and_then(Value::as_str).unwrap_or("").trim();
        let output = args.get("output").and_then(Value::as_str).unwrap_or("").trim();
        if source.is_empty() || output.is_empty() {
            return serde_json::json!({
                "ok": false,
                "error": "需要 source 和 output 两个目录路径"
            })
            .to_string();
        }
        cmd.arg(source).arg(output);
        if arg_flag(args, "apply") {
            cmd.arg("--apply");
        }
        if arg_flag(args, "strict") {
            cmd.arg("--strict");
        }
        if let Some(rules) = args.get("rules").and_then(Value::as_str) {
            if !rules.trim().is_empty() {
                cmd.arg("--rules").arg(rules);
            }
        }
    } else if let Some(obj) = args.as_object() {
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
                if organizer_script {
                    if let Ok(report) = serde_json::from_str::<Value>(&stdout) {
                        if report.get("blocked").is_some() {
                            return stdout;
                        }
                    }
                }
                let detail = if stderr.is_empty() { stdout } else { stderr };
                serde_json::json!({"ok": false, "error": detail}).to_string()
            }
        }
        Err(e) => {
            serde_json::json!({"ok": false, "error": format!("无法启动脚本: {}", e)}).to_string()
        }
    }
}

fn arg_flag(args: &Value, key: &str) -> bool {
    args.get(key)
        .and_then(|value| match value {
            Value::Bool(value) => Some(*value),
            Value::String(value) => Some(value.eq_ignore_ascii_case("true") || value == "1"),
            _ => None,
        })
        .unwrap_or(false)
}
