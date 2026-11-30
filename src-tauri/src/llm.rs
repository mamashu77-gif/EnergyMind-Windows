use crate::{budget, settings};
use futures_util::StreamExt;
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

const STREAM_IDLE_TIMEOUT: Duration = Duration::from_secs(60);
const TOOL_EXEC_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatRequest {
    pub stream_id: String,
    pub messages: Vec<ChatMessage>,
    #[serde(default)]
    pub now: Option<String>,
}

#[derive(Default, Clone)]
struct ToolCallAcc {
    id: String,
    name: String,
    arguments: String,
}

fn tool_label(name: &str) -> String {
    match name {
        "files_apply_organize" => "工程文件整理",
        "office_create_excel" => "生成 Excel",
        "office_create_word" => "生成 Word",
        "office_create_ppt" => "生成 PPT",
        "mail_reply_draft" => "回信草稿",
        "lark_send_message" => "飞书发消息",
        "lark_reply_message" => "飞书回复消息",
        "lark_docs_create" => "创建云文档",
        "lark_bitable_create_record" => "创建多维表格记录",
        "lark_task_create" => "创建飞书任务",
        "schedule_create_task" => "创建定时任务",
        "schedule_delete_task" => "删除定时任务",
        "files_write_file" => "写入文件",
        "files_edit_file" => "编辑文件",
        "skill_read" => "读取技能",
        "skill_import" => "导入技能包",
        "skill_save" => "保存技能",
        _ => name,
    }
    .to_string()
}

fn slice(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_string();
    }
    let head: String = text.chars().take(limit).collect();
    format!("{head}...")
}

async fn next_with_idle_timeout<S>(
    stream: &mut S,
    idle: Duration,
) -> Result<Option<S::Item>, String>
where
    S: futures_util::Stream + Unpin,
{
    match tokio::time::timeout(idle, stream.next()).await {
        Ok(item) => Ok(item),
        Err(_) => Err(format!(
            "模型响应超时：{} 秒内未收到新数据，请重试",
            idle.as_secs()
        )),
    }
}

fn has_finish_reason(value: &Value) -> bool {
    value
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|choices| choices.first())
        .and_then(|choice| choice.get("finish_reason"))
        .map(|reason| !reason.is_null())
        .unwrap_or(false)
}

fn tool_message(id: &str, content: &str) -> Value {
    json!({ "role": "tool", "tool_call_id": id, "content": content })
}

fn tool_error_output(error: String) -> String {
    json!({ "ok": false, "error": error }).to_string()
}

fn budget_exceeded_output(error: &str) -> String {
    json!({ "ok": false, "error": format!("预算超限: {error}") }).to_string()
}

fn final_answer_body(model: &str, messages: &[Value], tools: Vec<Value>) -> Value {
    let mut final_messages = messages.to_vec();
    final_messages.push(json!({
        "role": "user",
        "content": "工具调用轮次已达上限。请不要再调用任何工具，直接基于已有的工具结果给出最终答复；缺失的信息请明确说明，不要编造。"
    }));

    let mut body = json!({
        "model": model,
        "messages": final_messages,
        "stream": false,
    });
    if !tools.is_empty() {
        body["tools"] = Value::Array(tools);
        body["tool_choice"] = Value::String("none".to_string());
    }
    body
}

async fn synthesize_final_answer(
    app: &AppHandle,
    client: &reqwest::Client,
    url: &str,
    cfg: &settings::Settings,
    messages: &[Value],
    sid: &str,
) -> Result<(), String> {
    let tools = crate::skills::tool_definitions(&cfg.disabled_skills);
    let body = final_answer_body(cfg.model.trim(), messages, tools);

    let resp = client
        .post(url)
        .bearer_auth(cfg.api_key.trim())
        .timeout(Duration::from_secs(120))
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("生成最终总结失败: {e}"))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err(format!(
            "生成最终总结失败: 模型接口返回 {status}: {}",
            slice(text.trim(), 400)
        ));
    }

    let value: Value = resp
        .json()
        .await
        .map_err(|e| format!("解析最终总结失败: {e}"))?;
    let text = value["choices"][0]["message"]["content"]
        .as_str()
        .unwrap_or("")
        .trim();
    if text.is_empty() {
        return Err("工具调用轮次已达上限，但模型未返回总结，请缩短问题后重试".to_string());
    }

    let _ = app.emit(
        "chat:delta",
        json!({
            "streamId": sid,
            "text": format!("（工具调用轮次已达上限，以下基于已获取的信息总结）\n\n{text}"),
        }),
    );
    Ok(())
}

async fn execute_tool_with_timeout<F>(job: F) -> Result<String, String>
where
    F: FnOnce() -> String + Send + 'static,
{
    match tokio::time::timeout(
        TOOL_EXEC_TIMEOUT,
        tauri::async_runtime::spawn_blocking(job),
    )
    .await
    {
        Ok(result) => result.map_err(|e| format!("执行工具失败: {e}")),
        Err(_) => Err(format!(
            "工具执行超时（{} 秒），已中断本次操作",
            TOOL_EXEC_TIMEOUT.as_secs()
        )),
    }
}

fn system_prompt(now: Option<&str>) -> String {
    let now = now.unwrap_or("未知");
    format!(
        "你是 EnergyMind，一个运行在用户 Windows 桌面上的工作助手。当前时间：{now}（北京时间，Asia/Shanghai）。\n\
         规则：\n\
         1. 涉及飞书日历、会议、聊天记录的问题，必须先调用对应工具，再基于工具返回的真实数据回答，绝对不要编造数据。\n\
         2. 工具没有返回数据时，明确说明“没有查到”，并说明查询的时间范围。\n\
         3. 用简体中文回答，简洁直接；可以使用 Markdown（列表、表格、加粗）。\n\
         4. 时间一律按北京时间表述；未说明年份时按当前年份推算。\n\
         5. 不要输出“我将要调用工具”之类的过程描述，直接给结论。\n\
         6. 当需要对比数据时，可以用 ```chart 代码块输出柱状图，内容为 JSON，例如 {{\"title\":\"标题\",\"data\":[{{\"label\":\"项目\",\"value\":2}}]}}。\n\
         7. 用户要求做表、写报告、做汇报材料时，必须调用 office_create_excel / office_create_word / office_create_ppt 生成可编辑文件，把完整内容写进工具参数；不要只输出 Markdown 冒充文件。生成后在回答里说明保存位置。\n\
         8. 涉及邮件时先调用 mail_list_inbox 查看，再按需 mail_read_message；只有用户明确要求回信时才调用 mail_reply_draft，并说明“已生成草稿、未发送”，绝不能声称邮件已发送。\n\
         9. 飞书发消息 / 回复消息是写操作：先确认群聊（lark_search_chats）和内容，用户没有明确要求时不要发送；发送后在回答里说明已发出的对象。\n\
         10. 整理 PCB/PCBA 物料资料时，先用 files_preview_organize 生成计划，多候选、命名不符、目标冲突要提问，不要猜；资料缺失不阻断，按现有资料输出；具体缺哪个文件只写在离资料最近的目录上，其直接上级只写缺资料的子目录名，顶层 `工程文件` 不加标注；整组缺失也要建带标注的空目录，用户明确同意后再调用 files_apply_organize；执行后必须复述报告里的 missing 和 annotated_folders，只依据路径和文件名，不解析文档内容，不移动或删除来源文件。"
    )
}

#[tauri::command]
pub async fn chat_stream(app: AppHandle, request: ChatRequest) -> Result<(), String> {
    let sid = request.stream_id.clone();
    let started = Instant::now();
    let result = chat_stream_inner(&app, request).await;
    let tool_calls = result.as_ref().map(|count| *count).unwrap_or(0);

    // 无论成功还是失败都发送结束事件，避免前端一直停在“正在处理”。
    let _ = app.emit(
        "chat:done",
        json!({
            "streamId": sid,
            "seconds": (started.elapsed().as_millis() as f64 / 1000.0 * 10.0).round() / 10.0,
            "toolCalls": tool_calls,
        }),
    );
    budget::cleanup_session(&sid);
    result.map(|_| ())
}

async fn chat_stream_inner(app: &AppHandle, request: ChatRequest) -> Result<usize, String> {
    let cfg = settings::read(app)?;
    if cfg.api_key.trim().is_empty() {
        return Err("请先在设置中填写 API Key".to_string());
    }
    if cfg.model.trim().is_empty() {
        return Err("请先在设置中填写模型名称".to_string());
    }

    // 初始化预算控制
    let budget_config = budget::BudgetConfig::default();
    budget::init_session(&request.stream_id, &budget_config);

    let url = format!(
        "{}/chat/completions",
        cfg.base_url.trim().trim_end_matches('/')
    );
    let client = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;

    let sid = request.stream_id.clone();
    let mut system = system_prompt(request.now.as_deref());
    system.push_str("\n\n工具调用轮次有限，请合并同类查询并尽量在同一轮并行调用；同一接口失败后不要反复重试超过一次。");
    system.push_str("\n\n");
    system.push_str(&crate::skills::index_prompt(&cfg.disabled_skills));
    let mut messages: Vec<Value> = vec![json!({
        "role": "system",
        "content": system,
    })];
    for m in &request.messages {
        if m.content.trim().is_empty() {
            continue;
        }
        messages.push(json!({ "role": m.role, "content": m.content }));
    }

    let mut tool_count: usize = 0;
    let max_rounds = cfg.max_tool_rounds.clamp(1, 30);
    let mut budget_exhausted = false;

    for _round in 0..max_rounds {
        let body = json!({
            "model": cfg.model.trim(),
            "messages": messages,
            "stream": true,
            "tools": crate::skills::tool_definitions(&cfg.disabled_skills),
            "tool_choice": "auto",
        });

        let resp = client
            .post(&url)
            .bearer_auth(cfg.api_key.trim())
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("请求模型接口失败: {e}"))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return Err(format!("模型接口返回 {status}: {}", slice(text.trim(), 400)));
        }

        let mut content = String::new();
        let mut calls: Vec<ToolCallAcc> = Vec::new();
        let mut buf = String::new();
        let mut stream = resp.bytes_stream();

        'stream: loop {
            let chunk = match next_with_idle_timeout(&mut stream, STREAM_IDLE_TIMEOUT).await? {
                Some(chunk) => chunk,
                None => break 'stream,
            };
            let chunk = chunk.map_err(|e| format!("读取流式响应失败: {e}"))?;
            buf.push_str(&String::from_utf8_lossy(&chunk));
            while let Some(pos) = buf.find('\n') {
                let line: String = buf.drain(..=pos).collect();
                let line = line.trim();
                let Some(data) = line.strip_prefix("data:") else {
                    continue;
                };
                let data = data.trim();
                if data == "[DONE]" {
                    break 'stream;
                }
                if data.is_empty() {
                    continue;
                }
                let Ok(value) = serde_json::from_str::<Value>(data) else {
                    continue;
                };
                if let Some(err) = value.get("error") {
                    return Err(format!("模型返回错误: {err}"));
                }
                let delta = &value["choices"][0]["delta"];
                if let Some(text) = delta["content"].as_str() {
                    if !text.is_empty() {
                        content.push_str(text);
                        let _ = app.emit(
                            "chat:delta",
                            json!({ "streamId": sid, "text": text }),
                        );
                    }
                }
                if let Some(tcs) = delta["tool_calls"].as_array() {
                    for tc in tcs {
                        let idx = tc["index"].as_u64().unwrap_or(0) as usize;
                        while calls.len() <= idx {
                            calls.push(ToolCallAcc::default());
                        }
                        let slot = &mut calls[idx];
                        if let Some(id) = tc["id"].as_str() {
                            if !id.is_empty() {
                                slot.id = id.to_string();
                            }
                        }
                        if let Some(name) = tc["function"]["name"].as_str() {
                            if !name.is_empty() {
                                slot.name = name.to_string();
                            }
                        }
                        if let Some(args) = tc["function"]["arguments"].as_str() {
                            slot.arguments.push_str(args);
                        }
                    }
                }
                if has_finish_reason(&value) {
                    break 'stream;
                }
            }
        }

        if calls.is_empty() {
            return Ok(tool_count);
        }

        for (i, call) in calls.iter_mut().enumerate() {
            if call.id.is_empty() {
                call.id = format!("call_{tool_count}_{i}");
            }
        }

        let tool_calls: Vec<Value> = calls
            .iter()
            .map(|c| {
                json!({
                    "id": c.id,
                    "type": "function",
                    "function": {
                        "name": c.name,
                        "arguments": if c.arguments.trim().is_empty() { "{}".to_string() } else { c.arguments.clone() },
                    }
                })
            })
            .collect();

        messages.push(json!({
            "role": "assistant",
            "content": if content.is_empty() { Value::Null } else { Value::String(content) },
            "tool_calls": tool_calls,
        }));

        for call in &calls {
            let args: Value = serde_json::from_str(if call.arguments.trim().is_empty() {
                "{}"
            } else {
                call.arguments.as_str()
            })
            .unwrap_or_else(|_| json!({}));

            let _ = app.emit(
                "chat:tool",
                json!({ "streamId": sid, "id": call.id, "name": call.name, "arguments": args }),
            );

            tool_count += 1;
            let name = call.name.clone();
            let args_for_worker = args.clone();

            // 检查预算
            if let Err(e) = budget::check_budget(&sid) {
                budget_exhausted = true;
                let output = budget_exceeded_output(&e);
                let _ = app.emit(
                    "chat:tool_result",
                    json!({
                        "streamId": sid,
                        "id": call.id,
                        "ok": false,
                        "output": output,
                    }),
                );
                messages.push(tool_message(&call.id, &output));
                continue;
            }

            // 记录工具调用
            if let Ok(status) = budget::record_tool_call(&sid) {
                budget::emit_status(app, &status);
                if status.exceeded {
                    budget::emit_exceeded(app, &status);
                }
            }

            let output = if crate::guard::needs_guard(&name) {
                let label = tool_label(&name);
                match crate::guard::request_guard(app, &name, &label, &args_for_worker).await {
                    Ok(response) if response.allowed => {
                        let cfg_for_worker = cfg.clone();
                        let name_for_worker = name.clone();
                        let args_for_worker2 = args_for_worker.clone();
                        execute_tool_with_timeout(move || {
                            crate::skills::execute(&name_for_worker, &args_for_worker2, &cfg_for_worker)
                        })
                        .await
                        .unwrap_or_else(tool_error_output)
                    }
                    Ok(response) => match response.reason {
                        Some(reason) if !reason.trim().is_empty() => {
                            format!("用户拒绝执行此操作：{reason}")
                        }
                        _ => "用户拒绝执行此操作".to_string(),
                    },
                    Err(e) => tool_error_output(format!("安全确认失败，操作未执行：{e}")),
                }
            } else {
                let cfg_for_worker = cfg.clone();
                let name_for_worker = name.clone();
                let args_for_worker2 = args_for_worker.clone();
                execute_tool_with_timeout(move || {
                    crate::skills::execute(&name_for_worker, &args_for_worker2, &cfg_for_worker)
                })
                .await
                .unwrap_or_else(tool_error_output)
            };

            let parsed = serde_json::from_str::<Value>(&output).ok();
            let ok = parsed
                .as_ref()
                .map(|v| v.get("ok").and_then(Value::as_bool).unwrap_or(true))
                .unwrap_or(false);
            let file = parsed
                .as_ref()
                .and_then(|v| v.get("file"))
                .and_then(Value::as_str)
                .map(str::to_string);
            let _ = app.emit(
                "chat:tool_result",
                json!({
                    "streamId": sid,
                    "id": call.id,
                    "ok": ok,
                    "file": file,
                    "output": slice(output.trim(), 300),
                }),
            );

            messages.push(tool_message(&call.id, &output));
        }

        if budget_exhausted {
            break;
        }
    }

    synthesize_final_answer(app, &client, &url, &cfg, &messages, &sid).await?;
    Ok(tool_count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_finish_reason() {
        assert!(has_finish_reason(&json!({
            "choices": [{ "finish_reason": "stop" }]
        })));
        assert!(!has_finish_reason(&json!({
            "choices": [{ "finish_reason": null }]
        })));
    }

    #[test]
    fn final_answer_turn_disables_tools() {
        let messages = vec![json!({ "role": "user", "content": "写一份总结" })];
        let body = final_answer_body(
            "test-model",
            &messages,
            vec![json!({ "type": "function", "function": { "name": "lark_search_messages" } })],
        );

        assert_eq!(body["stream"], false);
        assert_eq!(body["tool_choice"], "none");
        assert_eq!(body["messages"].as_array().unwrap().len(), 2);
        assert_eq!(body["messages"][1]["role"], "user");
    }

    #[test]
    fn budget_exceeded_round_still_replies_to_every_tool_call() {
        let output = budget_exceeded_output("300 秒");
        assert_eq!(serde_json::from_str::<Value>(&output).unwrap()["ok"], false);

        let message = tool_message("call_1", &output);
        assert_eq!(message["role"], "tool");
        assert_eq!(message["tool_call_id"], "call_1");
        assert_eq!(message["content"], output);
    }
}
