from __future__ import annotations

import re
import subprocess
import sys
from pathlib import Path

from docx import Document
from docx.enum.text import WD_ALIGN_PARAGRAPH
from docx.shared import Pt


INLINE_CODE = re.compile(r"`([^`]+)`")
INLINE_BOLD = re.compile(r"\*\*([^*]+)\*\*")


def add_inline(paragraph, text: str) -> None:
    position = 0
    for match in re.finditer(r"`([^`]+)`|\*\*([^*]+)\*\*", text):
        if match.start() > position:
            paragraph.add_run(text[position : match.start()])
        code, bold = match.groups()
        run = paragraph.add_run(code or bold or "")
        if code:
            run.font.name = "Consolas"
            run.font.size = Pt(9)
        else:
            run.bold = True
        position = match.end()
    if position < len(text):
        paragraph.add_run(text[position:])


def split_table_row(line: str) -> list[str]:
    return [cell.strip() for cell in line.strip().strip("|").split("|")]


def is_table_separator(line: str) -> bool:
    return bool(re.fullmatch(r"\s*\|?(\s*:?-{3,}:?\s*\|)+\s*", line))


def build(markdown_path: Path, output_path: Path) -> None:
    document = Document()
    document.styles["Normal"].font.name = "Microsoft YaHei"
    document.styles["Normal"].font.size = Pt(10.5)

    lines = markdown_path.read_text(encoding="utf-8").splitlines()
    index = 0
    while index < len(lines):
        line = lines[index].rstrip()
        if not line:
            index += 1
            continue

        if line.startswith("```"):
            index += 1
            code_lines: list[str] = []
            while index < len(lines) and not lines[index].startswith("```"):
                code_lines.append(lines[index])
                index += 1
            paragraph = document.add_paragraph()
            run = paragraph.add_run("\n".join(code_lines))
            run.font.name = "Consolas"
            run.font.size = Pt(9)
            index += 1
            continue

        heading = re.match(r"^(#{1,3})\s+(.*)$", line)
        if heading:
            level = len(heading.group(1))
            paragraph = document.add_heading(level=level)
            add_inline(paragraph, heading.group(2))
            if level == 1:
                paragraph.alignment = WD_ALIGN_PARAGRAPH.CENTER
            index += 1
            continue

        if line.strip() == "---":
            document.add_page_break()
            index += 1
            continue

        if line.lstrip().startswith("|") and index + 1 < len(lines) and is_table_separator(
            lines[index + 1]
        ):
            header = split_table_row(line)
            index += 2
            rows: list[list[str]] = []
            while index < len(lines) and lines[index].lstrip().startswith("|"):
                rows.append(split_table_row(lines[index]))
                index += 1
            table = document.add_table(rows=1, cols=len(header))
            table.style = "Table Grid"
            for cell_index, text in enumerate(header):
                cell = table.rows[0].cells[cell_index]
                cell.text = ""
                add_inline(cell.paragraphs[0], text)
                for run in cell.paragraphs[0].runs:
                    run.bold = True
            for row in rows:
                cells = table.add_row().cells
                for cell_index, text in enumerate(row[: len(header)]):
                    cells[cell_index].text = ""
                    add_inline(cells[cell_index].paragraphs[0], text)
            document.add_paragraph()
            continue

        bullet = re.match(r"^\s*[-*]\s+(.*)$", line)
        if bullet:
            paragraph = document.add_paragraph(style="List Bullet")
            add_inline(paragraph, bullet.group(1))
            index += 1
            continue

        numbered = re.match(r"^\s*(\d+)[.)]\s+(.*)$", line)
        if numbered:
            paragraph = document.add_paragraph(style="List Number")
            add_inline(paragraph, numbered.group(2))
            index += 1
            continue

        paragraph = document.add_paragraph()
        add_inline(paragraph, line)
        index += 1

    output_path.parent.mkdir(parents=True, exist_ok=True)
    temp_path = output_path.with_suffix(".tmp")
    document.save(temp_path)
    output_path.unlink(missing_ok=True)
    subprocess.run(
        [
            "powershell",
            "-NoProfile",
            "-Command",
            f"Copy-Item -LiteralPath '{temp_path}' -Destination '{output_path}' -Force",
        ],
        check=True,
    )
    temp_path.unlink()
    if output_path.read_bytes()[:2] != b"PK":
        raise RuntimeError(
            "生成的 Word 文件不是有效的 docx，可能被 DLP 加密；请检查目标目录或改用 ZIP 分发"
        )


def main() -> int:
    if len(sys.argv) != 3:
        print("usage: build_windows_guide.py <input.md> <output.docx>")
        return 2
    build(Path(sys.argv[1]), Path(sys.argv[2]))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
