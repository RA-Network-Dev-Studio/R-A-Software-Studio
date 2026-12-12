import type { ChildProcess } from "child_process";
import { get, type ClientRequest } from "http";

const READY_MARKER = "RA_STUDIO_ENGINE_READY";
const STARTUP_TIMEOUT_MS = 12_000;
const HEALTH_INTERVAL_MS = 15_000;
const HEALTH_TIMEOUT_MS = 1_500;

export function monitorEngine(
  child: ChildProcess,
  port: number,
  onReady: () => void,
  onUnresponsive: (reason: string) => void,
): () => void {
  let disposed = false;
  let healthTimer: ReturnType<typeof setInterval> | undefined;
  let request: ClientRequest | undefined;
  let consecutiveFailures = 0;
  let outputTail = "";
  const startupTimer = setTimeout(() => fail("startup timed out"), STARTUP_TIMEOUT_MS);

  const clean = () => {
    if (disposed) return;
    disposed = true;
    clearTimeout(startupTimer);
    clearInterval(healthTimer);
    child.stdout?.off("data", waitForReady);
    child.off("exit", clean);
    child.off("close", clean);
    request?.destroy();
  };

  const fail = (reason: string) => {
    if (disposed) return;
    clean();
    onUnresponsive(reason);
  };

  const probe = () => {
    if (disposed || request) return;
    const complete = (healthy: boolean) => {
      if (disposed || request !== current) return;
      request = undefined;
      consecutiveFailures = healthy ? 0 : consecutiveFailures + 1;
      if (consecutiveFailures >= 2) fail("health endpoint stopped responding");
    };
    const current = get({ host: "127.0.0.1", port, path: "/health", agent: false }, (response) => {
      response.resume();
      complete(response.statusCode === 200);
    });
    request = current;
    current.setTimeout(HEALTH_TIMEOUT_MS, () => current.destroy(new Error("Health probe timed out")));
    current.once("error", () => complete(false));
  };

  const waitForReady = (chunk: Buffer) => {
    const output = outputTail + chunk.toString();
    if (!output.includes(READY_MARKER + "\n") && !output.includes(READY_MARKER + "\r\n")) {
      outputTail = output.slice(-(READY_MARKER.length + 2));
      return;
    }
    child.stdout?.off("data", waitForReady);
    clearTimeout(startupTimer);
    healthTimer = setInterval(probe, HEALTH_INTERVAL_MS);
    onReady();
  };

  child.stdout?.on("data", waitForReady);
  child.once("exit", clean);
  child.once("close", clean);
  return clean;
}
