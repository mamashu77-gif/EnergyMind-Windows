use serde_json::{json, Value};
use std::path::PathBuf;

const MAX_IMAGE_SIZE: u64 = 3 * 1024 * 1024; // 3MB
const MAX_IMAGES: usize = 4;
const MAX_EDGE: u32 = 2000;

pub fn tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "type": "function",
            "function": {
                "name": "vision_analyze_image",
                "description": "分析图片内容，发送给 vision 模型识别。支持 PNG 格式。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "image_path": { "type": "string", "description": "图片文件绝对路径（PNG 格式）" },
                        "prompt": { "type": "string", "description": "分析提示词，如 '描述这张图片的内容'" }
                    },
                    "required": ["image_path", "prompt"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "vision_compare_images",
                "description": "对比多张图片，找出差异。最多支持 4 张图片。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "image_paths": {
                            "type": "array",
                            "items": { "type": "string" },
                            "description": "图片文件路径列表（最多 4 张）"
                        },
                        "prompt": { "type": "string", "description": "对比提示词，如 '找出这些图片的差异'" }
                    },
                    "required": ["image_paths", "prompt"]
                }
            }
        }),
    ]
}

fn validate_image(path: &PathBuf) -> Result<Vec<u8>, String> {
    // 检查文件存在
    if !path.exists() {
        return Err(format!("文件不存在: {}", path.display()));
    }
    
    // 检查是文件
    if !path.is_file() {
        return Err(format!("不是文件: {}", path.display()));
    }
    
    // 检查扩展名
    let ext = path.extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    if ext != "png" {
        return Err(format!("只支持 PNG 格式，当前: {}", ext));
    }
    
    // 检查文件大小
    let metadata = std::fs::metadata(path)
        .map_err(|e| format!("无法读取文件信息: {}", e))?;
    if metadata.len() > MAX_IMAGE_SIZE {
        return Err(format!(
            "图片过大 ({} 字节)，限制 {} 字节",
            metadata.len(),
            MAX_IMAGE_SIZE
        ));
    }
    
    // 读取文件
    let data = std::fs::read(path)
        .map_err(|e| format!("读取文件失败: {}", e))?;
    
    // 验证 PNG 签名
    if data.len() < 8 {
        return Err("文件太小，不是有效的 PNG".to_string());
    }
    let png_signature = [137, 80, 78, 71, 13, 10, 26, 10];
    if data[..8] != png_signature {
        return Err("不是有效的 PNG 文件".to_string());
    }
    
    // 验证 IHDR
    if data.len() < 33 {
        return Err("PNG 文件不完整".to_string());
    }
    if &data[12..16] != b"IHDR" {
        return Err("PNG 文件缺少 IHDR 块".to_string());
    }
    
    // 读取宽高
    let width = u32::from_be_bytes([data[16], data[17], data[18], data[19]]);
    let height = u32::from_be_bytes([data[20], data[21], data[22], data[23]]);
    
    if width == 0 || height == 0 {
        return Err("PNG 尺寸无效".to_string());
    }
    if width > MAX_EDGE || height > MAX_EDGE {
        return Err(format!(
            "图片尺寸过大 ({}x{})，限制 {}x{}",
            width, height, MAX_EDGE, MAX_EDGE
        ));
    }
    
    Ok(data)
}

fn image_to_base64(data: &[u8]) -> String {
    use base64::{engine::general_purpose::STANDARD, Engine};
    STANDARD.encode(data)
}

pub fn execute(name: &str, args: &Value) -> String {
    match name {
        "vision_analyze_image" => {
            let path_str = args.get("image_path").and_then(Value::as_str).unwrap_or("");
            let prompt = args.get("prompt").and_then(Value::as_str).unwrap_or("");
            
            if path_str.is_empty() || prompt.is_empty() {
                return json!({"ok": false, "error": "需要 image_path 和 prompt 参数"}).to_string();
            }
            
            let path = PathBuf::from(path_str);
            match validate_image(&path) {
                Ok(data) => {
                    let base64_data = image_to_base64(&data);
                    json!({
                        "ok": true,
                        "image_path": path.to_string_lossy(),
                        "image_size": data.len(),
                        "image_base64": base64_data,
                        "prompt": prompt,
                        "note": "图片已验证并编码，可发送给 vision 模型"
                    }).to_string()
                }
                Err(e) => json!({"ok": false, "error": e}).to_string(),
            }
        }
        
        "vision_compare_images" => {
            let paths = args.get("image_paths").and_then(Value::as_array);
            let prompt = args.get("prompt").and_then(Value::as_str).unwrap_or("");
            
            let Some(paths) = paths else {
                return json!({"ok": false, "error": "需要 image_paths 参数"}).to_string();
            };
            
            if paths.is_empty() {
                return json!({"ok": false, "error": "至少需要 1 张图片"}).to_string();
            }
            if paths.len() > MAX_IMAGES {
                return json!({"ok": false, "error": format!("最多支持 {} 张图片", MAX_IMAGES)}).to_string();
            }
            
            let mut images = Vec::new();
            let mut errors = Vec::new();
            
            for (i, path_val) in paths.iter().enumerate() {
                let Some(path_str) = path_val.as_str() else {
                    errors.push(format!("第 {} 张图片路径无效", i + 1));
                    continue;
                };
                
                let path = PathBuf::from(path_str);
                match validate_image(&path) {
                    Ok(data) => {
                        images.push(json!({
                            "index": i,
                            "path": path.to_string_lossy(),
                            "size": data.len(),
                            "base64": image_to_base64(&data),
                        }));
                    }
                    Err(e) => {
                        errors.push(format!("第 {} 张图片验证失败: {}", i + 1, e));
                    }
                }
            }
            
            if images.is_empty() {
                return json!({"ok": false, "error": "没有有效的图片", "errors": errors}).to_string();
            }
            
            json!({
                "ok": true,
                "image_count": images.len(),
                "images": images,
                "prompt": prompt,
                "errors": if errors.is_empty() { None } else { Some(errors) },
                "note": "图片已验证并编码，可发送给 vision 模型进行对比"
            }).to_string()
        }
        
        other => json!({"ok": false, "error": format!("未知工具: {}", other)}).to_string(),
    }
}
