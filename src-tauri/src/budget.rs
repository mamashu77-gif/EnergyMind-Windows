use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};

// 默认预算限制
const DEFAULT_TOOL_CALL_LIMIT: usize = 50;
const DEFAULT_TIME_LIMIT_SECS: u64 = 300; // 5 分钟

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetConfig {
    pub tool_call_limit: usize,
    pub time_limit_secs: u64,
    pub enabled: bool,
}

impl Default for BudgetConfig {
    fn default() -> Self {
        Self {
            tool_call_limit: DEFAULT_TOOL_CALL_LIMIT,
            time_limit_secs: DEFAULT_TIME_LIMIT_SECS,
            enabled: true,
        }
    }
}

#[derive(Debug, Clone)]
struct SessionBudget {
    tool_calls: usize,
    start_time: std::time::Instant,
    limit: usize,
    time_limit: std::time::Duration,
}

static SESSION_BUDGETS: std::sync::LazyLock<Mutex<HashMap<String, SessionBudget>>> = std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetStatus {
    pub stream_id: String,
    pub tool_calls_used: usize,
    pub tool_calls_limit: usize,
    pub time_elapsed_secs: u64,
    pub time_limit_secs: u64,
    pub exceeded: bool,
    pub exceeded_reason: Option<String>,
}

pub fn init_session(stream_id: &str, config: &BudgetConfig) {
    if !config.enabled {
        return;
    }

    let mut budgets = SESSION_BUDGETS.lock().unwrap_or_else(|e| e.into_inner());
    budgets.insert(
        stream_id.to_string(),
        SessionBudget {
            tool_calls: 0,
            start_time: std::time::Instant::now(),
            limit: config.tool_call_limit,
            time_limit: std::time::Duration::from_secs(config.time_limit_secs),
        },
    );
}

pub fn check_budget(stream_id: &str) -> Result<(), String> {
    let budgets = SESSION_BUDGETS.lock().unwrap_or_else(|e| e.into_inner());
    
    if let Some(budget) = budgets.get(stream_id) {
        // 检查工具调用次数
        if budget.tool_calls >= budget.limit {
            return Err(format!(
                "工具调用次数已达上限 ({}/{})",
                budget.tool_calls, budget.limit
            ));
        }
        
        // 检查时间限制
        let elapsed = budget.start_time.elapsed();
        if elapsed > budget.time_limit {
            return Err(format!(
                "会话时间已达上限 ({} 秒)",
                elapsed.as_secs()
            ));
        }
    }
    
    Ok(())
}

pub fn record_tool_call(stream_id: &str) -> Result<BudgetStatus, String> {
    let mut budgets = SESSION_BUDGETS.lock().unwrap_or_else(|e| e.into_inner());
    
    if let Some(budget) = budgets.get_mut(stream_id) {
        budget.tool_calls += 1;
        
        let elapsed = budget.start_time.elapsed();
        let exceeded = budget.tool_calls >= budget.limit || elapsed > budget.time_limit;
        let exceeded_reason = if budget.tool_calls >= budget.limit {
            Some(format!("工具调用次数已达上限 ({}/{})", budget.tool_calls, budget.limit))
        } else if elapsed > budget.time_limit {
            Some(format!("会话时间已达上限 ({} 秒)", elapsed.as_secs()))
        } else {
            None
        };
        
        Ok(BudgetStatus {
            stream_id: stream_id.to_string(),
            tool_calls_used: budget.tool_calls,
            tool_calls_limit: budget.limit,
            time_elapsed_secs: elapsed.as_secs(),
            time_limit_secs: budget.time_limit.as_secs(),
            exceeded,
            exceeded_reason,
        })
    } else {
        Err("会话预算未初始化".to_string())
    }
}

pub fn get_status(stream_id: &str) -> Option<BudgetStatus> {
    let budgets = SESSION_BUDGETS.lock().unwrap_or_else(|e| e.into_inner());
    
    budgets.get(stream_id).map(|budget| {
        let elapsed = budget.start_time.elapsed();
        let exceeded = budget.tool_calls >= budget.limit || elapsed > budget.time_limit;
        let exceeded_reason = if budget.tool_calls >= budget.limit {
            Some(format!("工具调用次数已达上限 ({}/{})", budget.tool_calls, budget.limit))
        } else if elapsed > budget.time_limit {
            Some(format!("会话时间已达上限 ({} 秒)", elapsed.as_secs()))
        } else {
            None
        };
        
        BudgetStatus {
            stream_id: stream_id.to_string(),
            tool_calls_used: budget.tool_calls,
            tool_calls_limit: budget.limit,
            time_elapsed_secs: elapsed.as_secs(),
            time_limit_secs: budget.time_limit.as_secs(),
            exceeded,
            exceeded_reason,
        }
    })
}

pub fn cleanup_session(stream_id: &str) {
    let mut budgets = SESSION_BUDGETS.lock().unwrap_or_else(|e| e.into_inner());
    budgets.remove(stream_id);
}

pub fn emit_status(app: &AppHandle, status: &BudgetStatus) {
    let _ = app.emit("budget:status", status);
}

pub fn emit_exceeded(app: &AppHandle, status: &BudgetStatus) {
    let _ = app.emit("budget:exceeded", status);
}
