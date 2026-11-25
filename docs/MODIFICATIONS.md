# Windows 版 EnergyMind 技能系统增强修改文档

## 修改目标

让 Windows 版支持：
1. 通过对话框选择本地文件夹（不需要手动输入路径）
2. 技能面板中直接操作 `engineering-file-organizer` 技能
3. 显示技能的详细说明（SKILL.md 内容）

---

## 修改文件清单

| 文件 | 修改类型 | 说明 |
|------|---------|------|
| `src-tauri/Cargo.toml` | 添加依赖 | 添加 `tauri-plugin-dialog` |
| `src-tauri/src/lib.rs` | 修改 | 注册 dialog 插件 |
| `src/App.tsx` | 重写 | 添加文件夹选择、技能操作面板 |
| `src/App.css` | 追加 | 添加技能面板样式 |
| `package.json` | 已自动完成 | `npm install @tauri-apps/plugin-dialog` |

---

## 1. src-tauri/Cargo.toml

在 `[dependencies]`  section 中添加：

```toml
tauri-plugin-dialog = "2"
```

完整 dependencies 示例：

```toml
[dependencies]
tauri = { version = "2", features = [] }
tauri-plugin-opener = "2"
tauri-plugin-dialog = "2"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
reqwest = { version = "0.12", default-features = false, features = ["json", "stream", "rustls-tls"] }
futures-util = "0.3"
```

---

## 2. src-tauri/src/lib.rs

在 `tauri::Builder::default()` 后添加 `.plugin(tauri_plugin_dialog::init())`：

```rust
mod lark;
mod llm;
mod mail;
mod office;
mod organize;
mod runner;
mod scripts;
mod settings;
mod skills;

use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

#[tauri::command]
fn open_file(app: AppHandle, path: String) -> Result<(), String> {
    let file = std::path::PathBuf::from(&path);
    if !file.exists() {
        return Err(format!("文件不存在：{path}"));
    }
    app.opener()
        .open_path(path, None::<&str>)
        .map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())  // 添加这一行
        .invoke_handler(tauri::generate_handler![
            settings::load_settings,
            settings::save_settings,
            skills::list_skills,
            llm::chat_stream,
            open_file,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

---

## 3. src/App.tsx（完整重写）

```tsx
import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import "./App.css";
import { Markdown } from "./markdown";
import { SettingsModal } from "./SettingsModal";
import { isTauri, loadConversations, saveConversations } from "./storage";
import type { Conversation, Message, Settings, SkillInfo, ToolTrace } from "./types";

const DEFAULT_SETTINGS: Settings = {
  baseUrl: "https://api.openai.com/v1",
  apiKey: "",
  model: "",
  larkCli: "lark-cli",
  disabledSkills: ["mail"],
};

const SUGGESTIONS = [
  "我今天有哪些会议？",
  "帮我看看今天飞书日历的安排",
  "最近群里提到「排期」的消息有哪些？",
];

const TOOL_LABELS: Record<string, string> = {
  lark_calendar_agenda: "飞书日历",
  lark_search_messages: "飞书消息检索",
  lark_search_chats: "飞书群聊检索",
  lark_list_chats: "飞书群聊列表",
  lark_send_message: "飞书发消息",
  lark_reply_message: "飞书回复消息",
  office_create_excel: "生成 Excel",
  office_create_word: "生成 Word",
  office_create_ppt: "生成 PPT",
  mail_list_inbox: "邮件列表",
  mail_read_message: "读取邮件",
  mail_reply_draft: "回信草稿",
  files_preview_organize: "整理预览",
  files_apply_organize: "工程文件整理",
};

const uid = () =>
  typeof crypto !== "undefined" && "randomUUID" in crypto
    ? crypto.randomUUID()
    : `${Date.now()}-${Math.random().toString(16).slice(2)}`;

function formatTime(timestamp: number): string {
  const pad = (n: number) => String(n).padStart(2, "0");
  const date = new Date(timestamp);
  const today = new Date();
  const yesterday = new Date(today);
  yesterday.setDate(today.getDate() - 1);
  const clock = `${pad(date.getHours())}:${pad(date.getMinutes())}`;
  if (date.toDateString() === today.toDateString()) return `今天 ${clock}`;
  if (date.toDateString() === yesterday.toDateString()) return `昨天 ${clock}`;
  return `${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

function Icon({
  name,
}: {
  name: "plus" | "search" | "chat" | "settings" | "copy" | "clip" | "send" | "spark" | "folder";
}) {
  const paths: Record<string, ReactNode> = {
    plus: <path d="M8 3v10M3 8h10" />,
    search: (
      <>
        <circle cx="7" cy="7" r="4.5" />
        <path d="M10.5 10.5 13 13" />
      </>
    ),
    chat: <path d="M2.5 3.5h11v8h-7l-4 2.5z" />,
    settings: (
      <>
        <circle cx="8" cy="8" r="2.2" />
        <path d="M8 1.8v1.6M8 12.6v1.6M1.8 8h1.6M12.6 8h1.6M3.6 3.6l1.1 1.1M11.3 11.3l1.1 1.1M12.4 3.6l-1.1 1.1M4.7 11.3l-1.1 1.1" />
      </>
    ),
    copy: (
      <>
        <rect x="5.5" y="5.5" width="7" height="7" rx="1.2" />
        <path d="M3.5 10.5v-7h7" />
      </>
    ),
    clip: <path d="M10.5 4.5 5 10a2.1 2.1 0 0 0 3 3l5.5-5.5a3.5 3.5 0 0 0-5-5L3 8" />,
    send: <path d="M8 13V3M4 7l4-4 4 4" />,
    spark: <path d="M8 2.5 9.4 6.6 13.5 8 9.4 9.4 8 13.5 6.6 9.4 2.5 8 6.6 6.6z" />,
    folder: <path d="M2 4.5h4l1.5 2h6.5v6.5H2z" />,
  };
  return (
    <svg
      viewBox="0 0 16 16"
      width="15"
      height="15"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.3"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      {paths[name]}
    </svg>
  );
}

function CopyBtn({ text }: { text: string }) {
  const [copied, setCopied] = useState(false);
  return (
    <button
      className="icon-btn ghost copy-btn"
      title="复制"
      onClick={() => {
        navigator.clipboard?.writeText(text).then(() => {
          setCopied(true);
          setTimeout(() => setCopied(false), 1200);
        });
      }}
    >
      {copied ? <span className="copied">已复制</span> : <Icon name="copy" />}
    </button>
  );
}

function AssistantMeta({ message }: { message: Message }) {
  if (message.streaming && !message.tools.length) {
    return (
      <div className="meta">
        <span className="pulse-dot" />
        <span>正在思考…</span>
      </div>
    );
  }
  if (message.streaming) {
    return (
      <div className="meta">
        <span className="pulse-dot" />
        <span>正在处理，已调用工具 {message.tools.length} 次</span>
      </div>
    );
  }
  if (message.seconds === undefined && !message.tools.length) return null;
  return (
    <div className="meta">
      <span className="meta-dot">·</span>
      <span>
        思考了 {message.seconds ?? 0} 秒，工具调用 {message.tools.length} 次
      </span>
    </div>
  );
}

function ToolTrail({ tools }: { tools: ToolTrace[] }) {
  if (!tools.length) return null;
  return (
    <div className="tool-trail">
      {tools.map((tool) => (
        <span
          key={tool.id}
          className={`tool-chip ${tool.status}`}
          title={tool.output ?? tool.args}
        >
          <span className="tool-dot" />
          {TOOL_LABELS[tool.name] ?? tool.name}
          <em>
            {tool.status === "running" ? "运行中" : tool.status === "error" ? "失败" : "完成"}
          </em>
          {tool.file && (
            <button
              className="tool-open"
              onClick={(event) => {
                event.stopPropagation();
                void invoke("open_file", { path: tool.file });
              }}
            >
              打开
            </button>
          )}
        </span>
      ))}
    </div>
  );
}

// 文件夹选择按钮组件
function FolderPicker({
  onSelect,
  label,
  disabled,
}: {
  onSelect: (path: string) => void;
  label: string;
  disabled?: boolean;
}) {
  const [picking, setPicking] = useState(false);

  const handlePick = async () => {
    if (!isTauri()) return;
    setPicking(true);
    try {
      const selected = await open({
        directory: true,
        multiple: false,
        title: label,
      });
      if (selected && typeof selected === "string") {
        onSelect(selected);
      }
    } catch (err) {
      console.error("选择文件夹失败:", err);
    } finally {
      setPicking(false);
    }
  };

  return (
    <button
      className="folder-pick-btn"
      onClick={() => void handlePick()}
      disabled={disabled || picking}
      title={label}
    >
      <Icon name="folder" />
      {picking ? "选择中…" : label}
    </button>
  );
}

// 技能操作面板 - 针对需要文件夹的技能
function SkillActionPanel({
  skill,
  onRunTool,
}: {
  skill: SkillInfo;
  onRunTool: (toolName: string, args: Record<string, string>) => void;
}) {
  const [sourcePath, setSourcePath] = useState("");
  const [outputPath, setOutputPath] = useState("");

  // 只有 organizer 技能显示文件夹选择
  if (skill.id !== "organizer") return null;

  const canPreview = sourcePath.trim() && outputPath.trim();
  const canApply = canPreview;

  return (
    <div className="skill-action-panel">
      <div className="skill-path-inputs">
        <div className="path-input-group">
          <label>来源物料目录</label>
          <div className="path-input-row">
            <input
              type="text"
              value={sourcePath}
              onChange={(e) => setSourcePath(e.target.value)}
              placeholder="如 530.0166804(C)"
              spellCheck={false}
            />
            <FolderPicker
              label="选择"
              onSelect={(path) => setSourcePath(path)}
            />
          </div>
        </div>
        <div className="path-input-group">
          <label>输出物料目录</label>
          <div className="path-input-row">
            <input
              type="text"
              value={outputPath}
              onChange={(e) => setOutputPath(e.target.value)}
              placeholder="尚不存在的目录"
              spellCheck={false}
            />
            <FolderPicker
              label="选择"
              onSelect={(path) => setOutputPath(path)}
            />
          </div>
        </div>
      </div>
      <div className="skill-actions">
        <button
          className="skill-action-btn preview"
          disabled={!canPreview}
          onClick={() =>
            onRunTool("files_preview_organize", {
              source: sourcePath.trim(),
              output: outputPath.trim(),
            })
          }
        >
          预览整理计划
        </button>
        <button
          className="skill-action-btn apply"
          disabled={!canApply}
          onClick={() =>
            onRunTool("files_apply_organize", {
              source: sourcePath.trim(),
              output: outputPath.trim(),
            })
          }
        >
          执行整理
        </button>
      </div>
      <p className="skill-hint">
        按已确认样例整理 PCB/PCBA 物料资料，先预览确认后再执行
      </p>
    </div>
  );
}

export default function App() {
  const [conversations, setConversations] = useState<Conversation[]>(loadConversations);
  const [activeId, setActiveId] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [draft, setDraft] = useState("");
  const [busy, setBusy] = useState(false);
  const [settings, setSettings] = useState<Settings>(DEFAULT_SETTINGS);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [savingSettings, setSavingSettings] = useState(false);
  const [settingsError, setSettingsError] = useState<string | undefined>();
  const [showSkills, setShowSkills] = useState(false);
  const [skills, setSkills] = useState<SkillInfo[]>([]);
  const [selectedSkill, setSelectedSkill] = useState<SkillInfo | null>(null);

  const streamRef = useRef<{ streamId: string; convId: string; msgId: string } | null>(null);
  const scrollRef = useRef<HTMLDivElement>(null);
  const skillsRef = useRef<HTMLDivElement>(null);

  const active = conversations.find((c) => c.id === activeId) ?? null;
  const messages = active?.messages ?? [];
  const configured = Boolean(settings.apiKey && settings.model);

  useEffect(() => {
    const timer = setTimeout(() => saveConversations(conversations), 400);
    return () => clearTimeout(timer);
  }, [conversations]);

  useEffect(() => {
    if (!isTauri()) return;
    invoke<Settings>("load_settings")
      .then((loaded) => {
        const merged = { ...DEFAULT_SETTINGS, ...loaded };
        setSettings(merged);
        if (!merged.apiKey || !merged.model) setSettingsOpen(true);
      })
      .catch(() => setSettingsOpen(true));
  }, []);

  const patchMessage = useCallback(
    (convId: string, msgId: string, updater: (message: Message) => Message) => {
      setConversations((prev) =>
        prev.map((conversation) =>
          conversation.id !== convId
            ? conversation
            : {
                ...conversation,
                updatedAt: Date.now(),
                messages: conversation.messages.map((message) =>
                  message.id === msgId ? updater(message) : message,
                ),
              },
        ),
      );
    },
    [],
  );

  useEffect(() => {
    if (!isTauri()) return;
    let disposed = false;
    const disposers: Array<() => void> = [];

    const register = <T,>(event: string, handler: (payload: T) => void) => {
      listen<T>(event, (e) => {
        if (!disposed) handler(e.payload);
      }).then((unlisten) => {
        if (disposed) unlisten();
        else disposers.push(unlisten);
      });
    };

    register<{ streamId: string; text: string }>("chat:delta", (payload) => {
      const stream = streamRef.current;
      if (!stream || payload.streamId !== stream.streamId) return;
      patchMessage(stream.convId, stream.msgId, (message) => ({
        ...message,
        content: message.content + payload.text,
      }));
    });

    register<{ streamId: string; id: string; name: string; arguments: unknown }>(
      "chat:tool",
      (payload) => {
        const stream = streamRef.current;
        if (!stream || payload.streamId !== stream.streamId) return;
        const tool: ToolTrace = {
          id: payload.id,
          name: payload.name,
          args: JSON.stringify(payload.arguments ?? {}),
          status: "running",
        };
        patchMessage(stream.convId, stream.msgId, (message) => ({
          ...message,
          tools: [...message.tools.filter((t) => t.id !== tool.id), tool],
        }));
      },
    );

    register<{ streamId: string; id: string; ok: boolean; output: string; file?: string }>(
      "chat:tool_result",
      (payload) => {
        const stream = streamRef.current;
        if (!stream || payload.streamId !== stream.streamId) return;
        patchMessage(stream.convId, stream.msgId, (message) => ({
          ...message,
          tools: message.tools.map((tool) =>
            tool.id === payload.id
              ? {
                  ...tool,
                  status: payload.ok ? "done" : "error",
                  output: payload.output,
                  file: payload.file,
                }
              : tool,
          ),
        }));
      },
    );

    register<{ streamId: string; seconds: number; toolCalls: number }>("chat:done", (payload) => {
      const stream = streamRef.current;
      if (!stream || payload.streamId !== stream.streamId) return;
      patchMessage(stream.convId, stream.msgId, (message) => ({
        ...message,
        streaming: false,
        seconds: payload.seconds,
      }));
    });

    return () => {
      disposed = true;
      disposers.forEach((unlisten) => unlisten());
    };
  }, [patchMessage]);

  const lastLength = messages.length ? (messages[messages.length - 1].content.length ?? 0) : 0;

  useEffect(() => {
    const el = scrollRef.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [activeId, messages.length, lastLength, busy]);

  useEffect(() => {
    if (!showSkills) return;
    const onPointerDown = (event: MouseEvent) => {
      if (skillsRef.current && !skillsRef.current.contains(event.target as Node)) {
        setShowSkills(false);
        setSelectedSkill(null);
      }
    };
    document.addEventListener("mousedown", onPointerDown);
    return () => document.removeEventListener("mousedown", onPointerDown);
  }, [showSkills]);

  const toggleSkill = useCallback(
    async (id: string) => {
      const disabled = settings.disabledSkills ?? [];
      const next = disabled.includes(id)
        ? disabled.filter((item) => item !== id)
        : [...disabled, id];
      const payload = { ...settings, disabledSkills: next };
      setSettings(payload);
      if (!isTauri()) return;
      try {
        await invoke("save_settings", { settings: payload });
      } catch {
        // 保存失败时保持界面状态，下次操作会重试
      }
    },
    [settings],
  );

  useEffect(() => {
    if (!isTauri()) return;
    invoke<SkillInfo[]>("list_skills")
      .then(setSkills)
      .catch(() => setSkills([]));
  }, []);

  // 通过聊天发送工具调用请求
  const runToolViaChat = useCallback(
    (toolName: string, args: Record<string, string>) => {
      const toolLabel = TOOL_LABELS[toolName] ?? toolName;
      const argsText = Object.entries(args)
        .map(([k, v]) => `${k}: ${v}`)
        .join("\n");
      const prompt = `请调用 ${toolLabel} 工具，参数如下：\n${argsText}`;
      setDraft(prompt);
      // 自动发送
      setTimeout(() => {
        void send(prompt);
      }, 100);
    },
    [],
  );

  const send = useCallback(
    async (text?: string) => {
      const content = (text ?? draft).trim();
      if (!content || busy) return;
      if (!isTauri()) return;
      if (!configured) {
        setSettingsError("请先填写 API Key 和模型名称");
        setSettingsOpen(true);
        return;
      }

      const now = Date.now();
      const streamId = uid();
      const userMessage: Message = {
        id: uid(),
        role: "user",
        content,
        tools: [],
        createdAt: now,
      };
      const assistantMessage: Message = {
        id: uid(),
        role: "assistant",
        content: "",
        tools: [],
        createdAt: now,
        streaming: true,
      };
      const history = [...messages, userMessage]
        .filter((message) => message.content.trim())
        .map((message) => ({ role: message.role, content: message.content }));

      const convId = active?.id ?? uid();
      const updated: Conversation = active
        ? { ...active, updatedAt: now, messages: [...active.messages, userMessage, assistantMessage] }
        : {
            id: convId,
            title: content.slice(0, 26),
            updatedAt: now,
            messages: [userMessage, assistantMessage],
          };

      setConversations((prev) =>
        active ? prev.map((c) => (c.id === convId ? updated : c)) : [updated, ...prev],
      );
      setActiveId(convId);
      setDraft("");
      setBusy(true);
      streamRef.current = { streamId, convId, msgId: assistantMessage.id };

      try {
        await invoke("chat_stream", {
          request: {
            streamId,
            messages: history,
            now: new Date().toLocaleString("zh-CN", {
              timeZone: "Asia/Shanghai",
              hour12: false,
            }),
          },
        });
      } catch (error) {
        const text =
          typeof error === "string"
            ? error
            : error instanceof Error
              ? error.message
              : String(error);
        patchMessage(convId, assistantMessage.id, (message) => ({
          ...message,
          streaming: false,
          error: text,
        }));
      } finally {
        streamRef.current = null;
        setBusy(false);
        setConversations((prev) =>
          prev.map((conversation) => ({
            ...conversation,
            messages: conversation.messages.map((message) =>
              message.streaming ? { ...message, streaming: false } : message,
            ),
          })),
        );
      }
    },
    [active, busy, configured, draft, messages, patchMessage],
  );

  const saveSettings = async (next: Settings) => {
    const payload = { ...next, larkCli: next.larkCli.trim() || "lark-cli" };
    setSavingSettings(true);
    setSettingsError(undefined);
    try {
      await invoke("save_settings", { settings: payload });
      setSettings(payload);
      setSettingsOpen(false);
    } catch (error) {
      setSettingsError(
        typeof error === "string" ? error : error instanceof Error ? error.message : String(error),
      );
    } finally {
      setSavingSettings(false);
    }
  };

  const filtered = useMemo(
    () =>
      conversations.filter((conversation) => {
        if (!query.trim()) return true;
        const keyword = query.trim();
        return (
          conversation.title.includes(keyword) ||
          conversation.messages.some((message) => message.content.includes(keyword))
        );
      }),
    [conversations, query],
  );

  return (
    <div className="app">
      <header className="titlebar">
        <div className="titlebar-left">
          <span className="crumb">›</span>
          <span className="doc-title">{active?.title ?? "新会话"}</span>
        </div>
        <div className="titlebar-center">— EnergyMind</div>
        <div className="titlebar-right" />
      </header>

      <div className="body">
        <aside className="sidebar">
          <div className="brand">
            <span className="brand-mark">H</span>
            <span className="brand-name">EnergyMind</span>
          </div>

          <div className="search">
            <Icon name="search" />
            <input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="搜索会话..."
            />
          </div>

          <nav className="nav">
            <button className="nav-item" onClick={() => setActiveId(null)}>
              <Icon name="plus" />
              新建会话
            </button>
            <button
              className="nav-item"
              onClick={() => {
                setSettingsError(undefined);
                setSettingsOpen(true);
              }}
            >
              <Icon name="settings" />
              全局设置
            </button>
          </nav>

          <div className="conv-list">
            {filtered.map((conversation) => (
              <button
                className={conversation.id === activeId ? "conv active" : "conv"}
                key={conversation.id}
                onClick={() => setActiveId(conversation.id)}
              >
                <span className="conv-title">
                  <Icon name="chat" />
                  {conversation.title}
                </span>
                <span className="conv-time">{formatTime(conversation.updatedAt)}</span>
              </button>
            ))}
            {filtered.length === 0 && <p className="conv-empty">还没有会话</p>}
          </div>

          <button
            className="sidebar-foot"
            onClick={() => {
              setSettingsError(undefined);
              setSettingsOpen(true);
            }}
          >
            <span className={configured ? "status-dot ok" : "status-dot"} />
            {configured ? `${settings.model} · 已就绪` : "未配置模型"}
          </button>
        </aside>

        <main className="chat">
          <div className="chat-scroll" ref={scrollRef}>
            {messages.length === 0 ? (
              <div className="empty">
                <div className="empty-mark">H</div>
                <h1>今天想先处理什么？</h1>
                <p>接上你的飞书日历和聊天记录，直接问我就行。</p>
                <div className="suggestions">
                  {SUGGESTIONS.map((suggestion) => (
                    <button
                      key={suggestion}
                      className="suggestion"
                      onClick={() => send(suggestion)}
                    >
                      {suggestion}
                    </button>
                  ))}
                </div>
              </div>
            ) : (
              <div className="thread">
                {messages.map((message) =>
                  message.role === "user" ? (
                    <div className="row-user" key={message.id}>
                      <div className="bubble">{message.content}</div>
                    </div>
                  ) : (
                    <article className="assistant" key={message.id}>
                      <AssistantMeta message={message} />
                      <ToolTrail tools={message.tools} />
                      {message.error ? (
                        <p className="msg-error">{message.error}</p>
                      ) : message.content ? (
                        <Markdown text={message.content} />
                      ) : message.streaming ? (
                        <span className="typing">正在等待模型响应…</span>
                      ) : null}
                      {!message.streaming && message.content && <CopyBtn text={message.content} />}
                    </article>
                  ),
                )}
              </div>
            )}
          </div>

          <div className="composer">
            <div className="composer-box">
              <textarea
                value={draft}
                onChange={(e) => setDraft(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && !e.shiftKey) {
                    e.preventDefault();
                    void send();
                  }
                }}
                placeholder="问点什么，或者让我查飞书…"
                rows={2}
              />
              <div className="composer-actions">
                <div className="skills" ref={skillsRef}>
                  <button
                    className="pill"
                    onClick={() => setShowSkills((value) => !value)}
                    title="可用技能"
                  >
                    <Icon name="spark" />
                    技能
                  </button>
                  {showSkills && (
                    <div className="skills-pop">
                      {skills.map((skill) => {
                        const enabled = !(settings.disabledSkills ?? []).includes(skill.id);
                        const isSelected = selectedSkill?.id === skill.id;
                        return (
                          <div className="skills-item" key={skill.id}>
                            <div className="skills-head">
                              <strong>{skill.name}</strong>
                              <label className="switch">
                                <input
                                  type="checkbox"
                                  checked={enabled}
                                  onChange={() => void toggleSkill(skill.id)}
                                />
                                <span className="slider" />
                              </label>
                            </div>
                            <p>{skill.description}</p>
                            <div className="skills-tools">
                              {skill.tools.map((tool) => (
                                <code key={tool}>{TOOL_LABELS[tool] ?? tool}</code>
                              ))}
                            </div>
                            {skill.id === "mail" && !enabled && (
                              <span className="skills-hint">预留：先配置 Outlook 账号再开启</span>
                            )}
                            {skill.id === "organizer" && enabled && (
                              <div className="skill-detail">
                                <button
                                  className="skill-expand-btn"
                                  onClick={() =>
                                    setSelectedSkill(isSelected ? null : skill)
                                  }
                                >
                                  {isSelected ? "收起" : "使用技能"}
                                </button>
                                {isSelected && (
                                  <SkillActionPanel
                                    skill={skill}
                                    onRunTool={runToolViaChat}
                                  />
                                )}
                              </div>
                            )}
                          </div>
                        );
                      })}
                      {!skills.length && <p className="skills-empty">正在加载技能…</p>}
                    </div>
                  )}
                </div>
                <div className="spacer" />
                <button
                  className="model"
                  onClick={() => {
                    setSettingsError(undefined);
                    setSettingsOpen(true);
                  }}
                  title="切换模型"
                >
                  {settings.model || "选择模型"}
                </button>
                <button className="icon-btn ghost" title="附件">
                  <Icon name="clip" />
                </button>
                <button
                  className="send"
                  onClick={() => void send()}
                  disabled={busy || !draft.trim()}
                  title="发送"
                >
                  <Icon name="send" />
                </button>
              </div>
            </div>
          </div>
        </main>
      </div>

      <SettingsModal
        open={settingsOpen}
        settings={settings}
        saving={savingSettings}
        error={settingsError}
        onClose={() => setSettingsOpen(false)}
        onSave={saveSettings}
      />
    </div>
  );
}
```

---

## 4. src/App.css（追加到文件末尾）

```css
/* ---------- 技能操作面板 ---------- */
.skill-detail {
  margin-top: 8px;
  padding-top: 8px;
  border-top: 1px solid var(--border);
}

.skill-expand-btn {
  font-size: 12px;
  color: var(--accent);
  padding: 4px 8px;
  border-radius: 4px;
  transition: background 0.15s;
}

.skill-expand-btn:hover {
  background: rgba(47, 107, 255, 0.08);
}

.skill-action-panel {
  margin-top: 8px;
  padding: 10px;
  background: #f8f9fa;
  border-radius: 6px;
  border: 1px solid var(--border);
}

.skill-path-inputs {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.path-input-group {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.path-input-group label {
  font-size: 11px;
  color: var(--muted);
  font-weight: 500;
}

.path-input-row {
  display: flex;
  gap: 6px;
  align-items: center;
}

.path-input-row input {
  flex: 1;
  padding: 6px 8px;
  font-size: 12px;
  border: 1px solid var(--border);
  border-radius: 4px;
  background: #fff;
}

.path-input-row input:focus {
  outline: none;
  border-color: var(--accent);
}

.folder-pick-btn {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 6px 10px;
  font-size: 12px;
  color: var(--accent);
  background: rgba(47, 107, 255, 0.08);
  border-radius: 4px;
  white-space: nowrap;
  transition: background 0.15s;
}

.folder-pick-btn:hover:not(:disabled) {
  background: rgba(47, 107, 255, 0.15);
}

.folder-pick-btn:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.skill-actions {
  display: flex;
  gap: 8px;
  margin-top: 10px;
}

.skill-action-btn {
  flex: 1;
  padding: 7px 12px;
  font-size: 12px;
  font-weight: 500;
  border-radius: 4px;
  transition: all 0.15s;
}

.skill-action-btn.preview {
  color: var(--accent);
  background: rgba(47, 107, 255, 0.08);
  border: 1px solid rgba(47, 107, 255, 0.2);
}

.skill-action-btn.preview:hover:not(:disabled) {
  background: rgba(47, 107, 255, 0.15);
}

.skill-action-btn.apply {
  color: #fff;
  background: var(--accent);
}

.skill-action-btn.apply:hover:not(:disabled) {
  background: #2560e0;
}

.skill-action-btn:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}

.skill-hint {
  margin-top: 8px;
  font-size: 11px;
  color: var(--muted);
  line-height: 1.4;
}
```

---

## 验证步骤

修改完成后，按以下步骤验证：

1. **安装依赖**
   ```bash
   cd <PROJECT_DIR>
   npm install
   ```

2. **编译 Rust**
   ```bash
   cd src-tauri
   cargo build
   ```

3. **启动开发服务器**
   ```bash
   cd ..
   npm run tauri dev
   ```

4. **验证功能**
   - 点击"技能"按钮
   - 找到"工程文件整理"技能
   - 点击"使用技能"
   - 应该看到来源/输出目录输入框和"选择"按钮
   - 点击"选择"按钮应弹出文件夹选择对话框
   - 选择目录后路径自动填入
   - 点击"预览整理计划"应发送消息给 AI

---

## 注意事项

1. **DLP 加密问题**：如果文件被企业加密软件锁定，不要用 `python.exe` 直接写文件，改用 VS Code / Trae 等编辑器保存。

2. **文件夹选择**：`tauri-plugin-dialog` 在 Windows 上使用系统原生对话框。

3. **技能触发方式**：目前通过聊天消息触发工具调用，AI 会解析参数并执行。

4. **后续扩展**：如需支持更多技能（如 ecology、charts），需要在 `skills.rs` 中添加定义，并在前端添加对应的操作面板。
