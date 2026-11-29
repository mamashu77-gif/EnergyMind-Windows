use crate::{dynamic_skills, runner};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

// 来自 engineering-file-organizer 技能：按已确认样例复制并重命名 PCB/PCBA 物料资料
const SCRIPT: &str = r#"#!/usr/bin/env python3
"""Rule-based organizer for PCB release packages.

资料缺失不再阻断整批复制：按现有资料输出，并在对应叶子目录名后标注缺失项，
例如 ``TO DCC (缺规格书封面、规格书 PDF)``。整组缺失、目录内没有任何文件时，
仍创建带同样标注的空目录，让接收方直接看到缺口。
"""
from __future__ import annotations

import argparse
import json
import re
import shutil
import sys
from pathlib import Path

IGNORE_NAMES = {".DS_Store", "Thumbs.db", "desktop.ini"}
IGNORE_PREFIXES = ("~$", "._")
TEMPLATE_RE = re.compile(r"\{([a-z_]+)\}")
MISSING_PREFIX = "缺"
MISSING_SEPARATOR = "、"


def ignored(path: Path) -> bool:
    return path.name in IGNORE_NAMES or path.name.startswith(IGNORE_PREFIXES)


def parse_material(name: str):
    match = re.match(r"^(?P<code>.+?)[\(（](?P<version>[^()（）]+)[\)）]\s*$", name)
    if not match:
        return None
    return match.group("code").strip(), match.group("version").strip()


def last_parenthetical(name: str):
    match = re.search(r"[\(（]([^()（）]+)[\)）]\s*$", name)
    return match.group(1).strip() if match else None


def short_name(name: str):
    return re.split(r"[\(（]", name, maxsplit=1)[0].strip()


def load_rules(path: Path):
    data = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(data.get("rules"), list):
        raise ValueError("规则表缺少 rules 数组")
    return data


def match_rule(rule, path: Path) -> bool:
    match = rule.get("match", {})
    extensions = [item.lower() for item in match.get("ext", [])]
    if extensions and path.suffix.lower() not in extensions:
        return False
    pattern = match.get("name_regex")
    if pattern and not re.search(pattern, path.name, re.IGNORECASE):
        return False
    return True


def render(template: str, values: dict) -> str:
    def replace(match):
        key = match.group(1)
        if key not in values:
            raise KeyError(f"命名模板使用了未知字段: {key}")
        return str(values[key])

    return TEMPLATE_RE.sub(replace, template)


def with_prefix(prefix: str, original: str) -> str:
    if original.startswith(prefix):
        return original
    return f"{prefix}_{original}"


def collect_files(board: Path, design_dirs):
    files = []
    for entry in sorted(board.iterdir(), key=lambda item: item.name.casefold()):
        if ignored(entry):
            continue
        if entry.is_dir() and entry in design_dirs:
            continue
        if entry.is_file():
            files.append((entry, entry.relative_to(board)))
        elif entry.is_dir():
            for path in sorted(entry.rglob("*"), key=lambda item: str(item).casefold()):
                if path.is_file() and not ignored(path):
                    files.append((path, path.relative_to(board)))
    return files


def display_label(label: str) -> str:
    """去掉中文与英文之间多余的空格，如 ``规格书 PDF`` → ``规格书PDF``。"""
    return re.sub(r"(?<=[一-鿿])\s+(?=[A-Za-z0-9])|(?<=[A-Za-z0-9])\s+(?=[一-鿿])", "", label)


def annotate_folder(folder: str, labels) -> str:
    """在叶子目录名后追加缺失标注，如 ``TO DCC (缺规格书封面、规格书PDF)``。"""
    if not labels:
        return folder
    text = MISSING_SEPARATOR.join(display_label(label) for label in labels)
    return f"{folder} ({MISSING_PREFIX}{text})"


def rule_folders(rule, base_values: dict):
    """按规则表的 targets 渲染出该规则会写入的目录，用于定位缺失标注位置。"""
    folders = []
    for target in rule["targets"]:
        try:
            folder = render(target.get("folder", ""), base_values)
        except KeyError:
            # 目录模板引用了文件级字段（如 {original}），无法在缺失判断阶段定位。
            continue
        if folder and folder not in folders:
            folders.append(folder)
    return folders


def annotated_folder(folder: str, folder_missing: dict) -> str:
    labels = folder_missing.get(folder)
    return annotate_folder(folder, labels) if labels else folder


def main() -> int:
    for stream in (sys.stdout, sys.stderr):
        try:
            stream.reconfigure(encoding="utf-8")
        except Exception:
            pass

    parser = argparse.ArgumentParser(description="按规则表整理 PCB/PCBA 发板资料")
    parser.add_argument("source", type=Path, help="物料目录，如 530.0166804(C)")
    parser.add_argument("output", type=Path, help="尚不存在的输出物料目录")
    parser.add_argument("--apply", action="store_true", help="执行复制；默认只预览")
    parser.add_argument("--strict", action="store_true", help="未识别文件也阻断")
    parser.add_argument(
        "--rules",
        type=Path,
        default=Path(__file__).resolve().parent.parent / "rules" / "departments.json",
        help="规则表路径",
    )
    args = parser.parse_args()

    src = args.source.resolve()
    dst = args.output.resolve()

    if not src.is_dir():
        parser.error("来源目录不存在")
    if dst.exists() or src in dst.parents or dst in src.parents:
        parser.error("输出必须不存在，且不能与来源互为父子目录")

    parsed = parse_material(src.name)
    if not parsed:
        parser.error("物料目录名不符合样例，需需求方确认")
    code, version = parsed

    boards = [
        entry
        for entry in sorted(src.iterdir(), key=lambda item: item.name.casefold())
        if entry.is_dir() and not ignored(entry)
    ]
    if len(boards) != 1:
        parser.error("物料目录下必须且只能有一个板卡目录，需需求方确认")

    board = boards[0]
    full = board.name
    short = short_name(full)
    board_version = last_parenthetical(full)

    if not short or not board_version:
        parser.error("无法从板卡目录名确定板卡简称或版本，需需求方确认")
    if board_version != version:
        parser.error(
            f"板卡目录版本 {board_version!r} 与物料目录版本 {version!r} 不一致，"
            "需需求方确认"
        )

    try:
        rules = load_rules(args.rules)
    except (OSError, ValueError, json.JSONDecodeError) as exc:
        parser.error(f"规则表读取失败: {exc}")

    errors = []
    design_ops = []
    design_dirs = []
    for entry in sorted(board.iterdir(), key=lambda item: item.name.casefold()):
        if not entry.is_dir() or ignored(entry):
            continue
        for design_rule in rules.get("design_directories", []):
            if re.search(design_rule["name_regex"], entry.name, re.IGNORECASE):
                design_dirs.append(entry)
                target = render(design_rule["target"], {"full": full})
                design_ops.append(
                    {
                        "source": str(entry),
                        "destination": str(dst / full / target),
                        "directory": True,
                        "rule": "design_directory",
                        "relative": entry.relative_to(board).as_posix(),
                    }
                )
                break

    files = collect_files(board, design_dirs)
    matched = {rule["id"]: [] for rule in rules["rules"]}
    unrecognized = []

    for path, relative in files:
        for rule in rules["rules"]:
            if match_rule(rule, path):
                matched[rule["id"]].append((path, relative))
                break
        else:
            unrecognized.append(relative.as_posix())

    for rule in rules["rules"]:
        matches = matched[rule["id"]]
        limit = rule.get("max")
        if limit is not None and len(matches) > limit:
            names = ", ".join(relative.as_posix() for _, relative in matches)
            errors.append(
                f"{rule['id']} 匹配到 {len(matches)} 个文件，超过上限 {limit}: {names}"
            )

    plan = list(design_ops)
    for rule in rules["rules"]:
        matches = matched[rule["id"]]
        limit = rule.get("max")
        if limit is not None and len(matches) > limit:
            continue
        for path, relative in matches:
            values = {
                "full": full,
                "short": short,
                "code": code,
                "version": version,
                "original": path.name,
                "stem": path.stem,
                "ext": path.suffix,
                "relative": relative.as_posix(),
                "prefixed_full": with_prefix(full, path.name),
            }
            for target in rule["targets"]:
                plan.append(
                    {
                        "source": str(path),
                        "destination": None,
                        "directory": False,
                        "rule": rule["id"],
                        "relative": relative.as_posix(),
                        "folder": render(target.get("folder", ""), values),
                        "name": render(target["name"], values),
                    }
                )

    seen = set()
    unique_plan = []
    for operation in plan:
        key = (operation["source"], operation.get("folder"), operation.get("name"))
        if operation["directory"]:
            key = (operation["source"], operation["destination"])
        if key in seen:
            continue
        seen.add(key)
        unique_plan.append(operation)
    plan = unique_plan

    missing = []
    for group in rules.get("required_groups", []):
        if not any(matched.get(rule_id) for rule_id in group["rules"]):
            missing.append(group["label"])

    for required in rules.get("required_directories", []):
        if not any(
            re.search(required["name_regex"], entry.name, re.IGNORECASE)
            for entry in design_dirs
        ):
            missing.append(required["label"])

    base_values = {"full": full, "short": short, "code": code, "version": version}
    folder_missing = {}
    for group in rules.get("required_groups", []):
        if group["label"] not in missing:
            continue
        for rule in rules["rules"]:
            if rule["id"] not in group["rules"]:
                continue
            for folder in rule_folders(rule, base_values):
                labels = folder_missing.setdefault(folder, [])
                if group["label"] not in labels:
                    labels.append(group["label"])

    annotated = []
    filled_folders = set()
    for operation in plan:
        if operation["directory"]:
            continue
        folder = operation["folder"]
        filled_folders.add(folder)
        marked = annotated_folder(folder, folder_missing)
        if marked != folder:
            annotated.append(marked)
        operation["destination"] = str(dst / full / marked / operation["name"])
        operation.pop("folder", None)
        operation.pop("name", None)

    # 整组缺失且目录内没有任何文件时，仍创建带标注的空目录，便于接收方看到缺口。
    empty_folders = []
    for folder in sorted(folder_missing):
        if folder in filled_folders:
            continue
        marked = annotated_folder(folder, folder_missing)
        annotated.append(marked)
        empty_folders.append(marked)
        plan.append(
            {
                "source": None,
                "destination": str(dst / full / marked),
                "directory": True,
                "create_only": True,
                "rule": "missing_group_placeholder",
                "relative": marked,
            }
        )

    annotated = sorted(set(annotated))

    destinations = {}
    for operation in plan:
        destination = operation["destination"]
        destination_key = destination.casefold()
        source = operation["source"]
        if destination_key in destinations and destinations[destination_key][0] != source:
            errors.append(
                f"目标冲突: {destination} 同时来自 "
                f"{destinations[destination_key][1]} 和 {source}"
            )
        destinations[destination_key] = (source, destination)

    if args.strict and unrecognized:
        errors.append(f"存在未识别文件: {', '.join(unrecognized)}")

    blocked = bool(errors)
    if missing:
        verb = "已按现有资料输出" if args.apply else "将按现有资料输出"
        notice = f"资料不齐全，{verb}；缺少：{'、'.join(display_label(m) for m in missing)}。"
        if annotated:
            notice += f" 相关文件夹已标注：{'；'.join(annotated)}。"
    else:
        notice = "资料齐全。"

    report = {
        "mode": "apply" if args.apply else "preview",
        "board": {
            "source": str(src),
            "full": full,
            "short": short,
            "code": code,
            "version": version,
        },
        "operations": plan,
        "matched": {
            rule_id: [relative.as_posix() for _, relative in items]
            for rule_id, items in matched.items()
        },
        "unrecognized": sorted(unrecognized),
        "missing": missing,
        "annotated_folders": annotated,
        "notice": notice,
        "errors": errors,
        "blocked": blocked,
    }
    print(json.dumps(report, ensure_ascii=False, indent=2))

    if args.apply:
        if blocked:
            print("预检未通过，未复制任何文件。", file=sys.stderr)
            return 2
        for operation in plan:
            destination = Path(operation["destination"])
            if operation.get("create_only"):
                destination.mkdir(parents=True, exist_ok=True)
                continue
            source = Path(operation["source"])
            destination.parent.mkdir(parents=True, exist_ok=True)
            if operation["directory"]:
                shutil.copytree(
                    source,
                    destination,
                    ignore=shutil.ignore_patterns(*sorted(IGNORE_NAMES)),
                )
            else:
                shutil.copy2(source, destination)
        return 0

    return 2 if blocked else 0


if __name__ == "__main__":
    raise SystemExit(main())
"#;

// 内嵌回退脚本使用的规则表，与技能包 rules/departments.json 保持一致
const RULES: &str = r#"{
  "version": 1,
  "design_directories": [
    {
      "name_regex": "^SCH&PCB$",
      "target": "SCH&PCB"
    }
  ],
  "required_directories": [
    {
      "label": "SCH&PCB 设计目录",
      "name_regex": "^SCH&PCB$"
    }
  ],
  "required_groups": [
    {
      "label": "BOM",
      "rules": ["bom"]
    },
    {
      "label": "坐标文件",
      "rules": ["pick_place"]
    },
    {
      "label": "结构图 DXF",
      "rules": ["dxf"]
    },
    {
      "label": "Gerber",
      "rules": ["gerber_archive", "gerber_files"]
    },
    {
      "label": "丝印",
      "rules": ["silkscreen"]
    },
    {
      "label": "PCB PDF",
      "rules": ["pcb_pdf"]
    },
    {
      "label": "原理图 PDF",
      "rules": ["sch_pdf"]
    },
    {
      "label": "SCH 认证",
      "rules": ["sch_cert"]
    },
    {
      "label": "工艺说明",
      "rules": ["process_note"]
    },
    {
      "label": "规格书封面",
      "rules": ["spec_cover"]
    },
    {
      "label": "规格书 PDF",
      "rules": ["spec_pdf"]
    }
  ],
  "rules": [
    {
      "id": "bom",
      "description": "BOM 表格，按完整板卡名输出。",
      "match": {
        "ext": [".xls", ".xlsx"]
      },
      "max": 1,
      "targets": [
        {
          "folder": "工程文件/BOM",
          "name": "{full}{ext}"
        }
      ]
    },
    {
      "id": "pick_place",
      "description": "Pick Place 坐标文件，保留原文件名。",
      "match": {
        "ext": [".txt"],
        "name_regex": "^Pick Place for .+\\.txt$"
      },
      "max": 1,
      "targets": [
        {
          "folder": "工程文件/PCBA试做资料/坐标",
          "name": "{original}"
        }
      ]
    },
    {
      "id": "dxf",
      "description": "结构图 DXF，改为完整板卡名。",
      "match": {
        "ext": [".dxf"]
      },
      "max": 1,
      "targets": [
        {
          "folder": "工程文件/DXF",
          "name": "{full}{ext}"
        }
      ]
    },
    {
      "id": "gerber_archive",
      "description": "Gerber 压缩包，进入 PCBA 试做和 PCB 打样两个目录。",
      "match": {
        "ext": [".rar", ".zip", ".7z"],
        "name_regex": "gbr|gerber"
      },
      "max": 1,
      "targets": [
        {
          "folder": "工程文件/PCBA试做资料/GBR",
          "name": "{full}_GBR{ext}"
        },
        {
          "folder": "工程文件/PCB打样",
          "name": "{full}_GBR{ext}"
        }
      ]
    },
    {
      "id": "gerber_files",
      "description": "未压缩的 Gerber/钻孔文件，递归发现并保留原名。",
      "match": {
        "ext": [
          ".gbr",
          ".gtl",
          ".gbl",
          ".gts",
          ".gbs",
          ".gto",
          ".gbo",
          ".gko",
          ".drl",
          ".nc",
          ".excellon"
        ]
      },
      "targets": [
        {
          "folder": "工程文件/PCBA试做资料/GBR",
          "name": "{original}"
        },
        {
          "folder": "工程文件/PCB打样",
          "name": "{original}"
        }
      ]
    },
    {
      "id": "silkscreen",
      "description": "丝印 PDF，加完整板卡名前缀。",
      "match": {
        "ext": [".pdf"],
        "name_regex": "丝印|silk"
      },
      "max": 1,
      "targets": [
        {
          "folder": "工程文件/PCBA试做资料/丝印",
          "name": "{prefixed_full}"
        }
      ]
    },
    {
      "id": "sch_cert",
      "description": "SCH 认证 PDF，加完整板卡名前缀。",
      "match": {
        "ext": [".pdf"],
        "name_regex": "^SCH认证\\.pdf$|sch.*认证"
      },
      "max": 1,
      "targets": [
        {
          "folder": "工程文件/认证",
          "name": "{prefixed_full}"
        }
      ]
    },
    {
      "id": "pcb_pdf",
      "description": "PCB PDF，进入 PDF 和认证两个目录。",
      "match": {
        "ext": [".pdf"],
        "name_regex": "^PCB\\.pdf$"
      },
      "max": 1,
      "targets": [
        {
          "folder": "工程文件/PDF",
          "name": "{prefixed_full}"
        },
        {
          "folder": "工程文件/认证",
          "name": "{prefixed_full}"
        }
      ]
    },
    {
      "id": "sch_pdf",
      "description": "原理图 PDF，加完整板卡名前缀。",
      "match": {
        "ext": [".pdf"],
        "name_regex": "^SCH\\.pdf$"
      },
      "max": 1,
      "targets": [
        {
          "folder": "工程文件/PDF",
          "name": "{prefixed_full}"
        }
      ]
    },
    {
      "id": "process_note",
      "description": "工艺说明，统一为板卡简称 + 工艺说明。",
      "match": {
        "ext": [".txt"],
        "name_regex": "工艺说明"
      },
      "max": 1,
      "targets": [
        {
          "folder": "工程文件/PCB打样",
          "name": "{short}工艺说明{ext}"
        }
      ]
    },
    {
      "id": "spec_cover",
      "description": "规格书封面，加物料编码前缀。",
      "match": {
        "ext": [".doc", ".docx"],
        "name_regex": "规格书"
      },
      "max": 1,
      "targets": [
        {
          "folder": "工程文件/TO DCC",
          "name": "{code} {original}"
        }
      ]
    },
    {
      "id": "spec_pdf",
      "description": "规格书 PDF，加物料编码前缀。",
      "match": {
        "ext": [".pdf"],
        "name_regex": "规格书"
      },
      "max": 1,
      "targets": [
        {
          "folder": "工程文件/TO DCC",
          "name": "{code} {original}"
        }
      ]
    }
  ]
}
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

/// 把内嵌规则表写到临时目录，供回退脚本通过 `--rules` 使用。
fn write_fallback_rules() -> Option<String> {
    let dir = std::env::temp_dir().join("EnergyMind-tools");
    std::fs::create_dir_all(&dir).ok()?;
    let path = dir.join("departments.json");
    let changed = std::fs::read_to_string(&path)
        .map(|old| old != RULES)
        .unwrap_or(true);
    if changed {
        std::fs::write(&path, RULES).ok()?;
    }
    Some(path.to_string_lossy().to_string())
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

    let rules_path = write_fallback_rules();
    let mut argv = vec![source, output];
    if apply {
        argv.push("--apply");
    }

    if let Some(ref path) = rules_path {
        argv.push("--rules");
        argv.push(path.as_str());
    }

    match runner::run_script_args(&python_exe(), "organize.py", SCRIPT, &argv) {
        Ok(text) => text,
        Err(err) => json!({ "ok": false, "error": err }).to_string(),
    }
}
