---
name: engineering-file-organizer
description: 按规则表整理 PCB/PCBA 发板资料，支持递归扫描、命名变体、预览和复制；未识别文件不入包。
---
# 工程文件整理

本技能用 `rules/departments.json` 规则表整理 PCB/PCBA 发板资料，不把资料清单写死在脚本里。只依据路径、文件名、后缀和目录结构分类，不打开或解析文档内容；默认先预览，确认后再复制。不移动、删除或覆盖来源，不自动发送。

## 已验证的输入变体

- 物料目录支持半角/全角括号：`530.0166804(C)`、`530.0178500（AL1）`。
- 一个物料目录下只能有一个板卡目录；完整板卡名取目录名，板卡简称取第一个左括号前文本，物料编码取物料目录括号前文本。
- Gerber 支持 `.rar`、`.zip`、`.7z`，也支持递归发现的常见 Gerber/钻孔后缀。
- 工艺说明支持 `工艺说明.txt` 和带板卡前缀的 `...工艺说明.txt`。
- 规格书封面支持 `规格书 封面.doc` 和 `规格书封面.doc`。
- BOM 支持 `.xls`/`.xlsx`；坐标文件支持 `Pick Place for ...txt`。

## 规则表

`rules/departments.json` 包含：

- `design_directories`：整体保留的源目录，默认 `SCH&PCB`。
- `rules`：每条规则的 `match`（`ext`、`name_regex`）和 `targets`（部门目录、命名模板）。
- `required_groups`：必须命中的资料组；缺失即阻断整批复制。
- `required_directories`：必须存在的设计目录。

命名模板字段：`{full}`、`{short}`、`{code}`、`{version}`、`{original}`、`{stem}`、`{ext}`、`{prefixed_full}`。

增减部门或资料时，只改规则表，不改脚本。`max` 用于限制同一类资料只能有一个候选；超过上限会阻断，不按修改时间自动选最新。

## 操作

预览：

`python3 <skill目录>/scripts/organize.py <来源物料目录> <输出物料目录>`

执行：

`python3 <skill目录>/scripts/organize.py <来源物料目录> <输出物料目录> --apply`

可选参数：

- `--rules <路径>`：使用其他规则表。
- `--strict`：未识别文件也阻断。

预览输出 JSON，包含 `board`、`operations`、`matched`、`unrecognized`、`missing`、`errors`、`blocked`。`blocked=true` 时不复制任何文件，退出码 2。确认无误后再加 `--apply`。

回归测试：

`python -m unittest discover -s tests -v`

## 输出结构

`<输出目录>/<完整板卡名>/` 下保持与已确认样例一致：

`SCH&PCB`、`工程文件/BOM`、`工程文件/DXF`、`工程文件/PCBA试做资料/{GBR,丝印,坐标}`、`工程文件/PCB打样`、`工程文件/PDF`、`工程文件/认证`、`工程文件/TO DCC`。

## 边界

- 不读取或修改文档内容；PDF 类型依据文件名关键词（`SCH`、`PCB`、`丝印`、`规格书`）和目录结构判断，歧义时按未识别处理，交工程师确认。
- 同一类别多个候选、版本不一致、目标路径冲突时阻断，不按修改时间选最新。
- 未识别文件只报告、不进入任何部门包。
- 目标目录必须不存在；不覆盖已有结果。
- 不做 PCB 源文件自动导出；`SCH&PCB` 只原样复制。

## 报告模板

见 `references/report-template.md`。
