// 外部脚本以 Rust 常量内嵌：工作区里的 .py / .ps1 会被企业加密软件改写，
// 直接 include_str! 读不到明文；.rs 不受影响。
pub const OFFICE_PY: &str = r#"import argparse
import json
import os
import re
from pathlib import Path


def load_request(path):
    with open(path, "r", encoding="utf-8") as f:
        return json.load(f)


def save_response(path, payload):
    Path(path).write_text(json.dumps(payload, ensure_ascii=False), encoding="utf-8")


def safe_name(name, default, ext):
    name = (name or "").strip() or default
    name = re.sub(r'[\\/:*?"<>|]', "_", name)
    if not name.lower().endswith(ext):
        name += ext
    return name


def create_excel(args, target):
    from openpyxl import Workbook
    from openpyxl.styles import Alignment, Font, PatternFill
    from openpyxl.utils import get_column_letter

    wb = Workbook()
    first = True
    for sheet in args.get("sheets") or []:
        ws = wb.active if first else wb.create_sheet()
        first = False
        ws.title = str(sheet.get("name") or "Sheet1")[:31]
        headers = sheet.get("headers") or []
        rows = sheet.get("rows") or []

        start = 1
        if headers:
            for col, head in enumerate(headers, 1):
                cell = ws.cell(row=1, column=col, value=str(head))
                cell.font = Font(bold=True, color="FFFFFF")
                cell.fill = PatternFill("solid", fgColor="3B7DDD")
                cell.alignment = Alignment(horizontal="center")
            start = 2

        row_index = start
        for row in rows:
            values = row if isinstance(row, list) else [row]
            for col, value in enumerate(values, 1):
                ws.cell(row=row_index, column=col, value=value)
            row_index += 1

        width = max(len(headers), max((len(row) for row in rows if isinstance(row, list)), default=0))
        for col in range(1, max(width, 1) + 1):
            longest = 8
            for cell in ws[get_column_letter(col)]:
                if cell.value is not None:
                    longest = max(longest, len(str(cell.value)))
            ws.column_dimensions[get_column_letter(col)].width = min(longest * 1.6 + 2, 52)

        if headers:
            ws.freeze_panes = "A2"

    if not wb.sheetnames:
        wb.active.title = "Sheet1"
    wb.save(target)


def create_word(args, target):
    from docx import Document
    from docx.shared import Pt

    doc = Document()
    style = doc.styles["Normal"]
    style.font.name = "微软雅黑"
    style.font.size = Pt(10.5)

    title = args.get("title")
    if title:
        doc.add_heading(str(title), level=0)

    for block in args.get("blocks") or []:
        kind = block.get("type") or "paragraph"
        if kind == "heading":
            doc.add_heading(str(block.get("text") or ""), level=int(block.get("level") or 1))
        elif kind == "bullets":
            for item in block.get("items") or []:
                doc.add_paragraph(str(item), style="List Bullet")
        elif kind == "table":
            headers = block.get("headers") or []
            rows = block.get("rows") or []
            cols = max(len(headers), max((len(r) for r in rows if isinstance(r, list)), default=0))
            if cols:
                table = doc.add_table(rows=1, cols=cols)
                table.style = "Light Grid Accent 1"
                if headers:
                    for i, head in enumerate(headers):
                        table.rows[0].cells[i].text = str(head)
                for row in rows:
                    values = row if isinstance(row, list) else [row]
                    cells = table.add_row().cells
                    for i, value in enumerate(values[:cols]):
                        cells[i].text = "" if value is None else str(value)
        else:
            text = block.get("text")
            if text:
                doc.add_paragraph(str(text))

    doc.save(target)


def create_ppt(args, target):
    from pptx import Presentation
    from pptx.util import Pt

    prs = Presentation()
    title = args.get("title")
    if title:
        slide = prs.slides.add_slide(prs.slide_layouts[0])
        slide.shapes.title.text = str(title)
        if len(slide.placeholders) > 1:
            slide.placeholders[1].text = str(args.get("subtitle") or "")

    for item in args.get("slides") or []:
        slide = prs.slides.add_slide(prs.slide_layouts[1])
        slide.shapes.title.text = str(item.get("title") or "")
        frame = slide.placeholders[1].text_frame
        frame.text = ""
        for i, bullet in enumerate(item.get("bullets") or []):
            paragraph = frame.paragraphs[0] if i == 0 else frame.add_paragraph()
            paragraph.text = str(bullet)
            paragraph.font.size = Pt(18)

    if not prs.slides:
        slide = prs.slides.add_slide(prs.slide_layouts[1])
        slide.shapes.title.text = "空白页"
    prs.save(target)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--request", required=True)
    parser.add_argument("--response", required=True)
    args = parser.parse_args()

    try:
        req = load_request(args.request)
        op = req.get("op")
        data = req.get("args") or {}
        out_dir = Path(req.get("outDir") or os.getcwd())
        out_dir.mkdir(parents=True, exist_ok=True)

        if op == "excel":
            target = out_dir / safe_name(data.get("file_name"), "数据表", ".xlsx")
            create_excel(data, target)
        elif op == "word":
            target = out_dir / safe_name(data.get("file_name"), "文档", ".docx")
            create_word(data, target)
        elif op == "ppt":
            target = out_dir / safe_name(data.get("file_name"), "演示文稿", ".pptx")
            create_ppt(data, target)
        else:
            save_response(args.response, {"ok": False, "error": "未知操作: %s" % op})
            return

        save_response(args.response, {"ok": True, "file": str(target), "kind": op})
    except Exception as exc:
        save_response(args.response, {"ok": False, "error": "%s: %s" % (type(exc).__name__, exc)})


if __name__ == "__main__":
    main()
"#;

pub const MAIL_PS1: &str = r#"param(
    [string]$Request,
    [string]$Response
)

$ErrorActionPreference = 'Stop'

function Write-Result($payload) {
    $json = $payload | ConvertTo-Json -Depth 8 -Compress
    [System.IO.File]::WriteAllText($Response, $json, (New-Object System.Text.UTF8Encoding($false)))
}

try {
    $req = Get-Content -Raw -Encoding UTF8 $Request | ConvertFrom-Json
    $op = $req.op
    $arg = $req.args

    $outlook = New-Object -ComObject Outlook.Application
    $ns = $outlook.GetNamespace('MAPI')
    $inbox = $ns.GetDefaultFolder(6)

    switch ($op) {
        'list' {
            $limit = 10
            if ($null -ne $arg.limit) { $limit = [int]$arg.limit }
            if ($limit -lt 1) { $limit = 1 }
            if ($limit -gt 50) { $limit = 50 }

            $items = $inbox.Items
            try { $items.Sort('[ReceivedTime]', $true) } catch {}

            $list = @()
            $total = $items.Count
            for ($i = 1; $i -le $total -and $list.Count -lt $limit; $i++) {
                try {
                    $mail = $items.Item($i)
                    if ($mail.Class -ne 43) { continue }
                    $list += [pscustomobject]@{
                        index          = $i
                        subject        = "$($mail.Subject)"
                        from           = "$($mail.SenderName)"
                        fromAddress    = "$($mail.SenderEmailAddress)"
                        received       = $mail.ReceivedTime.ToString('yyyy-MM-dd HH:mm')
                        unread         = [bool]$mail.UnRead
                        hasAttachments = ($mail.Attachments.Count -gt 0)
                    }
                } catch { }
            }

            Write-Result ([pscustomobject]@{
                ok     = $true
                folder = '收件箱'
                total  = $total
                items  = $list
            })
        }
        'read' {
            $index = [int]$arg.index
            if ($index -lt 1) { throw 'index 必须大于 0' }
            $mail = $inbox.Items.Item($index)
            if ($mail.Class -ne 43) { throw '该条不是邮件' }

            $attachments = @()
            foreach ($a in $mail.Attachments) {
                if ($a.FileName) { $attachments += "$($a.FileName)" }
            }

            $body = "$($mail.Body)"
            $truncated = $false
            if ($body.Length -gt 3000) {
                $body = $body.Substring(0, 3000)
                $truncated = $true
            }

            Write-Result ([pscustomobject]@{
                ok          = $true
                subject     = "$($mail.Subject)"
                from        = "$($mail.SenderName)"
                fromAddress = "$($mail.SenderEmailAddress)"
                received    = $mail.ReceivedTime.ToString('yyyy-MM-dd HH:mm')
                body        = $body
                truncated   = $truncated
                attachments = $attachments
            })
        }
        'reply_draft' {
            $index = [int]$arg.index
            if ($index -lt 1) { throw 'index 必须大于 0' }
            $mail = $inbox.Items.Item($index)
            if ($mail.Class -ne 43) { throw '该条不是邮件' }

            $reply = $mail.Reply()
            if ($arg.body) {
                $reply.Body = "$($arg.body)`r`n`r`n" + $reply.Body
            }
            $reply.Save()

            Write-Result ([pscustomobject]@{
                ok      = $true
                draft   = $true
                subject = "$($reply.Subject)"
                note    = '已在 Outlook 草稿箱创建回复草稿，未发送'
            })
        }
        default {
            Write-Result ([pscustomobject]@{ ok = $false; error = "未知操作: $op" })
        }
    }
} catch {
    Write-Result ([pscustomobject]@{ ok = $false; error = "$($_.Exception.Message)" })
}
"#;
