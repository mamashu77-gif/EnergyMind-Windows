import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { isTauri } from "./storage";

type LarkUser = {
  appId: string;
  userName: string;
  userOpenId: string;
  tokenStatus: string;
};

type LoginState = "loading" | "idle" | "waiting" | "error";

/**
 * 飞书扫码登录。面向不熟悉命令行的同事：只有一个按钮，
 * 点开后显示二维码，用飞书 App 扫一下即可，不需要打开终端。
 */
export function LarkLogin() {
  const [state, setState] = useState<LoginState>("loading");
  const [users, setUsers] = useState<LarkUser[]>([]);
  const [qrcode, setQrcode] = useState<string>();
  const [verificationUrl, setVerificationUrl] = useState<string>();
  const [message, setMessage] = useState<string>();
  const [countdown, setCountdown] = useState(0);
  const deviceCodeRef = useRef<string | undefined>(undefined);

  const describe = useCallback((error: unknown) => {
    const text =
      typeof error === "string" ? error : error instanceof Error ? error.message : String(error);
    // 没装 lark-cli 时给出可执行的下一步，而不是把英文堆到界面上。
    if (/无法启动|os error|not found|找不到/i.test(text)) {
      return "没找到 lark-cli，请先联系 IT 安装，或在上面的“lark-cli 路径”里填写完整路径。";
    }
    return text;
  }, []);

  const refresh = useCallback(async () => {
    setState("loading");
    setMessage(undefined);
    if (!isTauri()) {
      // 纯浏览器里没有 Rust 侧命令，给一句提示即可，不要在控制台抛错。
      setState("error");
      setMessage("飞书登录需要在 EnergyMind 桌面程序里操作。");
      return;
    }
    try {
      const payload = await invoke<{ users: LarkUser[] }>("lark_login_state");
      setUsers(payload.users ?? []);
      setState("idle");
    } catch (error) {
      setState("error");
      setMessage(describe(error));
    }
  }, [describe]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  // 倒计时只负责展示，不参与登录判断；过期由 lark-cli 自己报错。
  useEffect(() => {
    if (state !== "waiting" || countdown <= 0) return;
    const timer = window.setTimeout(() => setCountdown((value) => value - 1), 1000);
    return () => window.clearTimeout(timer);
  }, [state, countdown]);

  const startLogin = async () => {
    setState("loading");
    setMessage(undefined);
    setQrcode(undefined);
    try {
      const begin = await invoke<{
        deviceCode: string;
        verificationUrl: string;
        expiresIn: number;
      }>("lark_login_begin");
      deviceCodeRef.current = begin.deviceCode;
      setVerificationUrl(begin.verificationUrl);
      setCountdown(begin.expiresIn);
      const image = await invoke<string>("lark_login_qrcode", {
        verificationUrl: begin.verificationUrl,
      });
      setQrcode(image);
      setState("waiting");
    } catch (error) {
      setState("error");
      setMessage(describe(error));
    }
  };

  const confirmScanned = async () => {
    const deviceCode = deviceCodeRef.current;
    if (!deviceCode) {
      setState("error");
      setMessage("登录已过期，请重新点击“扫码登录飞书”。");
      return;
    }
    setState("loading");
    setMessage(undefined);
    try {
      await invoke("lark_login_finish", { deviceCode });
      deviceCodeRef.current = undefined;
      setQrcode(undefined);
      setVerificationUrl(undefined);
      await refresh();
    } catch (error) {
      setState("error");
      setMessage(describe(error));
    }
  };

  const cancel = () => {
    deviceCodeRef.current = undefined;
    setQrcode(undefined);
    setVerificationUrl(undefined);
    setState("idle");
    setMessage(undefined);
  };

  const signOut = async () => {
    setState("loading");
    setMessage(undefined);
    try {
      await invoke("lark_logout");
      await refresh();
    } catch (error) {
      setState("error");
      setMessage(describe(error));
    }
  };

  const copyLink = async () => {
    if (!verificationUrl) return;
    try {
      await navigator.clipboard.writeText(verificationUrl);
      setMessage("授权链接已复制，可以粘贴到浏览器打开。");
    } catch {
      setMessage("复制失败，请手动选中下面的链接。");
    }
  };

  const minutes = Math.floor(countdown / 60);
  const seconds = String(countdown % 60).padStart(2, "0");

  // tokenStatus 只有 valid 才算真的能读飞书；过期时该引导重新扫码，而不是谎报已登录。
  const activeUsers = users.filter((user) => user.tokenStatus === "valid");
  const staleUsers = users.filter((user) => user.tokenStatus !== "valid");

  return (
    <div className="field">
      <span className="field-label">飞书账号</span>

      {state === "loading" && <span className="field-hint">正在读取飞书登录状态…</span>}

      {state === "idle" && users.length === 0 && (
        <>
          <span className="field-hint">
            还没有登录飞书。点下面的按钮，用手机上的飞书 App 扫一下二维码就完成了，不用打开终端。
          </span>
          <button className="primary lark-login-btn" onClick={startLogin}>
            扫码登录飞书
          </button>
        </>
      )}

      {state === "idle" && staleUsers.length > 0 && activeUsers.length === 0 && (
        <>
          <span className="field-hint">
            登录已过期（{staleUsers.map((user) => user.userName || user.userOpenId).join("、")}
            ），需要重新扫码。
          </span>
          <button className="primary lark-login-btn" onClick={startLogin}>
            重新扫码登录
          </button>
        </>
      )}

      {state === "idle" && activeUsers.length > 0 && (
        <>
          <span className="field-hint">
            已登录：{activeUsers.map((user) => user.userName || user.userOpenId).join("、")}
            。所有飞书操作都会以这个账号执行，请确认是您本人。
          </span>
          <div className="lark-login-actions">
            <button className="chip" onClick={startLogin}>
              换一个账号登录
            </button>
            <button className="chip" onClick={signOut}>
              退出登录
            </button>
          </div>
        </>
      )}

      {state === "waiting" && (
        <>
          <span className="field-hint">
            请用手机上的飞书 App 扫描下方二维码。扫码并在手机上点“确认登录”后，回到这里点“我已完成”。
          </span>
          {qrcode && <img className="lark-qrcode" src={qrcode} alt="飞书登录二维码" />}
          <span className="field-hint">
            二维码 {minutes}:{seconds} 后失效。
          </span>
          <div className="lark-login-actions">
            <button className="primary" onClick={confirmScanned}>
              我已完成
            </button>
            <button className="chip" onClick={copyLink}>
              复制链接
            </button>
            <button className="chip" onClick={cancel}>
              取消
            </button>
          </div>
          {verificationUrl && <code className="lark-link">{verificationUrl}</code>}
        </>
      )}

      {state === "error" && (
        <>
          <p className="form-error">{message}</p>
          <div className="lark-login-actions">
            <button className="chip" onClick={startLogin}>
              重新扫码
            </button>
            <button className="chip" onClick={() => void refresh()}>
              刷新状态
            </button>
          </div>
        </>
      )}

      {state !== "error" && message && <span className="field-hint">{message}</span>}
    </div>
  );
}
