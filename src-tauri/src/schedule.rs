use serde_json::{json, Value};
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "type": "function",
            "function": {
                "name": "schedule_create_task",
                "description": "创建 Windows 定时任务（Task Scheduler）。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "task_name": { "type": "string", "description": "任务名称" },
                        "command": { "type": "string", "description": "要执行的命令或脚本路径" },
                        "schedule": { "type": "string", "enum": ["daily", "weekly", "monthly"], "description": "执行频率" },
                        "time": { "type": "string", "description": "执行时间，格式 HH:mm，如 09:00" },
                        "days": { "type": "array", "items": { "type": "string" }, "description": "每周几执行（仅 weekly），如 [\"Monday\", \"Friday\"]" }
                    },
                    "required": ["task_name", "command", "schedule", "time"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "schedule_list_tasks",
                "description": "列出 EnergyMind 相关的定时任务。",
                "parameters": {
                    "type": "object",
                    "properties": {}
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "schedule_delete_task",
                "description": "删除定时任务。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "task_name": { "type": "string", "description": "任务名称" }
                    },
                    "required": ["task_name"]
                }
            }
        }),
    ]
}

fn run_schtasks(args: &[&str]) -> Result<String, String> {
    let mut cmd = Command::new("schtasks");
    cmd.args(args);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    
    let output = cmd.output().map_err(|e| format!("无法启动 schtasks: {e}"))?;
    
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    
    if output.status.success() {
        Ok(stdout)
    } else {
        Err(format!("schtasks 错误: {}", if stderr.is_empty() { stdout } else { stderr }))
    }
}

pub fn execute(name: &str, args: &Value) -> String {
    match name {
        "schedule_create_task" => {
            let task_name = args.get("task_name").and_then(Value::as_str).unwrap_or("");
            let command = args.get("command").and_then(Value::as_str).unwrap_or("");
            let schedule = args.get("schedule").and_then(Value::as_str).unwrap_or("daily");
            let time = args.get("time").and_then(Value::as_str).unwrap_or("09:00");
            
            if task_name.is_empty() || command.is_empty() {
                return json!({ "ok": false, "error": "需要 task_name 和 command 参数" }).to_string();
            }
            
            // 构建 schtasks 命令
            let full_task_name = format!("EnergyMind\\{}", task_name);
            let mut sch_args = vec![
                "/Create",
                "/TN", &full_task_name,
                "/TR", command,
                "/SC", schedule,
                "/ST", time,
                "/F", // 强制创建，覆盖已存在任务
            ];
            
            // 如果是 weekly，添加 /D 参数指定星期几
            let days_joined = if schedule == "weekly" {
                args.get("days")
                    .and_then(Value::as_array)
                    .map(|days| {
                        days.iter()
                            .filter_map(|d| d.as_str())
                            .collect::<Vec<_>>()
                            .join(",")
                    })
                    .filter(|joined| !joined.is_empty())
            } else {
                None
            };
            if let Some(days_joined) = &days_joined {
                sch_args.push("/D");
                sch_args.push(days_joined);
            }
            
            match run_schtasks(&sch_args) {
                Ok(output) => json!({
                    "ok": true,
                    "task_name": full_task_name,
                    "message": "定时任务创建成功",
                    "output": output
                }).to_string(),
                Err(e) => json!({ "ok": false, "error": e }).to_string(),
            }
        }
        
        "schedule_list_tasks" => {
            match run_schtasks(&["/Query", "/TN", "EnergyMind", "/FO", "LIST"]) {
                Ok(output) => {
                    // 解析输出，提取任务信息
                    let tasks: Vec<Value> = output.lines()
                        .filter(|line| line.contains("TaskName") || line.contains("任务名"))
                        .map(|line| {
                            let name = line.split_whitespace().last().unwrap_or("").to_string();
                            json!({ "name": name })
                        })
                        .collect();
                    
                    json!({
                        "ok": true,
                        "count": tasks.len(),
                        "tasks": tasks,
                        "raw_output": output
                    }).to_string()
                }
                Err(e) => json!({ "ok": false, "error": e }).to_string(),
            }
        }
        
        "schedule_delete_task" => {
            let task_name = args.get("task_name").and_then(Value::as_str).unwrap_or("");
            if task_name.is_empty() {
                return json!({ "ok": false, "error": "需要 task_name 参数" }).to_string();
            }
            
            let full_task_name = format!("EnergyMind\\{}", task_name);
            
            match run_schtasks(&["/Delete", "/TN", &full_task_name, "/F"]) {
                Ok(output) => json!({
                    "ok": true,
                    "task_name": full_task_name,
                    "message": "定时任务删除成功",
                    "output": output
                }).to_string(),
                Err(e) => json!({ "ok": false, "error": e }).to_string(),
            }
        }
        
        other => json!({ "ok": false, "error": format!("未知工具: {other}") }).to_string(),
    }
}
