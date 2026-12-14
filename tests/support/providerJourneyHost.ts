import { spawn } from "node:child_process";
import { createInterface } from "node:readline";

/** A real, isolated plugin instance. Only the Tauri IPC hop is replaced. */
export async function startProviderHost() {
  const child = spawn("cargo", ["run", "--quiet", "--locked", "--manifest-path", "native/Cargo.toml", "--example", "provider_journey"], {
    windowsHide: true,
  });
  let diagnostics = "";
  child.stderr.on("data", chunk => { diagnostics = (diagnostics + chunk).slice(-2500); });
  child.on("error", error => { diagnostics += error.message; });
  const closed = new Promise<number | null>(resolve => child.on("close", resolve));
  const lines = createInterface({ input: child.stdout })[Symbol.asyncIterator]();
  async function receive() {
    const line = await lines.next();
    if (line.done) {
      await closed;
      throw new Error(`Provider fixture exited: ${diagnostics}`);
    }
    return JSON.parse(line.value);
  }
  const folders: Record<"relay" | "v1" | "upgrade" | "other" | "xingchi", string> = await receive();
  return {
    folders,
    call(method: string, payload: unknown = {}) {
      child.stdin.write(JSON.stringify({ method, payload }) + "\n");
      return receive();
    },
    async close() {
      child.stdin.end();
      if (await closed !== 0) throw new Error(`Provider fixture failed: ${diagnostics}`);
    },
  };
}
