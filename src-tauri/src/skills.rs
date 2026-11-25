use crate::settings::Settings;
use crate::{charts, dynamic_skills, files, lark, lark_docs, mail, mcp, office, organize, schedule, sync, vision};
use serde::Serialize;
use serde_json::Value;

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SkillInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub tools: Vec<String>,
    pub detail: Option<String>,
}

fn skill(id: &str, name: &str, description: &str, tools: &[&str], detail: Option<&str>) -> SkillInfo {
    SkillInfo {
        id: id.to_string(),
        name: name.to_string(),
        description: description.to_string(),
        tools: tools.iter().map(|tool| tool.to_string()).collect(),
        detail: detail.map(|s| s.to_string()),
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
遇到缺失、多候选、未知文件、命名不符、多个板卡、目标冲突或任何无法确认的问题，暂停并向需求方逐项提问，不自行猜测。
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

## 安全限制
- 只能读取，不能写入或删除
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
        if name == "files_list_directory" || name == "files_read_file" {
            files::execute(name, args)
        } else {
            organize::execute(name, args)
        }
    } else {
        format!("未知工具: {name}")
    }
}

#[tauri::command]
pub fn list_skills() -> Vec<SkillInfo> {
    list()
}

pub fn list_with_dynamic() -> Vec<SkillInfo> {
    let mut skills = list();
    
    // 加载动态技能
    let dynamic = dynamic_skills::load_dynamic_skills();
    for ds in dynamic {
        skills.push(SkillInfo {
            id: ds.id,
            name: ds.name,
            description: ds.description,
            tools: ds.tools.iter().map(|t| t.name.clone()).collect(),
            detail: ds.detail,
        });
    }
    
    skills
}
