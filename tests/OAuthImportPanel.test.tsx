import { useState } from "react";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { OAuthImportPanel } from "../src/components/accounts/OAuthImportPanel";
import { OAuthImportOwner } from "../src/lib/oauthImport";
import { cancelSubscriptionOAuth, getSubscriptionOAuthStatus, prepareSubscriptionLogin, startSubscriptionOAuth } from "../src/lib/api/client";
import type { CodexOAuthStatus } from "../src/lib/api/types";
import { openExternal } from "../src/lib/openExternal";
vi.mock("../src/lib/api/client", () => ({ startSubscriptionOAuth: vi.fn(), getSubscriptionOAuthStatus: vi.fn(), cancelSubscriptionOAuth: vi.fn(), prepareSubscriptionLogin: vi.fn(), importOfficialRouteCredentialsFromText: vi.fn() }));
vi.mock("../src/lib/openExternal", () => ({ openExternal: vi.fn() }));
const waiting: CodexOAuthStatus = { session_id:"session-1", method:"browser", status:"waiting", authorization_url:"https://auth.x.ai/oauth2/authorize?state=test", user_code:null, expires_at:"2027-01-01T00:00:00Z", account:null, credential:null, error:null };
function success(id = "session-1", type = "grok"): CodexOAuthStatus { return { ...waiting, session_id:id, status:"succeeded", authorization_url:null, credential:{type, access_token:"fixture-secret"} }; }
const busy = vi.fn();
function Harness({ initial = "[]", desktop = true }: { initial?: string; desktop?: boolean }) {
  const [text,setText] = useState(initial);
  const [visible,setVisible] = useState(true);
  const [owner] = useState(() => new OAuthImportOwner());
  return <><button type="button" onClick={()=>setVisible(!visible)}>{visible ? "关闭面板" : "重新打开面板"}</button>{visible && <OAuthImportPanel text={text} onChange={setText} desktop={desktop} disabled={false} onBusyChange={busy} owner={owner} />}</>;
}
beforeEach(() => { vi.resetAllMocks(); vi.mocked(openExternal).mockResolvedValue(undefined); vi.mocked(startSubscriptionOAuth).mockResolvedValue(waiting); vi.mocked(getSubscriptionOAuthStatus).mockResolvedValue(waiting); vi.mocked(cancelSubscriptionOAuth).mockResolvedValue({...waiting,status:"cancelled",authorization_url:null}); });
afterEach(cleanup);
describe("staged OAuth import", () => {
  it("offers provider-based authorization including Grok and marks local reading as non-OAuth", () => {
    render(<Harness />);
    for (const name of ["OAuth 登录 Codex","Codex 设备码登录","OAuth 登录 Claude","OAuth 登录 Gemini","OAuth 登录 Grok"]) expect(screen.getByRole("button",{name})).toBeEnabled();
    expect(screen.getByText(/本机凭证读取（非 OAuth 授权）/)).toBeInTheDocument();
    expect(screen.getByText(/Claude.*长期 access token/)).toBeInTheDocument();
  });
  it("appends each successful authorization without saving and allows another provider", async () => {
    vi.mocked(startSubscriptionOAuth).mockResolvedValueOnce(success()).mockResolvedValueOnce(success("session-2","gemini"));
    render(<Harness initial='[{"type":"codex","name":"existing"}]' />);
    await userEvent.click(screen.getByRole("button",{name:"OAuth 登录 Grok"}));
    await waitFor(() => expect(JSON.parse((screen.getByLabelText("OAuth 凭证列表") as HTMLTextAreaElement).value)).toHaveLength(2));
    expect(startSubscriptionOAuth).toHaveBeenCalledWith({vendor:"grok",method:"browser"});
    await userEvent.click(screen.getByRole("button",{name:"OAuth 登录 Gemini"}));
    await waitFor(() => expect(JSON.parse((screen.getByLabelText("OAuth 凭证列表") as HTMLTextAreaElement).value)).toHaveLength(3));
    expect(JSON.parse((screen.getByLabelText("OAuth 凭证列表") as HTMLTextAreaElement).value)[0]).toEqual({type:"codex",name:"existing"});
  });
  it("keeps malformed user edits and the successful credential until retry append", async () => {
    vi.mocked(startSubscriptionOAuth).mockResolvedValue(success()); render(<Harness initial="broken draft" />);
    await userEvent.click(screen.getByRole("button",{name:"OAuth 登录 Grok"}));
    await screen.findByRole("button",{name:"重试追加凭证"});
    expect(screen.getByLabelText("OAuth 凭证列表")).toHaveValue("broken draft"); expect(busy).toHaveBeenLastCalledWith(true);
    fireEvent.change(screen.getByLabelText("OAuth 凭证列表"),{target:{value:'[{"type":"claude"}]'}});
    await userEvent.click(screen.getByRole("button",{name:"重试追加凭证"}));
    expect(JSON.parse((screen.getByLabelText("OAuth 凭证列表") as HTMLTextAreaElement).value)).toHaveLength(2);
    expect(busy).toHaveBeenLastCalledWith(false);
  });
  it("keeps a successful credential recoverable after closing and reopening with invalid JSON", async () => {
    vi.mocked(startSubscriptionOAuth).mockResolvedValue(success());
    render(<Harness initial="broken draft" />);
    await userEvent.click(screen.getByRole("button",{name:"OAuth 登录 Grok"}));
    await screen.findByRole("button",{name:"重试追加凭证"});
    await userEvent.click(screen.getByRole("button",{name:"关闭面板"}));
    await userEvent.click(screen.getByRole("button",{name:"重新打开面板"}));
    expect(await screen.findByRole("button",{name:"重试追加凭证"})).toBeInTheDocument();
    expect(screen.getByLabelText("OAuth 凭证列表")).toHaveValue("broken draft");
    fireEvent.change(screen.getByLabelText("OAuth 凭证列表"),{target:{value:"[]"}});
    await userEvent.click(screen.getByRole("button",{name:"重试追加凭证"}));
    expect(JSON.parse((screen.getByLabelText("OAuth 凭证列表") as HTMLTextAreaElement).value)).toHaveLength(1);
  });
  it("opens the allowlisted auth link and cancels without clearing earlier entries", async () => {
    render(<Harness initial='[{"type":"claude"}]' />);
    await userEvent.click(screen.getByRole("button",{name:"OAuth 登录 Grok"}));
    await waitFor(() => expect(openExternal).toHaveBeenCalledWith(waiting.authorization_url));
    await userEvent.click(screen.getByRole("button",{name:"取消授权"}));
    await waitFor(() => expect(cancelSubscriptionOAuth).toHaveBeenCalledWith("session-1"));
    expect(screen.getByLabelText("OAuth 凭证列表")).toHaveValue('[{"type":"claude"}]');
  });
  it("does not discard a credential that completed just before cancel", async () => {
    vi.mocked(cancelSubscriptionOAuth).mockResolvedValue(success()); render(<Harness />);
    await userEvent.click(screen.getByRole("button",{name:"OAuth 登录 Grok"}));
    await userEvent.click(await screen.findByRole("button",{name:"取消授权"}));
    await waitFor(() => expect(JSON.parse((screen.getByLabelText("OAuth 凭证列表") as HTMLTextAreaElement).value)).toHaveLength(1));
  });
  it("cancels a late start response after unmount", async () => {
    let resolve!: (s:CodexOAuthStatus) => void; vi.mocked(startSubscriptionOAuth).mockReturnValue(new Promise(r=>{resolve=r;}));
    const view=render(<Harness />); await userEvent.click(screen.getByRole("button",{name:"OAuth 登录 Grok"})); view.unmount();
    await act(async()=>resolve(waiting)); expect(cancelSubscriptionOAuth).toHaveBeenCalledWith("session-1");
  });
  it("retains a successful cancellation result after unmount and allows recovery without importing", async () => {
    vi.mocked(cancelSubscriptionOAuth).mockResolvedValue(success());
    render(<Harness initial="broken draft" />);
    await userEvent.click(screen.getByRole("button",{name:"OAuth 登录 Grok"}));
    await userEvent.click(screen.getByRole("button",{name:"关闭面板"}));
    await waitFor(()=>expect(cancelSubscriptionOAuth).toHaveBeenCalledWith("session-1"));
    await userEvent.click(screen.getByRole("button",{name:"重新打开面板"}));
    expect(await screen.findByRole("button",{name:"重试追加凭证"})).toBeInTheDocument();
    expect(screen.getByLabelText("OAuth 凭证列表")).toHaveValue("broken draft");
    fireEvent.change(screen.getByLabelText("OAuth 凭证列表"),{target:{value:"[]"}});
    await userEvent.click(screen.getByRole("button",{name:"重试追加凭证"}));
    expect(JSON.parse((screen.getByLabelText("OAuth 凭证列表") as HTMLTextAreaElement).value)).toHaveLength(1);
    const client = await import("../src/lib/api/client");
    expect(client.importOfficialRouteCredentialsFromText).not.toHaveBeenCalled();
  });
  it("resumes an owned session if cancellation is still nonterminal after unmount", async () => {
    vi.mocked(cancelSubscriptionOAuth).mockResolvedValue(waiting);
    vi.mocked(getSubscriptionOAuthStatus).mockResolvedValue(success());
    render(<Harness />);
    await userEvent.click(screen.getByRole("button",{name:"OAuth 登录 Grok"}));
    await userEvent.click(screen.getByRole("button",{name:"关闭面板"}));
    await waitFor(()=>expect(cancelSubscriptionOAuth).toHaveBeenCalledWith("session-1"));
    await userEvent.click(screen.getByRole("button",{name:"重新打开面板"}));
    await waitFor(()=>expect(JSON.parse((screen.getByLabelText("OAuth 凭证列表") as HTMLTextAreaElement).value)).toHaveLength(1));
  });
  it("keeps a late start success returned after unmount in the surviving owner", async () => {
    let resolve!: (status:CodexOAuthStatus)=>void;
    vi.mocked(startSubscriptionOAuth).mockReturnValue(new Promise(r=>{resolve=r;}));
    vi.mocked(cancelSubscriptionOAuth).mockResolvedValue(success());
    render(<Harness initial="broken draft" />);
    await userEvent.click(screen.getByRole("button",{name:"OAuth 登录 Grok"}));
    await userEvent.click(screen.getByRole("button",{name:"关闭面板"}));
    await act(async()=>resolve(waiting));
    await waitFor(()=>expect(cancelSubscriptionOAuth).toHaveBeenCalledWith("session-1"));
    await userEvent.click(screen.getByRole("button",{name:"重新打开面板"}));
    expect(await screen.findByRole("button",{name:"重试追加凭证"})).toBeInTheDocument();
    expect(screen.getByLabelText("OAuth 凭证列表")).toHaveValue("broken draft");
  });
  it("stages local Grok credentials, without presenting file reading as authorization", async () => {
    vi.mocked(prepareSubscriptionLogin).mockResolvedValue([{type:"grok",access_token:"local-fixture"}]); render(<Harness />);
    await userEvent.click(screen.getByRole("button",{name:"读取本机 Grok 凭证"}));
    await waitFor(()=>expect(prepareSubscriptionLogin).toHaveBeenCalledWith("grok"));
    await waitFor(()=>expect(JSON.parse((screen.getByLabelText("OAuth 凭证列表") as HTMLTextAreaElement).value)).toHaveLength(1));
    expect(startSubscriptionOAuth).not.toHaveBeenCalled();
  });
  it("does not reuse a local-read dedupe key after closing and reopening", async()=>{
    vi.mocked(prepareSubscriptionLogin)
      .mockResolvedValueOnce([{type:"grok",access_token:"local-first"}])
      .mockResolvedValueOnce([{type:"grok",access_token:"local-second"}]);
    render(<Harness />);
    await userEvent.click(screen.getByRole("button",{name:"读取本机 Grok 凭证"}));
    await waitFor(()=>expect(JSON.parse((screen.getByLabelText("OAuth 凭证列表") as HTMLTextAreaElement).value)).toHaveLength(1));
    await userEvent.click(screen.getByRole("button",{name:"关闭面板"}));
    await userEvent.click(screen.getByRole("button",{name:"重新打开面板"}));
    await userEvent.click(screen.getByRole("button",{name:"读取本机 Grok 凭证"}));
    await waitFor(()=>expect(JSON.parse((screen.getByLabelText("OAuth 凭证列表") as HTMLTextAreaElement).value)).toHaveLength(2));
  });
  it("redacts arbitrary API errors and keeps the draft", async()=>{
    vi.mocked(startSubscriptionOAuth).mockRejectedValue(new Error("secret-server-response")); render(<Harness initial="[]" />);
    await userEvent.click(screen.getByRole("button",{name:"OAuth 登录 Gemini"})); await screen.findByRole("alert");
    expect(screen.queryByText(/secret-server-response/)).not.toBeInTheDocument(); expect(screen.getByLabelText("OAuth 凭证列表")).toHaveValue("[]");
  });
  it("does not expose native login actions in Web mode",()=>{render(<Harness desktop={false} />);expect(screen.getByRole("button",{name:"OAuth 登录 Grok"})).toBeDisabled();});
  it("appends a polled session only once and stops polling after success", async()=>{
    vi.mocked(getSubscriptionOAuthStatus).mockResolvedValueOnce(waiting).mockResolvedValue(success());
    render(<Harness />); await userEvent.click(screen.getByRole("button",{name:"OAuth 登录 Grok"}));
    await waitFor(()=>expect(JSON.parse((screen.getByLabelText("OAuth 凭证列表") as HTMLTextAreaElement).value)).toHaveLength(1),{timeout:3500});
    await new Promise(r=>setTimeout(r,800));
    expect(getSubscriptionOAuthStatus).toHaveBeenCalledTimes(2);
    expect(openExternal).toHaveBeenCalledTimes(1);
    expect(JSON.parse((screen.getByLabelText("OAuth 凭证列表") as HTMLTextAreaElement).value)).toHaveLength(1);
  });
  it("uses the latest edited draft when an in-flight authorization succeeds", async()=>{
    let resolve!: (s:CodexOAuthStatus)=>void; vi.mocked(startSubscriptionOAuth).mockReturnValue(new Promise(r=>{resolve=r;}));
    render(<Harness />); await userEvent.click(screen.getByRole("button",{name:"OAuth 登录 Gemini"}));
    fireEvent.change(screen.getByLabelText("OAuth 凭证列表"),{target:{value:'[{"type":"claude","name":"edited while waiting"}]'}});
    await act(async()=>resolve(success()));
    const entries=JSON.parse((screen.getByLabelText("OAuth 凭证列表") as HTMLTextAreaElement).value);
    expect(entries).toHaveLength(2); expect(entries[0].name).toBe("edited while waiting");
  });
  it("cancels after a late start but keeps an authorization that already succeeded",async()=>{
    let resolve!: (s:CodexOAuthStatus)=>void; vi.mocked(startSubscriptionOAuth).mockReturnValue(new Promise(r=>{resolve=r;}));
    vi.mocked(cancelSubscriptionOAuth).mockResolvedValue(success());
    render(<Harness />); await userEvent.click(screen.getByRole("button",{name:"OAuth 登录 Grok"}));
    await userEvent.click(screen.getByRole("button",{name:"取消授权"}));
    await act(async()=>resolve(success()));
    await waitFor(()=>expect(cancelSubscriptionOAuth).toHaveBeenCalledWith("session-1"));
    expect(JSON.parse((screen.getByLabelText("OAuth 凭证列表") as HTMLTextAreaElement).value)).toHaveLength(1);
  });

});
