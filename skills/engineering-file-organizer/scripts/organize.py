#!/usr/bin/env python3
"""Rule-based organizer for PCB release packages."""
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
                folder = render(target.get("folder", ""), values)
                name = render(target["name"], values)
                plan.append(
                    {
                        "source": str(path),
                        "destination": str(dst / full / folder / name),
                        "directory": False,
                        "rule": rule["id"],
                        "relative": relative.as_posix(),
                    }
                )

    seen = set()
    unique_plan = []
    for operation in plan:
        key = (operation["source"], operation["destination"])
        if key in seen:
            continue
        seen.add(key)
        unique_plan.append(operation)
    plan = unique_plan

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

    if args.strict and unrecognized:
        errors.append(f"存在未识别文件: {', '.join(unrecognized)}")

    blocked = bool(errors or missing)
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
        "errors": errors,
        "blocked": blocked,
    }
    print(json.dumps(report, ensure_ascii=False, indent=2))

    if args.apply:
        if blocked:
            print("预检未通过，未复制任何文件。", file=sys.stderr)
            return 2
        for operation in plan:
            source = Path(operation["source"])
            destination = Path(operation["destination"])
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
