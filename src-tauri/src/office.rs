use crate::runner;
use crate::scripts::OFFICE_PY;
use serde_json::{json, Value};
use std::path::PathBuf;

const SCRIPT: &str = OFFICE_PY;

pub fn tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "type": "function",
            "function": {
                "name": "office_create_excel",
                "description": "生成可编辑的 Excel 表格（.xlsx）并保存到本地，返回文件绝对路径。适合数据清单、排期、统计表。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "file_name": { "type": "string", "description": "文件名，如 项目排期.xlsx，不带路径" },
                        "sheets": {
                            "type": "array",
                            "description": "工作表列表",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "name": { "type": "string", "description": "工作表名" },
                                    "headers": { "type": "array", "items": { "type": "string" }, "description": "表头" },
                                    "rows": {
                                        "type": "array",
                                        "description": "数据行，每行是单元格数组",
                                        "items": { "type": "array", "items": { "type": ["string", "number", "boolean", "null"] } }
                                    }
                                },
                                "required": ["name", "headers", "rows"]
                            }
                        }
                    },
                    "required": ["file_name", "sheets"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "office_create_word",
                "description": "生成可编辑的 Word 文档（.docx）并保存到本地，返回文件绝对路径。适合报告、纪要、方案。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "file_name": { "type": "string", "description": "文件名，如 周报.docx" },
                        "title": { "type": "string", "description": "文档大标题" },
                        "blocks": {
                            "type": "array",
                            "description": "正文块，按顺序渲染",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "type": {
                                        "type": "string",
                                        "enum": ["heading", "paragraph", "bullets", "table"],
                                        "description": "块类型"
                                    },
                                    "text": { "type": "string", "description": "heading / paragraph 的文本" },
                                    "level": { "type": "integer", "description": "标题级别 1-3" },
                                    "items": { "type": "array", "items": { "type": "string" }, "description": "bullets 的条目" },
                                    "headers": { "type": "array", "items": { "type": "string" }, "description": "table 表头" },
                                    "rows": {
                                        "type": "array",
                                        "items": { "type": "array", "items": { "type": ["string", "number", "boolean", "null"] } }
                                    }
                                },
                                "required": ["type"]
                            }
                        }
                    },
                    "required": ["file_name", "blocks"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "office_create_ppt",
                "description": "生成可编辑的 PowerPoint（.pptx）并保存到本地，返回文件绝对路径。适合汇报、方案演示。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "file_name": { "type": "string", "description": "文件名，如 项目汇报.pptx" },
                        "title": { "type": "string", "description": "封面标题" },
                        "subtitle": { "type": "string", "description": "封面副标题" },
                        "slides": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "title": { "type": "string" },
                                    "bullets": { "type": "array", "items": { "type": "string" } }
                                },
                                "required": ["title", "bullets"]
                            }
                        }
                    },
                    "required": ["file_name", "slides"]
                }
            }
        }),
    ]
}

fn output_dir() -> PathBuf {
    let home = std::env::var("USERPROFILE").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join("Documents").join("EnergyMind")
}

pub fn execute(name: &str, args: &Value) -> String {
    let op = match name {
        "office_create_excel" => "excel",
        "office_create_word" => "word",
        "office_create_ppt" => "ppt",
        other => return format!("未知工具: {other}"),
    };

    let python = runner::find_exe("python.exe")
        .or_else(|| runner::find_exe("python"))
        .unwrap_or_else(|| PathBuf::from("python"));

    let payload = json!({
        "op": op,
        "args": args,
        "outDir": output_dir().to_string_lossy(),
    });

    let text = runner::run_script(
        &python,
        &[],
        ["--request", "--response"],
        "office_tool.py",
        SCRIPT,
        &payload,
    );
    let trimmed = text.trim();
    if serde_json::from_str::<Value>(trimmed).is_ok() {
        trimmed.to_string()
    } else {
        json!({ "ok": false, "error": trimmed }).to_string()
    }
}
