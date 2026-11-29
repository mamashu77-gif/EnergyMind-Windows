use crate::settings::Settings;
use crate::{charts, dynamic_skills, files, lark, lark_docs, mail, mcp, office, organize, schedule, sync, vision};
use serde::Serialize;
use serde_json::Value;

use crate::dynamic_skills::ORGANIZER_BUNDLE_ID;

const ORGANIZER_DISPLAY_NAME: &str = "工程文件整理（PCB/PCBA 发板资料）";

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SkillInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub tools: Vec<String>,
    pub detail: Option<String>,
    pub version: String,
    pub source: String,
    pub triggers: Vec<String>,
}

fn skill(id: &str, name: &str, description: &str, tools: &[&str], detail: Option<&str>) -> SkillInfo {
    SkillInfo {
        id: id.to_string(),
        name: name.to_string(),
        description: description.to_string(),
        tools: tools.iter().map(|tool| tool.to_string()).collect(),
        detail: detail.map(|s| s.to_string()),
        version: "1.0.0".to_string(),
        source: "builtin".to_string(),
        triggers: Vec::new(),
    }
}

pub fn list() -> Vec<SkillInfo> {
    vec![
        skill(
            "feishu",
            "飞书",
            "查日历、搜消息、找群聊，以及发消息 / 回复消息",
            &[
                "lark_calendar_agenda",
                "lark_search_messages",
                "lark_search_chats",
                "lark_list_chats",
                "lark_send_message",
                "lark_reply_message",
                "lark_docs_list",
                "lark_docs_read",
                "lark_docs_create",
                "lark_wiki_search",
                "lark_wiki_read",
                "lark_bitable_list",
                "lark_bitable_create_record",
                "lark_task_create",
                "lark_task_list",
            ],
            None,
        ),
        skill(
            "office",
            "文档生成",
            "生成可编辑的 Excel / Word / PowerPoint，保存到「文档\\EnergyMind」",
            &["office_create_excel", "office_create_word", "office_create_ppt"],
            Some(r#"# 文档生成技能

## 功能
生成可编辑的 Office 文档，保存到用户目录。

## 支持格式
- **Excel** (.xlsx)：数据清单、排期、统计表
- **Word** (.docx)：报告、纪要、方案
- **PowerPoint** (.pptx)：汇报、演示

## 输出位置
文档保存到 `文档\EnergyMind` 目录。

## 使用方式
直接告诉 AI 你需要什么文档，例如：
- "帮我生成一个项目排期 Excel"
- "写一份周报 Word 文档"
- "做一个产品介绍的 PPT"
"#),
        ),
        skill(
            "mail",
            "邮件",
            "读取本机 Outlook 收件箱、查看附件，并生成回复草稿",
            &["mail_list_inbox", "mail_read_message", "mail_reply_draft"],
            Some(r#"# 邮件技能

## 功能
读取本机 Outlook 邮件，生成回复草稿。

## 前提条件
- 本机已安装 Outlook
- 已配置邮箱账号

## 工具说明
- `mail_list_inbox`：列出收件箱最近邮件
- `mail_read_message`：读取指定邮件正文和附件
- `mail_reply_draft`：生成回复草稿（不会发送）

## 注意
回复草稿保存在 Outlook 草稿箱，需手动发送。
"#),
        ),
        skill(
            "organizer",
            "工程文件整理",
            "按已确认样例整理 PCB/PCBA 物料资料：先预览分类与重命名计划，确认后复制副本",
            &["files_preview_organize", "files_apply_organize"],
            Some(r#"# 工程文件整理技能

## 功能
按已确认的工程文件样例整理 PCB/PCBA 物料资料，预览分类、复制及重命名。

## 规则
只依据路径、文件名和目录结构，不打开、解析或修改文档内容。默认生成独立副本，不移动、删除或覆盖来源。

## 已验证样例
输入为物料目录，如 `530.0166804(C)`，其下一个板卡目录。完整板卡名为板卡目录名，板卡简称取第一个左括号前文本，物料编码取物料目录末尾版本括号前文本。

## 文件映射规则
- 保留 `SCH&PCB` 整个目录
- 创建工程文件目录：同名 `xls` 到 `BOM`
- `cam.dxf` 到 `DXF` 并改名为完整板卡名 `.dxf`
- `GBR.rar` 分别复制到 `PCBA试做资料/GBR` 和 `PCB打样`，改为完整板卡名 `_GBR.rar`
- `丝印.PDF` 到 `PCBA试做资料/丝印` 并加完整板卡名前缀
- `Pick Place for ...txt` 到 `PCBA试做资料/坐标`，保留原名
- `工艺说明.txt` 到 `PCB打样`，改为板卡简称 `工艺说明.txt`
- `PCB.PDF` 分别到 `PDF` 和 `认证`，改为完整板卡名 `_PCB.PDF`
- `SCH.PDF` 到 `PDF`，`SCH认证.PDF` 到 `认证`，均加完整板卡名和下划线
- `规格书 封面.doc` 和 `规格书.pdf` 到 `TO DCC`，均加物料编码及空格前缀

## 操作流程
1. 先用 `files_preview_organize` 预览整理计划
2. 确认无误后，用 `files_apply_organize` 执行

## 异常处理
资料缺失不阻断：按现有资料照常输出，在对应叶子目录名后标注缺失项，格式如 `TO DCC (缺规格书封面、规格书PDF)`；缺失跨两个及以上子目录时，顶层 `工程文件` 名后追加汇总，如 `工程文件 (缺PDF-原理图PDF、认证-SCH认证)`；整组缺失时也创建带标注的空目录。执行后必须在对话中列出 missing 与 annotated_folders。多候选、未知文件、命名不符、多个板卡、目标冲突时才暂停并向需求方逐项提问，不自行猜测。
"#),
        ),
        skill(
            "charts",
            "数据分析",
            "分析 CSV/Excel 数据，生成统计信息和图表，对比测试波形定位异常",
            &["charts_analyze_data", "charts_compare_waveforms"],
            Some(r#"# 数据分析技能

## 功能
分析研发数据，生成统计信息和可视化图表。

## 工具说明
- ：分析单个数据文件，生成统计信息和图表
- ：对比多个波形文件，定位异常时段

## 支持格式
- CSV 文件
- Excel 文件 (.xlsx, .xls)

## 图表类型
- **line**：折线图（适合时间序列数据）
- **bar**：柱状图（适合数据对比）
- **hist**：直方图（适合数据分布）

## 输出
- 统计信息（均值、标准差、最值等）
- 图表文件（PNG 格式，保存到文档目录）
- 异常点标记（对比波形时）

## 使用场景
- 对比测试波形，定位异常时段
- 汇总 Excel 或 CSV 数据并出图
- 分析传感器数据趋势
"#),
        ),
        skill(
            "schedule",
            "定时任务",
            "创建 Windows 定时任务，定期执行脚本或命令",
            &["schedule_create_task", "schedule_list_tasks", "schedule_delete_task"],
            Some(r#"# 定时任务技能

## 功能
创建和管理 Windows 定时任务（Task Scheduler）。

## 工具说明
- ：创建定时任务
- ：列出 EnergyMind 相关任务
- ：删除定时任务

## 使用场景
- 每周五汇总质量记录
- 每日自动生成报告
- 定期数据备份

## 注意
- 任务创建后可在 Windows 任务计划程序中查看
- 所有任务以 "EnergyMind" 为前缀
- 删除任务需要确认任务名称
"#),
        ),
        skill(
            "vision",
            "图片分析",
            "发送 PNG 图片给 vision 模型识别内容，支持多图对比",
            &["vision_analyze_image", "vision_compare_images"],
            Some(r#"# 图片分析技能

## 功能
发送图片给 vision 模型进行内容识别和分析。

## 工具说明
- ：分析单张图片
- ：对比多张图片（最多 4 张）

## 限制
- 只支持 PNG 格式
- 单张图片最大 3MB
- 图片尺寸最大 2000x2000
- 最多同时对比 4 张图片

## 使用场景
- 识别截图内容
- 对比设计稿差异
- 分析图表数据
"#),
        ),
        skill(
            "mcp",
            "MCP 服务器",
            "连接 Model Context Protocol 服务器，调用远程工具",
            &["mcp_list_servers", "mcp_add_server", "mcp_remove_server", "mcp_call_tool"],
            Some(r#"# MCP 服务器技能

## 功能
连接 MCP (Model Context Protocol) 服务器，调用远程工具。

## 工具说明
- ：列出已配置的服务器
- ：添加服务器配置
- ：移除服务器配置
- ：调用服务器上的工具

## 认证方式
- **none**：无认证
- **bearer**：Bearer Token
- **oauth**：OAuth 2.0（暂未实现）

## 使用场景
- 连接企业内部 MCP 服务
- 调用远程数据源
- 集成第三方工具
"#),
        ),
        skill(
            "sync",
            "云同步",
            "通过 OneDrive 同步 EnergyMind 数据，实现多设备数据共享",
            &["sync_status", "sync_set_folder", "sync_export_data", "sync_import_data"],
            Some(r#"# 云同步技能

## 功能
通过 OneDrive 同步 EnergyMind 数据，实现多设备数据共享。

## 工具说明
- ：检查同步状态
- ：设置同步文件夹
- ：导出数据到 OneDrive
- ：从 OneDrive 导入数据

## 原理
利用 Windows 自带的 OneDrive 文件同步功能，将 EnergyMind 数据保存到 OneDrive 文件夹，自动同步到云端。

## 注意
- 需要本机已登录 OneDrive
- 同步由 Windows 自动完成，可能有延迟
- 导入数据时可以选择合并或覆盖
"#),
        ),
        skill(
            "files",
            "文件工具",
            "列出目录、读取、写入、编辑文件，让 AI 自主管理本地文件",
            &["files_list_directory", "files_read_file", "files_write_file", "files_edit_file"],
            Some(r#"# 文件工具技能

## 功能
让 AI 能够探索本地文件系统，读取目录结构和文件内容。

## 工具说明
- `files_list_directory`：列出指定目录的文件和子目录
- `files_read_file`：读取文本文件内容（限制 100KB）
- `files_write_file`：写入文本文件（需要用户确认）
- `files_edit_file`：查找并替换文件内容（需要用户确认）

## 安全限制
- 写入和编辑前必须经用户确认
- 读取文件大小限制 100KB
- 二进制文件返回提示而非内容

## 使用场景
- 让 AI 分析目录结构
- 读取配置文件、代码文件
- 查看日志文件内容
"#),
        ),
    ]
}

pub fn tool_definitions(disabled: &[String]) -> Vec<Value> {
    let mut tools = Vec::new();
    if !disabled.iter().any(|id| id == "feishu") {
        tools.extend(lark::tool_definitions());
        tools.extend(lark_docs::tool_definitions());
    }
    if !disabled.iter().any(|id| id == "office") {
        tools.extend(office::tool_definitions());
    }
    if !disabled.iter().any(|id| id == "mail") {
        tools.extend(mail::tool_definitions());
    }
    if !disabled.iter().any(|id| id == "organizer") {
        tools.extend(organize::tool_definitions());
    }
    if !disabled.iter().any(|id| id == "charts") {
        tools.extend(charts::tool_definitions());
    }
    if !disabled.iter().any(|id| id == "schedule") {
        tools.extend(schedule::tool_definitions());
    }
    if !disabled.iter().any(|id| id == "vision") {
        tools.extend(vision::tool_definitions());
    }
    if !disabled.iter().any(|id| id == "mcp") {
        tools.extend(mcp::tool_definitions());
    }
    if !disabled.iter().any(|id| id == "sync") {
        tools.extend(sync::tool_definitions());
    }
    if !disabled.iter().any(|id| id == "files") {
        tools.extend(files::tool_definitions());
    }
    tools.push(serde_json::json!({
        "type": "function",
        "function": {
            "name": "skill_read",
            "description": "读取一个技能的完整说明、步骤、报告模板和版本列表。执行技能前必须先调用，不要凭记忆编造流程。",
            "parameters": {
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "技能 ID" }
                },
                "required": ["id"]
            }
        }
    }));
    tools.push(serde_json::json!({
        "type": "function",
        "function": {
            "name": "skill_save",
            "description": "把本次对话中形成的新流程保存为技能。只用于新技能沉淀；加载或更新已有完整技能包时改用 skill_import，不能覆盖内置技能。需要用户确认。",
            "parameters": {
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "可选，技能 ID，小写字母/数字/连字符" },
                    "name": { "type": "string", "description": "技能名称" },
                    "description": { "type": "string", "description": "一句话说明技能用途和适用场景" },
                    "triggers": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "触发词，例如：投诉、客诉"
                    },
                    "steps": { "type": "string", "description": "可复用的操作步骤，Markdown，含检查项和注意事项" },
                    "template": { "type": "string", "description": "可选，报告/交付物模板 Markdown" },
                    "tools": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "执行该技能需要用到的工具名"
                    }
                },
                "required": ["name", "description", "steps"]
            }
        }
    }));
    tools.push(serde_json::json!({
        "type": "function",
        "function": {
            "name": "skill_import",
            "description": "从本地文件夹导入或更新完整技能包（SKILL.md、scripts、rules、references）。当用户要求加载、重载或更新某个本地技能包时调用。需要用户确认。",
            "parameters": {
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "技能目录或其上级目录的绝对路径；目录内需有 SKILL.md"
                    },
                    "replace": {
                        "type": "boolean",
                        "description": "同名技能已存在时是否替换；默认 false"
                    }
                },
                "required": ["path"]
            }
        }
    }));
    let hidden_dynamic_ids: Vec<String> = list()
        .into_iter()
        .map(|skill| skill.id)
        .chain(std::iter::once(ORGANIZER_BUNDLE_ID.to_string()))
        .collect();
    tools.extend(dynamic_skills::tool_definitions_except(
        disabled,
        &hidden_dynamic_ids,
    ));
    tools
}

pub fn execute(name: &str, args: &Value, settings: &Settings) -> String {
    if name.starts_with("lark_docs_") || name.starts_with("lark_wiki_") || name.starts_with("lark_bitable_") || name.starts_with("lark_minutes_") || name.starts_with("lark_task_") {
        lark_docs::execute(name, args, &settings.lark_cli)
    } else if name.starts_with("lark_") {
        lark::execute(name, args, &settings.lark_cli)
    } else if name.starts_with("office_") {
        office::execute(name, args)
    } else if name.starts_with("mail_") {
        mail::execute(name, args)
    } else if name.starts_with("charts_") {
        charts::execute(name, args)
    } else if name.starts_with("schedule_") {
        schedule::execute(name, args)
    } else if name.starts_with("vision_") {
        vision::execute(name, args)
    } else if name.starts_with("mcp_") {
        mcp::execute(name, args)
    } else if name.starts_with("sync_") {
        sync::execute(name, args)
    } else if name.starts_with("files_") {
        if name == "files_preview_organize" || name == "files_apply_organize" {
            organize::execute(name, args)
        } else {
            files::execute(name, args)
        }
    } else if name == "skill_read" {
        let id = args.get("id").and_then(Value::as_str).unwrap_or("").trim();
        if id.is_empty() {
            serde_json::json!({ "ok": false, "error": "需要 id 参数" }).to_string()
        } else if id == "organizer" || id == ORGANIZER_BUNDLE_ID {
            if let Some(bundle) = dynamic_skills::load_dynamic_skills()
                .into_iter()
                .find(|skill| skill.id == ORGANIZER_BUNDLE_ID)
            {
                let extra = crate::skill_store::read_skill(ORGANIZER_BUNDLE_ID).ok();
                serde_json::json!({
                    "ok": true,
                    "id": "organizer",
                    "name": ORGANIZER_DISPLAY_NAME,
                    "version": bundle.version,
                    "description": bundle.description,
                    "triggers": bundle.triggers,
                    "instructions": bundle.detail.unwrap_or_default(),
                    "references": extra.as_ref().map(|skill| skill.references.clone()).unwrap_or_default(),
                    "versions": extra.as_ref().map(|skill| skill.versions.clone()).unwrap_or_default(),
                    "tools": ["files_preview_organize", "files_apply_organize"],
                })
                .to_string()
            } else if let Some(skill) = list().into_iter().find(|skill| skill.id == "organizer") {
                serde_json::json!({
                    "ok": true,
                    "id": skill.id,
                    "name": skill.name,
                    "version": skill.version,
                    "description": skill.description,
                    "triggers": skill.triggers,
                    "instructions": skill.detail.unwrap_or_default(),
                    "references": [],
                    "versions": [],
                    "tools": skill.tools,
                })
                .to_string()
            } else {
                serde_json::json!({ "ok": false, "error": "技能不存在: organizer" }).to_string()
            }
        } else if let Some(skill) = list().into_iter().find(|skill| skill.id == id) {
            serde_json::json!({
                "ok": true,
                "id": skill.id,
                "name": skill.name,
                "version": skill.version,
                "description": skill.description,
                "triggers": skill.triggers,
                "instructions": skill.detail.unwrap_or_default(),
                "references": [],
                "versions": [],
                "tools": skill.tools,
            })
            .to_string()
        } else {
            match crate::skill_store::read_skill(id) {
                Ok(skill) => serde_json::json!({
                    "ok": true,
                    "id": skill.id,
                    "name": skill.name,
                    "version": skill.version,
                    "description": skill.description,
                    "triggers": skill.triggers,
                    "instructions": skill.instructions,
                    "references": skill.references,
                    "versions": skill.versions,
                })
                .to_string(),
                Err(local_error) => {
                    serde_json::json!({ "ok": false, "error": local_error }).to_string()
                }
            }
        }
    } else if name == "skill_save" {
        match serde_json::from_value::<crate::skill_store::SkillDraft>(args.clone()) {
            Ok(draft) => match crate::skill_store::save_skill(&draft) {
                Ok(saved) => serde_json::json!({
                    "ok": true,
                    "id": saved.id,
                    "version": saved.version,
                    "path": saved.path,
                    "created": saved.created,
                    "message": format!("技能已保存（v{}），下次可直接复用", saved.version),
                })
                .to_string(),
                Err(e) => serde_json::json!({ "ok": false, "error": e }).to_string(),
            },
            Err(e) => serde_json::json!({
                "ok": false,
                "error": format!("参数不合法: {e}"),
            })
            .to_string(),
        }
    } else if name == "skill_import" {
        let path = args.get("path").and_then(Value::as_str).unwrap_or("").trim();
        if path.is_empty() {
            serde_json::json!({ "ok": false, "error": "需要 path 参数" }).to_string()
        } else {
            let replace = args
                .get("replace")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            match crate::skill_store::default_store()
                .import(std::path::Path::new(path), replace)
            {
                Ok(saved) => serde_json::json!({
                    "ok": true,
                    "id": saved.id,
                    "name": saved.name,
                    "version": saved.version,
                    "path": saved.path,
                    "replaced": saved.replaced,
                    "message": format!(
                        "技能包已{}（{}，v{}）",
                        if saved.replaced { "更新" } else { "导入" },
                        saved.id,
                        saved.version
                    ),
                })
                .to_string(),
                Err(e) => serde_json::json!({ "ok": false, "error": e }).to_string(),
            }
        }
    } else if let Some(tool) = dynamic_skills::find_tool(name) {
        dynamic_skills::execute_dynamic_tool(&tool, args)
    } else {
        format!("未知工具: {name}")
    }
}

#[tauri::command]
pub fn list_skills() -> Vec<SkillInfo> {
    list_with_dynamic()
}

pub fn list_with_dynamic() -> Vec<SkillInfo> {
    let mut skills = list();

    let builtin_ids: Vec<String> = skills.iter().map(|skill| skill.id.clone()).collect();
    for ds in dynamic_skills::load_dynamic_skills() {
        if ds.id == ORGANIZER_BUNDLE_ID {
            if let Some(organizer) = skills.iter_mut().find(|skill| skill.id == "organizer") {
                organizer.name = ORGANIZER_DISPLAY_NAME.to_string();
                organizer.description = ds.description;
                organizer.detail = ds.detail;
                organizer.version = ds.version;
                organizer.source = ds.source;
                organizer.triggers = ds.triggers;
                organizer.tools = vec![
                    "files_preview_organize".to_string(),
                    "files_apply_organize".to_string(),
                ];
                continue;
            }
        }
        if builtin_ids.contains(&ds.id) {
            continue;
        }
        skills.push(SkillInfo {
            id: ds.id,
            name: ds.name,
            description: ds.description,
            tools: ds.tools.iter().map(|t| t.name.clone()).collect(),
            detail: ds.detail,
            version: ds.version,
            source: ds.source,
            triggers: ds.triggers,
        });
    }
    
    skills
}

#[tauri::command]
pub fn skill_versions(id: String) -> Vec<String> {
    let target = if id == "organizer" {
        ORGANIZER_BUNDLE_ID
    } else {
        id.as_str()
    };
    crate::skill_store::skill_versions(target)
}

#[tauri::command]
pub fn restore_skill_version(id: String, version: String) -> Result<String, String> {
    let target = if id == "organizer" {
        ORGANIZER_BUNDLE_ID
    } else {
        id.as_str()
    };
    crate::skill_store::restore_skill_version(target, &version).map(|saved| saved.version)
}

#[tauri::command]
pub fn import_skill(
    path: String,
    replace: bool,
) -> Result<crate::skill_store::ImportedSkill, String> {
    crate::skill_store::default_store().import(std::path::Path::new(&path), replace)
}

pub fn is_builtin_id(id: &str) -> bool {
    list().iter().any(|skill| skill.id == id)
}

fn short(text: &str, limit: usize) -> String {
    let trimmed = text.trim();
    if trimmed.chars().count() <= limit {
        return trimmed.to_string();
    }
    let head: String = trimmed.chars().take(limit).collect();
    format!("{head}…")
}

pub fn index_prompt(disabled: &[String]) -> String {
    let mut out = String::from("## 技能使用\n");
    out.push_str(
        "执行已有技能前，先调用 skill_read(id) 读取完整步骤、模板和约束，再按步骤执行；不要凭记忆编造流程。\n",
    );

    let skills = list_with_dynamic();
    let enabled: Vec<&SkillInfo> = skills
        .iter()
        .filter(|s| !disabled.iter().any(|id| id == &s.id))
        .collect();
    if !enabled.is_empty() {
        out.push_str("\n可用技能：\n");
        for skill in enabled.iter().take(30) {
            let triggers = if skill.triggers.is_empty() {
                String::new()
            } else {
                format!("；触发词：{}", skill.triggers.join("、"))
            };
            out.push_str(&format!(
                "- {} | {} | {}{}\n",
                skill.id,
                skill.name,
                short(&skill.description, 80),
                triggers
            ));
        }
    }

    out.push_str(
        "\n当用户要求加载、重载或更新本地技能包时，调用 skill_import(path, replace)，导入完整目录（含 SKILL.md、scripts、rules）。不要用 skill_save 更新内置技能或已有技能包。\n\
         当用户要求把本次新流程保存为技能时，才调用 skill_save，参数包括 name、description、triggers、steps、template、tools。\n",
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "energymind-test-{}-{tag}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn dynamic_skill_should_be_listed_and_exposed() {
        let _guard = ENV_LOCK.lock().unwrap();
        let root = temp_dir("skills");
        let skill_dir = root.join("complaint-handling");
        std::fs::create_dir_all(&skill_dir).unwrap();
        std::fs::create_dir_all(skill_dir.join("scripts")).unwrap();
        std::fs::write(
            skill_dir.join("SKILL.md"),
            "---\nname: 投诉处理\nversion: 1.0.0\ndescription: 处理客户投诉并输出核对报告\ntriggers: 投诉,客诉\n---\n\n## 步骤\n1. 记录投诉\n2. 核对模板\n",
        )
        .unwrap();
        std::fs::write(skill_dir.join("scripts/handle.py"), "print('ok')").unwrap();

        unsafe { std::env::set_var("ENERGYMIND_SKILLS_DIR", &root) };
        let skills = list_with_dynamic();
        let names: Vec<&str> = skills.iter().map(|s| s.id.as_str()).collect();
        assert!(
            names.contains(&"complaint-handling"),
            "dynamic skill not listed: {names:?}"
        );

        let defs = tool_definitions(&[]);
        assert!(
            defs.iter()
                .any(|d| d["function"]["name"] == "skill_read"),
            "skill_read tool is missing"
        );
        assert!(
            defs.iter()
                .any(|d| d["function"]["name"] == "complaint-handling_handle"),
            "ordinary dynamic script tool should stay exposed"
        );
        assert_eq!(
            execute(
                "complaint-handling_handle",
                &serde_json::json!({}),
                &Settings::default(),
            )
            .trim(),
            "ok"
        );
        let prompt = index_prompt(&[]);
        assert!(prompt.contains("complaint-handling"));
        assert!(prompt.contains("投诉"));

        unsafe { std::env::remove_var("ENERGYMIND_SKILLS_DIR") };
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn organizer_bundle_overrides_builtin_metadata_and_script() {
        let _guard = ENV_LOCK.lock().unwrap();
        let root = temp_dir("organizer-bundle");

        let fake = root.join("organizer");
        std::fs::create_dir_all(&fake).unwrap();
        std::fs::write(
            fake.join("SKILL.md"),
            "---\nid: organizer\nname: 旧动态说明\nversion: 9.9.9\ndescription: fake\n---\n假更新\n",
        )
        .unwrap();

        let bundle = root.join(ORGANIZER_BUNDLE_ID);
        std::fs::create_dir_all(bundle.join("scripts")).unwrap();
        std::fs::create_dir_all(bundle.join("rules")).unwrap();
        std::fs::create_dir_all(bundle.join("references")).unwrap();
        std::fs::write(
            bundle.join("SKILL.md"),
            "---\nid: engineering-file-organizer\nname: 工程文件整理包\nversion: 2.0.0\ndescription: 新版规则\n---\n新版规则：支持全角括号和 zip。\n",
        )
        .unwrap();
        std::fs::write(
            bundle.join("scripts/organize.py"),
            "import json, sys\nprint(json.dumps({'argv': sys.argv[1:]}, ensure_ascii=False))",
        )
        .unwrap();
        std::fs::write(bundle.join("rules/departments.json"), "{\"rules\":[]}").unwrap();
        std::fs::write(
            bundle.join("references/report-template.md"),
            "# 整理报告\n",
        )
        .unwrap();

        unsafe { std::env::set_var("ENERGYMIND_SKILLS_DIR", &root) };
        let skills = list_with_dynamic();
        let organizers: Vec<&SkillInfo> = skills.iter().filter(|s| s.id == "organizer").collect();
        assert_eq!(organizers.len(), 1, "organizer should not be duplicated");
        assert_eq!(organizers[0].name, ORGANIZER_DISPLAY_NAME);
        assert_eq!(organizers[0].version, "2.0.0");
        assert_eq!(organizers[0].source, "local");
        assert!(organizers[0].description.contains("新版规则"));
        assert_eq!(
            organizers[0].tools,
            vec![
                "files_preview_organize".to_string(),
                "files_apply_organize".to_string()
            ]
        );
        assert!(!skills.iter().any(|s| s.id == ORGANIZER_BUNDLE_ID));
        assert!(dynamic_skills::find_organizer_script().is_some());

        let read = execute(
            "skill_read",
            &serde_json::json!({ "id": "organizer" }),
            &Settings::default(),
        );
        assert!(read.contains("全角括号和 zip"), "unexpected skill_read: {read}");
        let read_json: Value = serde_json::from_str(&read).unwrap();
        assert_eq!(read_json["id"], "organizer");
        assert_eq!(read_json["name"], ORGANIZER_DISPLAY_NAME);
        assert_eq!(read_json["version"], "2.0.0");
        assert_eq!(read_json["references"][0]["name"], "report-template.md");
        assert!(read_json["references"][0]["content"]
            .as_str()
            .unwrap()
            .contains("整理报告"));

        let read_bundle = execute(
            "skill_read",
            &serde_json::json!({ "id": ORGANIZER_BUNDLE_ID }),
            &Settings::default(),
        );
        let read_bundle_json: Value = serde_json::from_str(&read_bundle).unwrap();
        assert_eq!(read_bundle_json["id"], "organizer");
        assert_eq!(read_bundle_json["name"], ORGANIZER_DISPLAY_NAME);

        let versions = skill_versions("organizer".to_string());
        assert_eq!(versions, vec!["2.0.0".to_string()]);
        assert_eq!(
            restore_skill_version("organizer".to_string(), "2.0.0".to_string()).unwrap(),
            "2.0.0"
        );

        let defs = tool_definitions(&[]);
        assert!(
            !defs
                .iter()
                .any(|d| d["function"]["name"] == "engineering-file-organizer_organize"),
            "duplicate organizer tool should stay hidden"
        );
        let count_tool = |name: &str| {
            defs.iter()
                .filter(|d| d["function"]["name"] == name)
                .count()
        };
        assert_eq!(count_tool("files_preview_organize"), 1);
        assert_eq!(count_tool("files_apply_organize"), 1);

        let disabled = tool_definitions(&["organizer".to_string()]);
        assert!(
            !disabled
                .iter()
                .any(|d| d["function"]["name"] == "files_preview_organize"),
            "disabling organizer should hide preview tool"
        );
        assert!(
            !disabled
                .iter()
                .any(|d| d["function"]["name"] == "files_apply_organize"),
            "disabling organizer should hide apply tool"
        );

        let preview: Value = serde_json::from_str(&execute(
            "files_preview_organize",
            &serde_json::json!({
                "source": "C:\\source",
                "output": "C:\\output"
            }),
            &Settings::default(),
        ))
        .unwrap();
        assert_eq!(
            preview["argv"],
            serde_json::json!(["C:\\source", "C:\\output"])
        );

        let apply: Value = serde_json::from_str(&execute(
            "files_apply_organize",
            &serde_json::json!({
                "source": "C:\\source",
                "output": "C:\\output"
            }),
            &Settings::default(),
        ))
        .unwrap();
        assert_eq!(
            apply["argv"],
            serde_json::json!(["C:\\source", "C:\\output", "--apply"])
        );

        let legacy: Value = serde_json::from_str(&execute(
            "engineering-file-organizer_organize",
            &serde_json::json!({
                "source": "C:\\source",
                "output": "C:\\output",
                "apply": true,
                "strict": true
            }),
            &Settings::default(),
        ))
        .unwrap();
        assert_eq!(
            legacy["argv"],
            serde_json::json!([
                "C:\\source",
                "C:\\output",
                "--apply",
                "--strict"
            ])
        );

        unsafe { std::env::remove_var("ENERGYMIND_SKILLS_DIR") };
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn files_write_file_should_route_to_files_module() {
        let dir = temp_dir("route");
        let file = dir.join("a.txt");
        let out = execute(
            "files_write_file",
            &serde_json::json!({
                "path": file.to_string_lossy(),
                "content": "hello"
            }),
            &Settings::default(),
        );
        assert!(!out.contains("未知工具"), "wrong route: {out}");
        assert!(file.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
