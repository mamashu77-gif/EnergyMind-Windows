# 工程文件整理报告 — {完整板卡名}

- 物料编码：{code}
- 版本：{version}
- 板卡简称：{short}
- 来源目录：`{source}`
- 输出目录：`{output}`
- 执行时间：{yyyy-MM-dd HH:mm}（北京时间）
- 执行方式：仅复制副本，来源未移动/删除/覆盖

## 一、分类结果（{n} 项操作）

| 分类目录 | 文件 | 重命名 |
|---|---|---|
| `SCH&PCB` | 设计文件整目录 | 保留原名 |
| `工程文件\BOM` | {BOM 文件} | `{full}.xls(x)` |
| `工程文件\DXF` | cam.dxf | `{full}.dxf` |
| `工程文件\PCBA试做资料\GBR` | Gerber 包 | `{full}_GBR.{ext}` |
| `工程文件\PCBA试做资料\丝印` | 丝印 PDF | `{full}_丝印.PDF` |
| `工程文件\PCBA试做资料\坐标` | Pick Place | 保留原名 |
| `工程文件\PCB打样` | Gerber 包、工艺说明 | `{full}_GBR.{ext}`、`{short}工艺说明.txt` |
| `工程文件\PDF` | PCB/SCH PDF | `{full}_PCB.PDF`、`{full}_SCH.PDF` |
| `工程文件\认证` | PCB/SCH 认证 PDF | `{full}_PCB.PDF`、`{full}_SCH认证.PDF` |
| `工程文件\TO DCC` | 规格书封面、规格书 | `{code} {original}` |

## 二、异常与确认项
- 缺失必备资料：{无 / 列出}
- 多候选：{无 / 列出}
- 未识别文件（未入包）：{无 / 列出}
- 目标冲突：{无 / 列出}
- 需求方确认记录：{逐条}

## 三、复核
- 输出条目数：{n}
- 字节数不一致（建议抽查）：{无 / 列出文件及大小对比}
