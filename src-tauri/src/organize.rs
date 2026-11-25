use crate::{dynamic_skills, runner};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

// 来自 engineering-file-organizer 技能：按已确认样例复制并重命名 PCB/PCBA 物料资料
const SCRIPT: &str = r#"#!/usr/bin/env python3
"""Conservative organizer for the approved reference naming pattern."""
import argparse, json, re, shutil
from pathlib import Path

p=argparse.ArgumentParser()
p.add_argument('source',type=Path,help='物料目录，如 530.0166804(C)')
p.add_argument('output',type=Path,help='尚不存在的输出物料目录')
p.add_argument('--apply',action='store_true')
a=p.parse_args(); src=a.source.resolve(); dst=a.output.resolve()
if not src.is_dir(): p.error('来源目录不存在')
if dst.exists() or src in dst.parents or dst in src.parents: p.error('输出必须不存在，且不能与来源互为父子目录')
material=re.fullmatch(r'(.+)\([^()]+\)',src.name)
boards=[x for x in src.iterdir() if x.name != '.DS_Store']
if not material or len(boards)!=1 or not boards[0].is_dir(): p.error('物料名称或板卡目录不符合样例，需需求方确认')
board=boards[0]; full=board.name
if '(' not in full: p.error('无法确定板卡简称，需需求方确认')
short=full.split('(',1)[0]; code=material.group(1)
eng=Path(full)/'工程文件'
files={f.name:f for f in board.iterdir() if f.is_file() and f.name != '.DS_Store'}
pick=[n for n in files if n.startswith('Pick Place for ') and n.endswith('.txt')]
xls=full+'.xls'
expected={'cam.dxf','GBR.rar',xls,'PCB.PDF','SCH.PDF','SCH认证.PDF','工艺说明.txt','规格书 封面.doc','规格书.pdf','丝印.PDF'}
if len(pick)!=1 or set(files)!=expected.union(pick): p.error('文件缺失、额外文件或坐标文件不唯一；需需求方确认：'+repr(sorted(files)))
dirs=[x.name for x in board.iterdir() if x.is_dir()]
if dirs!=['SCH&PCB']: p.error('设计目录不符合样例，需需求方确认：'+repr(dirs))
plan=[]
def add(source,relative): plan.append((source,dst/relative))
add(board/'SCH&PCB',Path(full)/'SCH&PCB')
def item(name,folder,new): add(files[name],eng/folder/new)
item(xls,'BOM',xls)
item('cam.dxf','DXF',full+'.dxf')
for folder in ['PCBA试做资料/GBR','PCB打样']: item('GBR.rar',folder,full+'_GBR.rar')
item('丝印.PDF','PCBA试做资料/丝印',full+'_丝印.PDF')
item(pick[0],'PCBA试做资料/坐标',pick[0])
item('工艺说明.txt','PCB打样',short+'工艺说明.txt')
for folder in ['PDF','认证']: item('PCB.PDF',folder,full+'_PCB.PDF')
item('SCH.PDF','PDF',full+'_SCH.PDF')
item('SCH认证.PDF','认证',full+'_SCH认证.PDF')
for n in ['规格书 封面.doc','规格书.pdf']: item(n,'TO DCC',code+' '+n)
print(json.dumps({'mode':'apply' if a.apply else 'preview','operations':[{'source':str(s),'destination':str(d),'directory':s.is_dir()} for s,d in plan]},ensure_ascii=False,indent=2))
if a.apply:
 for s,d in plan:
  d.parent.mkdir(parents=True,exist_ok=True)
  if s.is_dir(): shutil.copytree(s,d,ignore=shutil.ignore_patterns('.DS_Store'))
  else: shutil.copy2(s,d)
"#;

pub fn tool_definitions() -> Vec<Value> {
    let params = json!({
        "type": "object",
        "properties": {
            "source": { "type": "string", "description": "来源物料目录的绝对路径，目录名需符合样例，如 530.0166804(C)" },
            "output": { "type": "string", "description": "输出物料目录的绝对路径，必须尚不存在，且不能与来源互为父子目录" }
        },
        "required": ["source", "output"]
    });
    vec![
        json!({
            "type": "function",
            "function": {
                "name": "files_preview_organize",
                "description": "按已确认的工程文件样例，预览 PCB/PCBA 物料资料的分类、复制与重命名计划，不写入任何文件。只依据路径与文件名，不解析文档内容。",
                "parameters": params
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "files_apply_organize",
                "description": "用户明确确认后，按 files_preview_organize 的计划复制并重命名文件，生成独立副本，不移动、不删除、不覆盖来源。",
                "parameters": params
            }
        }),
    ]
}

fn python_exe() -> PathBuf {
    runner::find_exe("python.exe")
        .or_else(|| runner::find_exe("python"))
        .unwrap_or_else(|| PathBuf::from("python"))
}

fn run_external_organizer(script: &Path, source: &str, output: &str, apply: bool) -> String {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let mut command = Command::new(python_exe());
    command
        .arg(script)
        .arg(source)
        .arg(output)
        .env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONUTF8", "1");
    if apply {
        command.arg("--apply");
    }
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);

    match command.output() {
        Ok(result) => {
            let stdout = String::from_utf8_lossy(&result.stdout).trim().to_string();
            let stderr = String::from_utf8_lossy(&result.stderr).trim().to_string();
            if result.status.success() && !stdout.is_empty() {
                return stdout;
            }
            if let Ok(report) = serde_json::from_str::<Value>(&stdout) {
                if report.get("blocked").is_some() {
                    return stdout;
                }
            }
            let detail = if stderr.is_empty() { stdout } else { stderr };
            json!({
                "ok": false,
                "error": detail.chars().take(800).collect::<String>()
            })
            .to_string()
        }
        Err(error) => json!({
            "ok": false,
            "error": format!("无法启动技能脚本: {error}")
        })
        .to_string(),
    }
}

pub fn execute(name: &str, args: &Value) -> String {
    let apply = match name {
        "files_preview_organize" => false,
        "files_apply_organize" => true,
        other => return format!("未知工具: {other}"),
    };

    let source = args.get("source").and_then(Value::as_str).unwrap_or("").trim();
    let output = args.get("output").and_then(Value::as_str).unwrap_or("").trim();
    if source.is_empty() || output.is_empty() {
        return json!({ "ok": false, "error": "需要 source 和 output 两个目录路径" }).to_string();
    }

    if let Some(script) = dynamic_skills::find_organizer_script() {
        return run_external_organizer(&script, source, output, apply);
    }

    let mut argv = vec![source, output];
    if apply {
        argv.push("--apply");
    }

    match runner::run_script_args(&python_exe(), "organize.py", SCRIPT, &argv) {
        Ok(text) => text,
        Err(err) => json!({ "ok": false, "error": err }).to_string(),
    }
}
