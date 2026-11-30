import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "scripts" / "organize.py"

A_MATERIAL = "530.0166804(C)"
A_FULL = "MINA 3-10kTL-HU Control Board(4L1OZ1.6mm 130x70.65mm)261112(C)"
A_SHORT = "MINA 3-10kTL-HU Control Board"
A_CODE = "530.0166804"

B_MATERIAL = "530.0178500（AL1）"
B_FULL = "SPM 16-20KTL-HU IO Board(6L2OZ2mm 385X290mm)260904(AL1)"
B_SHORT = "SPM 16-20KTL-HU IO Board"
B_CODE = "530.0178500"


def files_for(full, short, gerber_name, process_name, spec_cover_name):
    return {
        "cam.dxf": "dxf",
        gerber_name: "gerber",
        "PCB.PDF": "pcb",
        "SCH.PDF": "sch",
        "SCH认证.PDF": "cert",
        "丝印.PDF": "silk",
        process_name: "process",
        spec_cover_name: "cover",
        "规格书.pdf": "spec",
        f"Pick Place for {short}.txt": "pick",
        f"{full}.xls": "bom",
    }


A_FILES = files_for(A_FULL, A_SHORT, "GBR.rar", "工艺说明.txt", "规格书 封面.doc")
B_FILES = files_for(
    B_FULL, B_SHORT, "GBR.zip", f"{B_SHORT}工艺说明.txt", "规格书封面.doc"
)


def build_fixture(root, material, full, files):
    board = root / material / full
    (board / "SCH&PCB").mkdir(parents=True)
    (board / "SCH&PCB" / "demo.SchDoc").write_text("source", encoding="utf-8")
    for relative, content in files.items():
        path = board / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8")
    return root / material


def run_organizer(source, output, *extra):
    return subprocess.run(
        [sys.executable, str(SCRIPT), str(source), str(output), *extra],
        capture_output=True,
        text=True,
        encoding="utf-8",
    )


class OrganizerTests(unittest.TestCase):
    def test_first_sample_output_matches_confirmed_structure(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            source = build_fixture(root, A_MATERIAL, A_FULL, A_FILES)
            output = root / "out"

            result = run_organizer(source, output, "--apply")

            self.assertEqual(result.returncode, 0, result.stderr + result.stdout)
            base = output / A_FULL
            expected = [
                "SCH&PCB/demo.SchDoc",
                f"工程文件/BOM/{A_FULL}.xls",
                f"工程文件/DXF/{A_FULL}.dxf",
                f"工程文件/PCBA试做资料/GBR/{A_FULL}_GBR.rar",
                f"工程文件/PCB打样/{A_FULL}_GBR.rar",
                f"工程文件/PCBA试做资料/丝印/{A_FULL}_丝印.PDF",
                f"工程文件/PCBA试做资料/坐标/Pick Place for {A_SHORT}.txt",
                f"工程文件/PCB打样/{A_SHORT}工艺说明.txt",
                f"工程文件/PDF/{A_FULL}_PCB.PDF",
                f"工程文件/认证/{A_FULL}_PCB.PDF",
                f"工程文件/PDF/{A_FULL}_SCH.PDF",
                f"工程文件/认证/{A_FULL}_SCH认证.PDF",
                f"工程文件/TO DCC/{A_CODE} 规格书 封面.doc",
                f"工程文件/TO DCC/{A_CODE} 规格书.pdf",
            ]
            for relative in expected:
                self.assertTrue((base / relative).is_file(), relative)

    def test_second_sample_supports_fullwidth_and_name_variants(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            source = build_fixture(root, B_MATERIAL, B_FULL, B_FILES)
            output = root / "out"

            result = run_organizer(source, output, "--apply")

            self.assertEqual(result.returncode, 0, result.stderr + result.stdout)
            base = output / B_FULL
            expected = [
                "SCH&PCB/demo.SchDoc",
                f"工程文件/BOM/{B_FULL}.xls",
                f"工程文件/DXF/{B_FULL}.dxf",
                f"工程文件/PCBA试做资料/GBR/{B_FULL}_GBR.zip",
                f"工程文件/PCB打样/{B_FULL}_GBR.zip",
                f"工程文件/PCBA试做资料/丝印/{B_FULL}_丝印.PDF",
                f"工程文件/PCBA试做资料/坐标/Pick Place for {B_SHORT}.txt",
                f"工程文件/PCB打样/{B_SHORT}工艺说明.txt",
                f"工程文件/PDF/{B_FULL}_PCB.PDF",
                f"工程文件/认证/{B_FULL}_PCB.PDF",
                f"工程文件/PDF/{B_FULL}_SCH.PDF",
                f"工程文件/认证/{B_FULL}_SCH认证.PDF",
                f"工程文件/TO DCC/{B_CODE} 规格书封面.doc",
                f"工程文件/TO DCC/{B_CODE} 规格书.pdf",
            ]
            for relative in expected:
                self.assertTrue((base / relative).is_file(), relative)

    def test_missing_required_file_outputs_rest_and_annotates_folder(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            files = dict(A_FILES)
            del files["SCH.PDF"]
            source = build_fixture(root, A_MATERIAL, A_FULL, files)
            output = root / "out"

            result = run_organizer(source, output, "--apply")

            self.assertEqual(result.returncode, 0, result.stderr + result.stdout)
            report = json.loads(result.stdout)
            self.assertFalse(report["blocked"])
            self.assertIn("原理图 PDF", report["missing"])
            self.assertIn("原理图PDF", report["notice"])
            self.assertEqual(
                report["annotated_folders"], ["工程文件/PDF (缺原理图PDF)"]
            )

            base = output / A_FULL
            self.assertTrue((base / "工程文件/BOM" / f"{A_FULL}.xls").is_file())
            self.assertTrue((base / "工程文件/PDF (缺原理图PDF)" / f"{A_FULL}_PCB.PDF").is_file())
            self.assertFalse((base / "工程文件/PDF").exists())

    def test_missing_whole_dcc_group_creates_annotated_empty_folder(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            files = dict(A_FILES)
            del files["规格书 封面.doc"]
            del files["规格书.pdf"]
            source = build_fixture(root, A_MATERIAL, A_FULL, files)
            output = root / "out"

            result = run_organizer(source, output, "--apply")

            self.assertEqual(result.returncode, 0, result.stderr + result.stdout)
            report = json.loads(result.stdout)
            self.assertIn("规格书封面", report["missing"])
            self.assertIn("规格书 PDF", report["missing"])
            self.assertIn(
                "工程文件/TO DCC (缺规格书封面、规格书PDF)",
                report["annotated_folders"],
            )
            self.assertIn("规格书封面", report["notice"])
            self.assertIn("规格书PDF", report["notice"])

            placeholder = output / A_FULL / "工程文件/TO DCC (缺规格书封面、规格书PDF)"
            self.assertTrue(placeholder.is_dir())
            self.assertEqual(list(placeholder.iterdir()), [])
            self.assertFalse((output / A_FULL / "工程文件/TO DCC").exists())
            self.assertTrue(
                (output / A_FULL / "工程文件/BOM" / f"{A_FULL}.xls").is_file()
            )

    def test_annotation_stays_on_the_folder_nearest_to_the_missing_file(self):
        """顶层 `工程文件` 不标注；缺项写在资料所在目录，上级只列子目录名。"""
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            files = dict(A_FILES)
            del files["丝印.PDF"]
            del files["Pick Place for " + A_SHORT + ".txt"]
            source = build_fixture(root, A_MATERIAL, A_FULL, files)
            output = root / "out"

            result = run_organizer(source, output, "--apply")

            self.assertEqual(result.returncode, 0, result.stderr + result.stdout)
            report = json.loads(result.stdout)
            annotated = report["annotated_folders"]
            # 顶层容器不改名。
            self.assertFalse(
                [f for f in annotated if f.split("/")[0].startswith("工程文件 (")],
                annotated,
            )
            # 上级只写缺资料的子目录名，不写具体文件。
            self.assertIn("工程文件/PCBA试做资料 (缺坐标、丝印)", annotated)
            # 具体缺哪个文件，写在离它最近的目录上。
            self.assertIn("工程文件/PCBA试做资料/丝印 (缺丝印)", annotated)
            self.assertIn(
                "工程文件/PCBA试做资料/坐标 (缺坐标文件)", annotated
            )
            base = output / A_FULL
            self.assertTrue(
                (base / "工程文件/PCBA试做资料 (缺坐标、丝印)").is_dir()
            )

    def test_no_folder_is_annotated_with_empty_missing_list(self):
        """任何目录名都不能出现 `(缺)` 这种空标注。"""
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            files = dict(A_FILES)
            del files["SCH.PDF"]
            del files["SCH认证.PDF"]
            del files["规格书.pdf"]
            del files["工艺说明.txt"]
            source = build_fixture(root, A_MATERIAL, A_FULL, files)
            output = root / "out"

            result = run_organizer(source, output, "--apply")

            self.assertEqual(result.returncode, 0, result.stderr + result.stdout)
            for directory in (output / A_FULL).rglob("*"):
                if directory.is_dir():
                    self.assertNotIn("(缺)", directory.name, directory)
            report = json.loads(result.stdout)
            for folder in report["annotated_folders"]:
                self.assertNotIn("(缺)", folder, report["annotated_folders"])

    def test_deep_annotation_stays_within_windows_path_limit(self):
        """标注目录叠加长板卡名后，绝对路径必须低于 260 字符。"""
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            # 用最长板卡名之一，逼近路径上限。
            long_full = (
                "SPM 16-20KTL-HU IO Board(6L2OZ2mm 385X290mm)260904(AL1)"
            )
            long_material = "530.0178500（AL1）"
            files = dict(B_FILES)
            for key in ("SCH.PDF", "SCH认证.PDF", "规格书.pdf", "工艺说明.txt", "GBR.zip"):
                files.pop(key, None)
            source = build_fixture(root, long_material, long_full, files)
            output = root / "out"

            result = run_organizer(source, output, "--apply")

            self.assertEqual(result.returncode, 0, result.stderr + result.stdout)
            longest = max(len(str(p)) for p in (output / long_full).rglob("*"))
            self.assertLess(longest, 260, longest)

    def test_unrecognized_file_is_reported_but_not_packaged(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            files = dict(A_FILES)
            files["notes.bin"] = "unknown"
            source = build_fixture(root, A_MATERIAL, A_FULL, files)
            output = root / "out"

            result = run_organizer(source, output, "--apply")

            self.assertEqual(result.returncode, 0, result.stderr + result.stdout)
            report = json.loads(result.stdout)
            self.assertIn("notes.bin", report["unrecognized"])
            self.assertFalse((output / A_FULL / "notes.bin").exists())

    def test_unrecognized_file_blocks_in_strict_mode(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            files = dict(A_FILES)
            files["notes.bin"] = "unknown"
            source = build_fixture(root, A_MATERIAL, A_FULL, files)
            output = root / "out"

            result = run_organizer(source, output, "--apply", "--strict")

            self.assertEqual(result.returncode, 2)
            self.assertFalse(output.exists())

    def test_existing_output_is_not_overwritten(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            source = build_fixture(root, A_MATERIAL, A_FULL, A_FILES)
            output = root / "out"
            output.mkdir()

            result = run_organizer(source, output, "--apply")

            self.assertEqual(result.returncode, 2)
            self.assertEqual(list(output.iterdir()), [])

    def test_nested_gerber_files_are_scanned_recursively(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            files = dict(A_FILES)
            del files["GBR.rar"]
            files["gerber/top.gbr"] = "gerber"
            source = build_fixture(root, A_MATERIAL, A_FULL, files)
            output = root / "out"

            result = run_organizer(source, output, "--apply")

            self.assertEqual(result.returncode, 0, result.stderr + result.stdout)
            base = output / A_FULL
            self.assertTrue((base / "工程文件/PCBA试做资料/GBR/top.gbr").is_file())
            self.assertTrue((base / "工程文件/PCB打样/top.gbr").is_file())


    def test_copies_preserve_byte_content(self):
        """复制后内容必须与源文件逐字节一致，不能因加密或编码被改写。"""
        import hashlib
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            source = build_fixture(root, A_MATERIAL, A_FULL, A_FILES)
            output = root / "out"

            result = run_organizer(source, output, "--apply")
            self.assertEqual(result.returncode, 0, result.stderr + result.stdout)

            board = source / A_FULL
            base = output / A_FULL
            pairs = [
                (board / "PCB.PDF", base / "工程文件/PDF" / f"{A_FULL}_PCB.PDF"),
                (board / "SCH.PDF", base / "工程文件/PDF" / f"{A_FULL}_SCH.PDF"),
                (board / "GBR.rar", base / "工程文件/PCB打样" / f"{A_FULL}_GBR.rar"),
                (
                    board / "SCH&PCB" / "demo.SchDoc",
                    base / "SCH&PCB" / "demo.SchDoc",
                ),
            ]
            for src_file, dst_file in pairs:
                self.assertTrue(dst_file.is_file(), dst_file)
                self.assertEqual(
                    hashlib.sha256(src_file.read_bytes()).hexdigest(),
                    hashlib.sha256(dst_file.read_bytes()).hexdigest(),
                    src_file.name,
                )

    def test_no_staging_files_left_behind(self):
        """复制过程使用的暂存文件必须清理干净。"""
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            source = build_fixture(root, A_MATERIAL, A_FULL, A_FILES)
            output = root / "out"

            result = run_organizer(source, output, "--apply")
            self.assertEqual(result.returncode, 0, result.stderr + result.stdout)

            leftovers = [
                p for p in (output / A_FULL).rglob("*")
                if p.is_file() and (p.name.startswith(".~") or p.suffix == ".tmp")
            ]
            self.assertEqual(leftovers, [])

if __name__ == "__main__":
    unittest.main()
