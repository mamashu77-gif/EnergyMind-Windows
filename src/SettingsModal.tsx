import { useEffect, useState } from "react";
import type { Settings } from "./types";

export const MODEL_LABELS: Record<string, string> = {
  "local-model": "本地模型（无额度限制）",
  "DeepSeek-V4.1-Flash-1017": "DeepSeek-V4.1-Flash-1017",
  "deepseek-v4.1-flash": "deepseek-v4.1-flash",
  Kimi_K3: "Kimi K3",
};

export function SettingsModal({
  open,
  settings,
  models,
  saving,
  error,
  onClose,
  onSave,
}: {
  open: boolean;
  settings: Settings;
  models: string[];
  saving: boolean;
  error?: string;
  onClose: () => void;
  onSave: (settings: Settings) => void;
}) {
  const [form, setForm] = useState<Settings>(settings);

  useEffect(() => {
    if (open) setForm(settings);
  }, [open, settings]);

  if (!open) return null;

  return (
    <div className="modal-mask" onClick={onClose}>
      <div className="modal" onClick={(event) => event.stopPropagation()}>
        <header className="modal-head">
          <h2>设置</h2>
          <button className="icon-btn ghost" onClick={onClose} title="关闭">
            ×
          </button>
        </header>
        <div className="modal-body">
          <label className="field">
            <span className="field-label">Base URL</span>
            <input
              value={form.baseUrl}
              onChange={(event) => setForm({ ...form, baseUrl: event.target.value })}
              placeholder="https://api.example.com/v1"
              spellCheck={false}
            />
            <span className="field-hint">OpenAI 兼容接口，结尾不用带 /chat/completions</span>
          </label>

          <label className="field">
            <span className="field-label">API Key</span>
            <input
              type="password"
              value={form.apiKey}
              onChange={(event) => setForm({ ...form, apiKey: event.target.value })}
              placeholder="请输入 API Key"
              spellCheck={false}
              autoFocus
            />
            <span className="field-hint">首次使用请输入 API Key，只保存在本机</span>
          </label>

          <label className="field">
            <span className="field-label">模型</span>
            <select
              value={form.model}
              onChange={(event) => setForm({ ...form, model: event.target.value })}
            >
              {form.model && !models.includes(form.model) && (
                <option value={form.model}>{form.model}（网关不支持，请重新选择）</option>
              )}
              {models.map((m) => (
                <option key={m} value={m}>
                  {MODEL_LABELS[m] ?? m}
                </option>
              ))}
            </select>
            <span className="field-hint">模型列表来自服务网关，区分大小写</span>
          </label>

          <label className="field">
            <span className="field-label">lark-cli 路径</span>
            <input
              value={form.larkCli}
              onChange={(event) => setForm({ ...form, larkCli: event.target.value })}
              placeholder="lark-cli"
              spellCheck={false}
            />
            <span className="field-hint">留空自动查找，飞书日历和消息通过它读取</span>
          </label>

          <label className="field">
            <span className="field-label">最大工具轮次</span>
            <input
              type="number"
              min={1}
              max={30}
              value={form.maxToolRounds ?? 12}
              onChange={(event) =>
                setForm({ ...form, maxToolRounds: Number(event.target.value) })
              }
            />
            <span className="field-hint">
              复杂任务建议 12-20；达到上限后会停止调用工具并强制总结已有结果
            </span>
          </label>

          {error && <p className="form-error">{error}</p>}
        </div>
        <footer className="modal-foot">
          <button className="chip" onClick={onClose}>
            取消
          </button>
          <button className="primary" onClick={() => onSave(form)} disabled={saving}>
            {saving ? "保存中…" : "保存"}
          </button>
        </footer>
      </div>
    </div>
  );
}
