import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { cancelSubscriptionOAuth, getSubscriptionOAuthStatus, prepareSubscriptionLogin, startSubscriptionOAuth } from "../../lib/api/client";
import type { CodexOAuthMethod, CodexOAuthStatus, OAuthVendor, SubscriptionVendor } from "../../lib/api/types";
import { appendOAuthCredentials, type OAuthImportOwner, type PendingOAuthCredentials } from "../../lib/oauthImport";
import { openExternal } from "../../lib/openExternal";

const buttonClass = "rounded-xl border border-stone-200 px-3 py-2 text-[13px] font-semibold text-stone-700 motion-control hover:bg-stone-100 disabled:cursor-not-allowed disabled:opacity-50";
const terminal = new Set(["succeeded", "cancelled", "failed", "expired"]);
function safeError(error: unknown): string {
  const code = error && typeof error === "object" && "code" in error ? String(error.code) : "";
  if (code.endsWith("cli_not_found")) return "未找到官方 CLI，请先安装或更新对应厂商的 CLI，再重启 AI Switch。";
  if (code.endsWith("busy")) return "已有授权正在进行，请先完成或取消。";
  if (code.endsWith("cleanup_failed")) return "临时授权目录未能完全清理，请重启 AI Switch 后重试。";
  return "授权或凭证读取未完成，请检查 CLI、网络或授权状态后重试；已收集的凭证保持不变。";
}
function safeAuthorizationUrl(text: string): boolean {
  try {
    const url = new URL(text);
    return url.protocol === "https:" && !url.username && !url.password && (!url.port || url.port === "443") &&
      ["auth.openai.com", "auth0.openai.com", "chatgpt.com", "claude.ai", "console.anthropic.com", "platform.claude.com", "accounts.google.com", "auth.x.ai"].includes(url.hostname);
  } catch { return false; }
}
export function OAuthImportPanel({ text, onChange, desktop, disabled, onBusyChange, owner }: {
  text: string;
  onChange: (text: string) => void;
  desktop: boolean;
  disabled: boolean;
  onBusyChange: (busy: boolean) => void;
  owner: OAuthImportOwner;
}) {
  const [working, setWorking] = useState(owner.getSnapshot().busy);
  const [cancelling, setCancelling] = useState(false);
  const [status, setStatus] = useState<CodexOAuthStatus | null>(null);
  const ownerState = useSyncExternalStore(owner.subscribe, owner.getSnapshot, owner.getServerSnapshot);
  const pending = ownerState.pending[0] ?? null;
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const current = useRef({ text, onChange, onBusyChange }); current.current = { text, onChange, onBusyChange };
  const mounted = useRef(true);
  const running = useRef(false);
  const generation = useRef(0);
  const session = useRef<string | null>(null);
  const cancelRequested = useRef(false);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const opened = useRef(new Set<string>());
  const busy = working || ownerState.busy || pending !== null;
  useEffect(() => { current.current.onBusyChange(busy); }, [busy]);
  function stopPolling() { if (timer.current) clearTimeout(timer.current); timer.current = null; }
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false; generation.current += 1; stopPolling();
      const activeSession = session.current ?? owner.getSnapshot().sessionId;
      if (activeSession) {
        void cancelSubscriptionOAuth(activeSession).then(result => {
          if (!terminal.has(result.status)) return;
          if (result.status === "succeeded" && result.credential) owner.remember({ id:result.session_id, credentials:[result.credential] });
          owner.finish(activeSession);
        }).catch(() => undefined);
      }
      current.current.onBusyChange(false);
    };
  }, []);
  function append(result: PendingOAuthCredentials) {
    if (!mounted.current || owner.isAppended(result.id)) return;
    owner.remember(result);
    try {
      const next = appendOAuthCredentials(current.current.text, result.credentials);
      current.current.onChange(next);
      // Keep the ref in sync even before React commits, so two deliveries cannot overwrite each other.
      current.current.text = next;
      owner.markAppended(result.id); setError(null);
      setNotice(`已追加 ${result.credentials.length} 条凭证，尚未保存；可继续授权其他账号。`);
    } catch {
      setError("凭证已获取，但列表 JSON 无效。请修正 JSON 后点击“重试追加凭证”；本次结果仍保留在内存中。");
    }
  }
  async function openUrl(url: string) {
    if (!safeAuthorizationUrl(url)) { setError("授权地址非预期，已阻止打开。请取消后重试。"); return; }
    try { await openExternal(url); } catch { if (mounted.current) setError("无法打开浏览器，请点击“打开授权页面”重试。"); }
  }
  function consume(next: CodexOAuthStatus, run: number) {
    const isCurrent = mounted.current && generation.current === run;
    if (terminal.has(next.status)) {
      stopPolling();
      if (next.status === "succeeded" && next.credential) owner.remember({ id:next.session_id, credentials:[next.credential] });
      owner.finish(next.session_id);
      if (!isCurrent) return;
      running.current = false; session.current = null; setWorking(false); setCancelling(false); setStatus(next);
      if (next.status === "succeeded" && next.credential) append({ id:next.session_id, credentials:[next.credential] });
      else if (next.status === "succeeded") setError("授权未返回可保存的凭证，请更新 CLI 后重试。");
      else if (next.status === "failed" || next.status === "expired") setError(safeError(next.error));
      else setNotice("授权已取消，已收集的凭证保持不变。");
      return;
    }
    if (!isCurrent) return;
    setStatus(next);
    session.current = next.session_id;
    owner.setSession(next.session_id);
    if (next.authorization_url && !opened.current.has(next.authorization_url)) { opened.current.add(next.authorization_url); void openUrl(next.authorization_url); }
    timer.current = setTimeout(() => void poll(next.session_id, run), 700);
  }
  async function poll(id: string, run: number) {
    try { const next = await getSubscriptionOAuthStatus(id); consume(next, run); }
    catch {
      if (!mounted.current || generation.current !== run) return;
      setError("暂时无法获取授权进度，正在重试；也可取消授权。");
      timer.current = setTimeout(() => void poll(id, run), 1500);
    }
  }
  async function start(vendor: OAuthVendor, method: CodexOAuthMethod = "browser") {
    if (running.current || pending || disabled || !desktop || !owner.begin()) return;
    running.current = true; cancelRequested.current = false; const run = ++generation.current;
    setWorking(true); setStatus(null); setError(null); setNotice(null); setCancelling(false);
    try {
      const next = await startSubscriptionOAuth({vendor, method});
      session.current = next.session_id;
      owner.setSession(next.session_id);
      if (!mounted.current) {
        if (terminal.has(next.status)) consume(next, run);
        else {
          try { consume(await cancelSubscriptionOAuth(next.session_id), run); }
          catch { /* Keep the owner busy with its session id so reopening can resume/cancel it. */ }
        }
        return;
      }
      if (cancelRequested.current) {
        const cancelled = await cancelSubscriptionOAuth(next.session_id); consume(cancelled, generation.current);
      } else consume(next, run);
    } catch (error) {
      owner.finish();
      if (mounted.current) { running.current = false; setWorking(false); setCancelling(false); setError(safeError(error)); }
    }
  }
  async function cancel() {
    if (cancelling) return;
    cancelRequested.current = true; const run = ++generation.current; stopPolling(); setCancelling(true);
    const id = session.current;
    if (!id) return; // Start is in flight; its returned session will be cancelled before polling.
    try { consume(await cancelSubscriptionOAuth(id), run); }
    catch { if (mounted.current) { setCancelling(false); setError("取消授权失败，请重试取消，勿重复启动授权。"); } }
  }
  async function readLocal(vendor: SubscriptionVendor) {
    if (running.current || pending || disabled || !desktop || !owner.begin()) return;
    running.current = true; setWorking(true); setError(null); setNotice(null);
    const run = ++generation.current;
    try {
      const credentials = await prepareSubscriptionLogin(vendor);
      if (!credentials.length) {
        owner.finish();
        if (mounted.current && generation.current === run) setError("未读取到可用的本机凭证。");
      } else {
        const result: PendingOAuthCredentials = { id:owner.nextLocalId(), credentials };
        owner.remember(result);
        if (mounted.current && generation.current === run) append(result);
      }
    } catch (error) { owner.finish(); if (mounted.current) setError(safeError(error)); }
    finally { owner.finish(); if (mounted.current) { running.current = false; setWorking(false); } }
  }
  useEffect(() => {
    if (pending) append(pending);
  }, [pending?.id]);
  useEffect(() => {
    const activeSession = owner.getSnapshot().sessionId;
    if (!activeSession || !owner.getSnapshot().busy) return;
    session.current = activeSession;
    running.current = true;
    setWorking(true);
    const run = ++generation.current;
    void poll(activeSession, run);
  }, [owner]);
  return <div className="mt-4 grid gap-3">
    <p className="text-[13px] leading-5 text-stone-600">按 provider 选择官方授权。每次成功会追加一条凭证，检查后点击“保存账号”统一保存，不会自动入库。</p>
    <div className="grid gap-2 sm:grid-cols-2">
      {([["codex","Codex"],["claude","Claude"],["gemini","Gemini"],["grok","Grok"]] as const).map(([vendor,label]) => <button key={vendor} type="button" className={buttonClass} disabled={!desktop || disabled || busy} onClick={()=>void start(vendor)}>OAuth 登录 {label}</button>)}
      <button type="button" className={buttonClass} disabled={!desktop || disabled || busy} onClick={()=>void start("codex","device_code")}>Codex 设备码登录</button>
    </div>
    <p className="text-[12px] text-stone-500">Codex、Claude、Grok 需要对应官方 CLI。Claude setup-token 返回长期 access token，不含 refresh token；过期后需重新授权。Gemini 使用浏览器授权。</p>
    {!desktop && <p className="text-[12px] text-stone-500">OAuth 授权和本机凭证读取仅桌面端可用。</p>}
    {working && <div className="flex flex-wrap items-center gap-2 text-[12px] text-stone-600" aria-live="polite">
      <span>{cancelling ? "正在取消并清理授权…" : "正在等待授权或读取凭证…"}</span>
      {status?.authorization_url && <button type="button" className={buttonClass} onClick={()=>void openUrl(status.authorization_url!)}>打开授权页面</button>}
      {status?.user_code && <span>设备码：<strong>{status.user_code}</strong></span>}
      <button type="button" className={buttonClass} disabled={cancelling} onClick={()=>void cancel()}>取消授权</button>
    </div>}
    {error && <p role="alert" className="text-[12px] text-red-700">{error}</p>}
    {notice && <p role="status" className="text-[12px] text-emerald-700">{notice}</p>}
    <label className="grid gap-1 text-[12px] font-semibold text-stone-600">OAuth 凭证列表
      <textarea aria-label="OAuth 凭证列表" spellCheck={false} className="min-h-44 w-full rounded-xl border border-stone-200 bg-white px-3 py-2 font-mono text-[12px] text-stone-900 focus:border-blue-400 focus:outline-none" value={text} onChange={event=>onChange(event.target.value)} disabled={disabled} />
    </label>
    {pending && <button type="button" className={buttonClass} onClick={()=>append(pending)}>重试追加凭证</button>}
    <details className="rounded-xl border border-stone-200 p-3 text-[12px] text-stone-600">
      <summary className="cursor-pointer font-semibold">本机凭证读取（非 OAuth 授权）</summary>
      <p className="my-2">仅读取已有登录文件并追加到列表，不启动授权、不自动保存，也不修改原有 CLI 登录。</p>
      <div className="flex flex-wrap gap-2">{([["claude","Claude"],["gemini","Gemini"],["grok","Grok"]] as const).map(([vendor,label])=><button key={vendor} type="button" className={buttonClass} disabled={!desktop || disabled || busy} onClick={()=>void readLocal(vendor)}>读取本机 {label} 凭证</button>)}</div>
    </details>
  </div>;
}
