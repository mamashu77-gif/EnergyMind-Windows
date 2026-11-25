use crate::runner;
use serde_json::{json, Value};
use std::path::PathBuf;

const SCRIPT: &str = r#"import argparse
import json
import sys
from pathlib import Path

def load_request(path):
    with open(path, "r", encoding="utf-8") as f:
        return json.load(f)

def save_response(path, payload):
    Path(path).write_text(json.dumps(payload, ensure_ascii=False), encoding="utf-8")

def analyze_csv(args, target_dir):
    import pandas as pd
    import matplotlib
    matplotlib.use('Agg')
    import matplotlib.pyplot as plt
    
    file_path = args.get("file_path")
    if not file_path:
        return {"ok": False, "error": "需要 file_path 参数"}
    
    path = Path(file_path)
    if not path.exists():
        return {"ok": False, "error": f"文件不存在: {file_path}"}
    
    if path.suffix.lower() == '.csv':
        df = pd.read_csv(path)
    elif path.suffix.lower() in ['.xlsx', '.xls']:
        df = pd.read_excel(path)
    else:
        return {"ok": False, "error": f"不支持的文件格式: {path.suffix}"}
    
    info = {
        "rows": len(df),
        "columns": list(df.columns),
        "dtypes": {col: str(dtype) for col, dtype in df.dtypes.items()},
    }
    
    time_col = None
    for col in df.columns:
        if 'time' in col.lower() or '时间' in col:
            time_col = col
            break
    
    result = {
        "ok": True,
        "file": str(path),
        "info": info,
        "time_column": time_col,
    }
    
    numeric_cols = df.select_dtypes(include=['number']).columns.tolist()
    if numeric_cols:
        stats = df[numeric_cols].describe().to_dict()
        result["statistics"] = stats
    
    chart_type = args.get("chart_type")
    if chart_type and numeric_cols:
        plt.figure(figsize=(10, 6))
        
        if chart_type == "line" and time_col:
            for col in numeric_cols[:5]:
                plt.plot(df[time_col], df[col], label=col)
            plt.xlabel(time_col)
            plt.ylabel("Value")
            plt.legend()
            plt.title("Time Series Data")
        elif chart_type == "bar":
            df[numeric_cols].mean().plot(kind='bar')
            plt.ylabel("Mean Value")
            plt.title("Column Averages")
        elif chart_type == "hist":
            df[numeric_cols[0]].hist(bins=30)
            plt.xlabel(numeric_cols[0])
            plt.ylabel("Frequency")
            plt.title(f"Distribution of {numeric_cols[0]}")
        
        chart_path = target_dir / f"{path.stem}_chart.png"
        plt.tight_layout()
        plt.savefig(chart_path, dpi=150)
        plt.close()
        
        result["chart_file"] = str(chart_path)
    
    return result

def compare_waveforms(args, target_dir):
    import pandas as pd
    import matplotlib
    matplotlib.use('Agg')
    import matplotlib.pyplot as plt
    
    file_paths = args.get("file_paths", [])
    if len(file_paths) < 2:
        return {"ok": False, "error": "需要至少 2 个文件进行对比"}
    
    plt.figure(figsize=(12, 6))
    
    all_data = {}
    for fp in file_paths:
        path = Path(fp)
        if not path.exists():
            return {"ok": False, "error": f"文件不存在: {fp}"}
        
        if path.suffix.lower() == '.csv':
            df = pd.read_csv(path)
        elif path.suffix.lower() in ['.xlsx', '.xls']:
            df = pd.read_excel(path)
        else:
            continue
        
        all_data[path.stem] = df
        
        numeric_cols = df.select_dtypes(include=['number']).columns
        if len(numeric_cols) > 0:
            plt.plot(df.index, df[numeric_cols[0]], label=path.stem, alpha=0.7)
    
    if not all_data:
        return {"ok": False, "error": "没有可对比的数据"}
    
    plt.xlabel("Index")
    plt.ylabel("Value")
    plt.legend()
    plt.title("Waveform Comparison")
    plt.grid(True, alpha=0.3)
    
    chart_path = target_dir / "waveform_comparison.png"
    plt.tight_layout()
    plt.savefig(chart_path, dpi=150)
    plt.close()
    
    anomalies = []
    for name, df in all_data.items():
        numeric_cols = df.select_dtypes(include=['number']).columns
        for col in numeric_cols:
            mean = df[col].mean()
            std = df[col].std()
            threshold = mean + 3 * std
            anomaly_indices = df[df[col] > threshold].index.tolist()
            if anomaly_indices:
                anomalies.append({
                    "file": name,
                    "column": col,
                    "anomaly_count": len(anomaly_indices),
                    "indices": anomaly_indices[:10],
                })
    
    return {
        "ok": True,
        "files_compared": len(all_data),
        "chart_file": str(chart_path),
        "anomalies": anomalies,
    }

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--request", required=True)
    parser.add_argument("--response", required=True)
    args = parser.parse_args()

    try:
        req = load_request(args.request)
        op = req.get("op")
        data = req.get("args") or {}
        out_dir = Path(req.get("outDir") or ".")
        out_dir.mkdir(parents=True, exist_ok=True)

        if op == "analyze":
            result = analyze_csv(data, out_dir)
        elif op == "compare":
            result = compare_waveforms(data, out_dir)
        else:
            result = {"ok": False, "error": f"未知操作: {op}"}

        save_response(args.response, result)
    except Exception as exc:
        save_response(args.response, {"ok": False, "error": f"{type(exc).__name__}: {exc}"})

if __name__ == "__main__":
    main()
"#;

pub fn tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "type": "function",
            "function": {
                "name": "charts_analyze_data",
                "description": "分析 CSV 或 Excel 数据文件，生成统计信息和图表。支持时间序列数据。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "file_path": { "type": "string", "description": "数据文件绝对路径（CSV 或 Excel）" },
                        "chart_type": { "type": "string", "enum": ["line", "bar", "hist"], "description": "图表类型：line 折线图、bar 柱状图、hist 直方图" }
                    },
                    "required": ["file_path"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "charts_compare_waveforms",
                "description": "对比多个测试波形文件，定位异常时段。生成对比图表并标记异常点。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "file_paths": {
                            "type": "array",
                            "items": { "type": "string" },
                            "description": "要对比的文件路径列表（至少 2 个）"
                        }
                    },
                    "required": ["file_paths"]
                }
            }
        }),
    ]
}

fn output_dir() -> PathBuf {
    let home = std::env::var("USERPROFILE").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join("Documents").join("EnergyMind")
}

pub fn execute(name: &str, args: &Value) -> String {
    let op = match name {
        "charts_analyze_data" => "analyze",
        "charts_compare_waveforms" => "compare",
        other => return format!("未知工具: {other}"),
    };

    let python = runner::find_exe("python.exe")
        .or_else(|| runner::find_exe("python"))
        .unwrap_or_else(|| PathBuf::from("python"));

    let payload = json!({
        "op": op,
        "args": args,
        "outDir": output_dir().to_string_lossy(),
    });

    let text = runner::run_script(
        &python,
        &[],
        ["--request", "--response"],
        "charts_tool.py",
        SCRIPT,
        &payload,
    );
    
    let trimmed = text.trim();
    if serde_json::from_str::<Value>(trimmed).is_ok() {
        trimmed.to_string()
    } else {
        json!({ "ok": false, "error": trimmed }).to_string()
    }
}
