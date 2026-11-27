import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import "./App.css";
import { Markdown } from "./markdown";
import { MODEL_LABELS, SettingsModal } from "./SettingsModal";
import { isTauri, loadConversations, saveConversations } from "./storage";
import type {
  BudgetStatus,
  Conversation,
  GuardRequest,
  ImportedSkill,
  Message,
  Settings,
  SkillInfo,
  ToolTrace,
} from "./types";

const DEFAULT_SETTINGS: Settings = {
  baseUrl: "https://api.example.com/v1",
  apiKey: "",
  model: "local-model",
  larkCli: "lark-cli",
  disabledSkills: ["mail"],
  maxToolRounds: 12,
};

const SUGGESTIONS = [
  "我今天有哪些会议？",
  "帮我看看今天飞书日历的安排",
  "最近群里提到「排期」的消息有哪些？",
];

const FALLBACK_MODELS = [
  "local-model",
  "DeepSeek-V4.1-Flash-1017",
  "deepseek-v4.1-flash",
  "Kimi_K3",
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

// 技能卡片的本地排序缓存
const SKILL_ORDER_KEY = "energymind.skill-order";

// 每个技能的常用示例：点击即可填入输入框，降低上手门槛
const SKILL_EXAMPLES: Record<string, string[]> = {
  feishu: [
    "我今天有哪些会议？",
    "最近群里提到「排期」的消息有哪些？",
    "帮我给张三发消息：周会改到下午三点",
  ],
  office: ["帮我生成一个项目排期 Excel", "写一份本周周报 Word", "做一个产品介绍 PPT"],
  mail: ["看下我收件箱最近的邮件", "帮我给这封邮件写个回复草稿"],
  organizer: ["整理物料目录 530.0166804(C) 的工程文件"],
  charts: ["分析这个 CSV 文件并出图", "对比这两份测试波形，定位异常时段"],
  schedule: ["每周五 18:00 提醒我汇总质量记录"],
  vision: ["识别这张截图里的文字", "对比这两张设计稿的差异"],
  mcp: ["列出已配置的 MCP 服务器"],
  sync: ["检查 OneDrive 同步状态"],
  files: ["列出当前目录结构", "读一下这个日志文件的最后 50 行"],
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
  onRunTool: (toolName: string, args: Record<string, unknown>) => void;
}) {
  const [sourcePath, setSourcePath] = useState("");
  const [outputPath, setOutputPath] = useState("");

  const previewTool = skill.tools.includes("files_preview_organize")
    ? "files_preview_organize"
    : skill.tools.find((tool) => tool.endsWith("_organize"));
  const applyTool = skill.tools.includes("files_apply_organize")
    ? "files_apply_organize"
    : previewTool;
  if (!previewTool || !applyTool) return null;
  const dynamicTool = previewTool !== "files_preview_organize";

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
            onRunTool(
              previewTool,
              dynamicTool
                ? { source: sourcePath.trim(), output: outputPath.trim(), apply: false }
                : { source: sourcePath.trim(), output: outputPath.trim() },
            )
          }
        >
          预览整理计划
        </button>
        <button
          className="skill-action-btn apply"
          disabled={!canApply}
          onClick={() =>
            onRunTool(
              applyTool,
              dynamicTool
                ? { source: sourcePath.trim(), output: outputPath.trim(), apply: true }
                : { source: sourcePath.trim(), output: outputPath.trim() },
            )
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

function SkillVersions({
  skillId,
  current,
  onRestored,
}: {
  skillId: string;
  current?: string;
  onRestored: () => void;
}) {
  const [versions, setVersions] = useState<string[]>([]);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(() => {
    invoke<string[]>("skill_versions", { id: skillId })
      .then(setVersions)
      .catch(() => setVersions([]));
  }, [skillId]);

  useEffect(() => {
    load();
  }, [load]);

  if (versions.length <= 1) return null;

  const restore = async (version: string) => {
    if (version === current) return;
    setBusy(version);
    setError(null);
    try {
      await invoke<string>("restore_skill_version", { id: skillId, version });
      load();
      onRestored();
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(null);
    }
  };

  return (
    <div className="skill-block">
      <h3>版本历史</h3>
      <div className="skill-version-list">
        {versions.map((version) => {
          const isCurrent = version === current;
          return (
            <button
              key={version}
              className={`skill-version${isCurrent ? " current" : ""}`}
              disabled={busy !== null || isCurrent}
              onClick={() => void restore(version)}
            >
              v{version}
              {isCurrent ? " · 当前" : busy === version ? " · 恢复中" : " · 恢复"}
            </button>
          );
        })}
      </div>
      {error && <p className="form-error">{error}</p>}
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
  const [view, setView] = useState<"chat" | "skills">("chat");
  const [skills, setSkills] = useState<SkillInfo[]>([]);
  const [activeSkillId, setActiveSkillId] = useState<string | null>(null);
  const [importingSkill, setImportingSkill] = useState(false);
  const [skillImportError, setSkillImportError] = useState<string | null>(null);
  const [skillImportNotice, setSkillImportNotice] = useState<string | null>(null);
  const [showModelSelector, setShowModelSelector] = useState(false);
  const [availableModels, setAvailableModels] = useState<string[]>([]);

  const [guardRequest, setGuardRequest] = useState<GuardRequest | null>(null);
  const [budgetStatus, setBudgetStatus] = useState<BudgetStatus | null>(null);

  const streamRef = useRef<{ streamId: string; convId: string; msgId: string } | null>(null);
  const scrollRef = useRef<HTMLDivElement>(null);
  const composerRef = useRef<HTMLTextAreaElement>(null);
  const modelSelectorRef = useRef<HTMLDivElement>(null);

  // 技能卡片顺序：拖动顶部把手调整，保存在本地
  const [skillOrder, setSkillOrder] = useState<string[]>(() => {
    try {
      const raw = localStorage.getItem(SKILL_ORDER_KEY);
      const parsed = raw ? (JSON.parse(raw) as unknown) : null;
      return Array.isArray(parsed) ? parsed.filter((id): id is string => typeof id === "string") : [];
    } catch {
      return [];
    }
  });
  const [draggingSkillId, setDraggingSkillId] = useState<string | null>(null);
  const [dropTarget, setDropTarget] = useState<{ id: string; after: boolean } | null>(null);

  const orderedSkills = useMemo(() => {
    if (!skillOrder.length) return skills;
    const rank = new Map(skillOrder.map((id, index) => [id, index]));
    return [...skills].sort(
      (a, b) =>
        (rank.get(a.id) ?? Number.MAX_SAFE_INTEGER) - (rank.get(b.id) ?? Number.MAX_SAFE_INTEGER),
    );
  }, [skills, skillOrder]);

  const moveSkill = useCallback(
    (fromId: string, toId: string, after: boolean) => {
      if (!fromId || fromId === toId) return;
      setSkillOrder((prev) => {
        const base = (prev.length ? prev : skills.map((s) => s.id)).filter((id) => id !== fromId);
        const index = base.indexOf(toId);
        if (index < 0) return prev;
        base.splice(index + (after ? 1 : 0), 0, fromId);
        try {
          localStorage.setItem(SKILL_ORDER_KEY, JSON.stringify(base));
        } catch {
          // 本地存储不可用时仅本次生效
        }
        return base;
      });
    },
    [skills],
  );

  const active = conversations.find((c) => c.id === activeId) ?? null;
  const messages = active?.messages ?? [];
  const configured = Boolean(settings.apiKey && settings.model);
  const activeSkill =
    orderedSkills.find((skill) => skill.id === activeSkillId) ?? orderedSkills[0] ?? null;
  const activeSkillEnabled = activeSkill
    ? !(settings.disabledSkills ?? []).includes(activeSkill.id)
    : false;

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
        // Only require API Key, model has default value
        if (!merged.apiKey) setSettingsOpen(true);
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

    register<GuardRequest>("guard:request", (payload) => {
      setGuardRequest(payload);
    });

    register<BudgetStatus>("budget:status", (payload) => {
      setBudgetStatus(payload);
    });

    register<BudgetStatus>("budget:exceeded", (payload) => {
      setBudgetStatus(payload);
    });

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
    if (!showModelSelector) return;
    const onPointerDown = (event: MouseEvent) => {
      if (modelSelectorRef.current && !modelSelectorRef.current.contains(event.target as Node)) {
        setShowModelSelector(false);
      }
    };
    document.addEventListener("mousedown", onPointerDown);
    return () => document.removeEventListener("mousedown", onPointerDown);
  }, [showModelSelector]);

  // 删除对话
  const deleteConversation = useCallback((id: string) => {
    setConversations((prev) => prev.filter((c) => c.id !== id));
    if (activeId === id) {
      setActiveId(null);
    }
  }, [activeId]);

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

  // 点击技能示例：自动开启该技能、填入输入框并聚焦，减少操作步骤
  const applySkillExample = useCallback(
    (skill: SkillInfo, prompt: string) => {
      if ((settings.disabledSkills ?? []).includes(skill.id)) {
        void toggleSkill(skill.id);
      }
      setDraft(prompt);
      setView("chat");
      setTimeout(() => composerRef.current?.focus(), 0);
    },
    [settings.disabledSkills, toggleSkill],
  );

  const loadSkills = useCallback(async (): Promise<SkillInfo[]> => {
    if (!isTauri()) return [];
    try {
      const list = await invoke<SkillInfo[]>("list_skills");
      setSkills(list);
      return list;
    } catch {
      setSkills([]);
      return [];
    }
  }, []);

  const importSkill = useCallback(async () => {
    if (!isTauri() || importingSkill) return;
    setImportingSkill(true);
    setSkillImportError(null);
    setSkillImportNotice(null);
    try {
      const selected = await open({
        directory: true,
        multiple: false,
        title: "选择技能文件夹（含 SKILL.md）",
      });
      if (!selected || typeof selected !== "string") return;

      let result: ImportedSkill;
      try {
        result = await invoke<ImportedSkill>("import_skill", {
          path: selected,
          replace: false,
        });
      } catch (error) {
        const message = typeof error === "string" ? error : String(error);
        if (!message.startsWith("SKILL_EXISTS:")) throw error;
        const id = message.slice("SKILL_EXISTS:".length);
        if (!window.confirm(`技能「${id}」已存在，是否用所选版本替换？`)) return;
        result = await invoke<ImportedSkill>("import_skill", {
          path: selected,
          replace: true,
        });
      }

      await loadSkills();
      setActiveSkillId(
        result.id === "engineering-file-organizer" ? "organizer" : result.id,
      );
      const displayName =
        result.id === "engineering-file-organizer"
          ? "工程文件整理（PCB/PCBA 发板资料）"
          : result.name;
      setSkillImportNotice(
        `${result.replaced ? "已更新" : "已导入"}「${displayName}」（${result.id}，v${result.version}）`,
      );
    } catch (error) {
      setSkillImportError(
        typeof error === "string"
          ? error
          : error instanceof Error
            ? error.message
            : String(error),
      );
    } finally {
      setImportingSkill(false);
    }
  }, [importingSkill, loadSkills]);

  useEffect(() => {
    void loadSkills();

    // Fetch available models from gateway (dynamic, supports new models)
    invoke<string[]>("get_available_models")
      .then((models) => {
        setAvailableModels(models.length > 0 ? models : FALLBACK_MODELS);
      })
      .catch(() => {
        setAvailableModels(FALLBACK_MODELS);
      });
  }, [loadSkills]);

  useEffect(() => {
    if (view === "skills") void loadSkills();
  }, [view, loadSkills]);

  // 网关模型 ID 区分大小写：已保存的模型若不在网关列表中，自动纠正为可用模型
  useEffect(() => {
    if (!isTauri() || !availableModels.length || !settings.model) return;
    if (availableModels.includes(settings.model)) return;
    const matched =
      availableModels.find((m) => m.toLowerCase() === settings.model.toLowerCase()) ??
      availableModels[0];
    if (!matched || matched === settings.model) return;
    const payload = { ...settings, model: matched };
    setSettings(payload);
    invoke("save_settings", { settings: payload }).catch(console.error);
  }, [availableModels, settings]);

  const respondToGuard = useCallback(
    async (allowed: boolean, reason?: string) => {
      if (!guardRequest || !isTauri()) return;
      try {
        await invoke("respond_guard", {
          id: guardRequest.id,
          allowed,
          reason,
        });
      } catch (err) {
        console.error("响应守卫失败:", err);
      } finally {
        setGuardRequest(null);
      }
    },
    [guardRequest],
  );

  // 通过聊天发送工具调用请求
  const runToolViaChat = useCallback(
    (toolName: string, args: Record<string, unknown>) => {
      const toolLabel = TOOL_LABELS[toolName] ?? toolName;
      const argsText = Object.entries(args)
        .map(([k, v]) => `${k}: ${typeof v === "string" ? v : JSON.stringify(v)}`)
        .join("\n");
      const prompt = `请调用 ${toolLabel} 工具，参数如下：\n${argsText}`;
      setDraft(prompt);
      setView("chat");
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
      const watchdog = window.setTimeout(() => {
        if (streamRef.current?.streamId !== streamId) return;
        streamRef.current = null;
        setBusy(false);
        patchMessage(convId, assistantMessage.id, (message) => ({
          ...message,
          streaming: false,
          error: "响应超时，请重试",
        }));
      }, 8 * 60 * 1000);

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
        window.clearTimeout(watchdog);
        if (streamRef.current?.streamId === streamId) {
          streamRef.current = null;
          setBusy(false);
        }
        setConversations((prev) =>
          prev.map((conversation) => ({
            ...conversation,
            messages: conversation.messages.map((message) =>
              message.id === assistantMessage.id && message.streaming
                ? { ...message, streaming: false }
                : message,
            ),
          })),
        );
      }
    },
    [active, busy, configured, draft, messages, patchMessage],
  );

  const saveSettings = async (next: Settings) => {
    const payload = {
      ...next,
      larkCli: next.larkCli.trim() || "lark-cli",
      maxToolRounds: Math.min(30, Math.max(1, Math.round(next.maxToolRounds ?? 12))),
    };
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
            <img className="brand-mark" src="/energymind.svg" alt="" />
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
            <button
              className="nav-item"
              onClick={() => {
                setActiveId(null);
                setView("chat");
              }}
            >
              <Icon name="plus" />
              新建会话
            </button>
            <button
              className={view === "skills" ? "nav-item active" : "nav-item"}
              onClick={() => setView("skills")}
            >
              <Icon name="spark" />
              技能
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
              <div
                className={conversation.id === activeId ? "conv active" : "conv"}
                key={conversation.id}
              >
                <button
                  className="conv-main"
                  onClick={() => {
                    setActiveId(conversation.id);
                    setView("chat");
                  }}
                >
                  <span className="conv-title">
                    <Icon name="chat" />
                    {conversation.title}
                  </span>
                  <span className="conv-time">{formatTime(conversation.updatedAt)}</span>
                </button>
                <button
                  className="conv-delete"
                  onClick={(e) => {
                    e.stopPropagation();
                    if (confirm("确定要删除这个对话吗？")) {
                      deleteConversation(conversation.id);
                    }
                  }}
                  title="删除对话"
                >
                  ×
                </button>
              </div>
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

        {view === "skills" ? (
          <main className="skills-page">
            <aside className="skill-list">
              <div className="skill-list-head">
                <div className="skill-list-title">
                  <strong>技能</strong>
                  <button
                    className="skill-import-btn"
                    onClick={() => void importSkill()}
                    disabled={importingSkill}
                    title="导入包含 SKILL.md 的技能文件夹"
                  >
                    <Icon name="plus" />
                    {importingSkill ? "导入中…" : "导入技能"}
                  </button>
                </div>
                <span>共 {skills.length} 个 · 拖动可排序</span>
                <span>支持含 SKILL.md 的文件夹；同名技能可确认替换</span>
                {skillImportNotice && (
                  <p className="skill-import-notice">{skillImportNotice}</p>
                )}
                {skillImportError && <p className="skill-import-error">{skillImportError}</p>}
              </div>
              <div className="skill-list-scroll">
                {orderedSkills.map((skill) => {
                  const enabled = !(settings.disabledSkills ?? []).includes(skill.id);
                  const isActive = activeSkill?.id === skill.id;
                  const dropClass =
                    dropTarget?.id === skill.id && draggingSkillId
                      ? dropTarget.after
                        ? " drop-after"
                        : " drop-before"
                      : "";
                  return (
                    <div
                      key={skill.id}
                      className={`skill-row${isActive ? " active" : ""}${
                        draggingSkillId === skill.id ? " dragging" : ""
                      }${dropClass}`}
                      onClick={() => setActiveSkillId(skill.id)}
                      onDragOver={(event) => {
                        if (!draggingSkillId) return;
                        event.preventDefault();
                        event.dataTransfer.dropEffect = "move";
                        const rect = event.currentTarget.getBoundingClientRect();
                        const after = event.clientY > rect.top + rect.height / 2;
                        if (dropTarget?.id !== skill.id || dropTarget.after !== after) {
                          setDropTarget({ id: skill.id, after });
                        }
                      }}
                      onDrop={(event) => {
                        event.preventDefault();
                        if (draggingSkillId) {
                          moveSkill(draggingSkillId, skill.id, dropTarget?.after ?? false);
                        }
                        setDraggingSkillId(null);
                        setDropTarget(null);
                      }}
                    >
                      <span
                        className="skills-grip"
                        draggable
                        title="按住拖动，调整技能顺序"
                        onDragStart={(event) => {
                          setDraggingSkillId(skill.id);
                          event.dataTransfer.effectAllowed = "move";
                          event.dataTransfer.setData("text/plain", skill.id);
                        }}
                        onDragEnd={() => {
                          setDraggingSkillId(null);
                          setDropTarget(null);
                        }}
                      >
                        ⋮⋮
                      </span>
                      <span className="skill-row-body">
                        <strong>{skill.name}</strong>
                        <span className="skill-row-desc">{skill.description}</span>
                      </span>
                      {skill.source && skill.source !== "builtin" && (
                        <span className="skill-row-meta">v{skill.version}</span>
                      )}
                      <span className={enabled ? "skill-row-state on" : "skill-row-state"}>
                        {enabled ? "启用" : "停用"}
                      </span>
                    </div>
                  );
                })}
                {!skills.length && <p className="skills-empty">正在加载技能…</p>}
              </div>
            </aside>

            <section className="skill-detail-pane">
              {activeSkill ? (
                <>
                  <header className="skill-detail-head">
                    <div className="skill-detail-title">
                      <h2>{activeSkill.name}</h2>
                      <p>{activeSkill.description}</p>
                      <p className="skill-detail-meta">
                        {activeSkill.source === "team"
                          ? "团队技能"
                          : activeSkill.source === "builtin"
                            ? "内置技能"
                            : "本地技能"}
                        {activeSkill.version ? ` · v${activeSkill.version}` : ""}
                        {activeSkill.triggers?.length
                          ? ` · 触发词：${activeSkill.triggers.join("、")}`
                          : ""}
                      </p>
                    </div>
                    <button
                      className={activeSkillEnabled ? "skill-toggle-btn on" : "skill-toggle-btn"}
                      onClick={() => void toggleSkill(activeSkill.id)}
                    >
                      {activeSkillEnabled ? "已启用" : "已停用"}
                    </button>
                  </header>

                  {activeSkill.source && activeSkill.source !== "builtin" && (
                    <SkillVersions
                      skillId={activeSkill.id}
                      current={activeSkill.version}
                      onRestored={loadSkills}
                    />
                  )}

                  {activeSkill.id === "mail" && !activeSkillEnabled && (
                    <p className="skills-hint">预留：先配置 Outlook 账号再开启</p>
                  )}

                  {(SKILL_EXAMPLES[activeSkill.id] ?? []).length > 0 && (
                    <div className="skill-block">
                      <h3>常用示例</h3>
                      <div className="skill-example-grid">
                        {(SKILL_EXAMPLES[activeSkill.id] ?? []).map((example) => (
                          <button
                            key={example}
                            className="skill-example-card"
                            onClick={() => applySkillExample(activeSkill, example)}
                          >
                            {example}
                          </button>
                        ))}
                      </div>
                    </div>
                  )}

                  {activeSkill.tools.length > 0 && (
                    <div className="skill-block">
                      <h3>可用工具</h3>
                      <div className="skills-tools">
                        {activeSkill.tools.map((tool) => (
                          <code key={tool}>{TOOL_LABELS[tool] ?? tool}</code>
                        ))}
                      </div>
                    </div>
                  )}

                  {activeSkill.tools.some(
                    (tool) => tool === "files_preview_organize" || tool.endsWith("_organize"),
                  ) &&
                    activeSkillEnabled && (
                    <div className="skill-block">
                      <h3>整理向导</h3>
                      <SkillActionPanel skill={activeSkill} onRunTool={runToolViaChat} />
                    </div>
                    )}

                  {activeSkill.detail && (
                    <div className="skill-block">
                      <h3>技能说明</h3>
                      <Markdown text={activeSkill.detail} />
                    </div>
                  )}
                </>
              ) : (
                <p className="skills-empty">正在加载技能…</p>
              )}
            </section>
          </main>
        ) : (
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
                ref={composerRef}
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
                <button
                  className="pill"
                  onClick={() => setView("skills")}
                  title="打开技能页，查看示例、开关与排序"
                >
                  <Icon name="spark" />
                  技能
                </button>
                <div className="spacer" />
                <div className="model-selector" ref={modelSelectorRef}>
                  <button
                    className="model"
                    onClick={() => setShowModelSelector(!showModelSelector)}
                    title="切换模型"
                  >
                    {settings.model || "选择模型"}
                  </button>
                  {showModelSelector && (
                    <div className="model-dropdown">
                      {availableModels.map((model) => {
                        const displayName = MODEL_LABELS[model] ?? model;
                        return (
                          <button
                            key={model}
                            className={model === settings.model ? "model-option active" : "model-option"}
                            onClick={() => {
                              setSettings({ ...settings, model });
                              setShowModelSelector(false);
                              // Save to backend
                              invoke("save_settings", { settings: { ...settings, model } }).catch(console.error);
                            }}
                          >
                            {displayName}
                          </button>
                        );
                      })}
                    </div>
                  )}
                </div>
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
        )}
      </div>

      <SettingsModal
        open={settingsOpen}
        settings={settings}
        models={availableModels.length ? availableModels : FALLBACK_MODELS}
        saving={savingSettings}
        error={settingsError}
        onClose={() => setSettingsOpen(false)}
        onSave={saveSettings}
      />

      {budgetStatus?.exceeded && (
        <div className="budget-warning">
          <span>⚠️ {budgetStatus.exceededReason}</span>
        </div>
      )}

      {guardRequest && (
        <div className="guard-mask">
          <div className="guard-dialog">
            <header className="guard-head">
              <h3>操作确认</h3>
            </header>
            <div className="guard-body">
              <p className="guard-tool">
                工具：<strong>{guardRequest.toolLabel}</strong>
              </p>
              <div className="guard-args">
                <label>参数：</label>
                <pre>{guardRequest.argsPreview}</pre>
              </div>
              <p className="guard-warning">
                此操作将修改本地文件或发送消息，请确认是否允许？
              </p>
            </div>
            <footer className="guard-foot">
              <button
                className="guard-btn reject"
                onClick={() => void respondToGuard(false, "用户拒绝")}
              >
                拒绝
              </button>
              <button
                className="guard-btn allow"
                onClick={() => void respondToGuard(true)}
              >
                允许
              </button>
            </footer>
          </div>
        </div>
      )}
    </div>
  );
}
