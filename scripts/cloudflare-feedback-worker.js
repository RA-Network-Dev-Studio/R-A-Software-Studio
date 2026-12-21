const BRAND = "R&A Studio Velocity";
const AVATAR = "https://raw.githubusercontent.com/RA-Network-Dev-Studio/R-A-Software-Studio/main/assets/branding/ra-velocity-dark.png";
const CATEGORIES = new Map([[0xef4444, "Bug Report"], [0x58a6ff, "Feature Request"], [0x94a3b8, "Other"]]);
const MAX = 25 * 1024 * 1024;
const FILE_MAX = 10 * 1024 * 1024;
const MIME = new Map([
  ["image/png", "png"], ["image/jpeg", "jpg"], ["image/gif", "gif"],
  ["image/webp", "webp"], ["video/mp4", "mp4"], ["video/webm", "webm"],
]);
const reply = (status) => new Response(null, {
  status,
  headers: status === 429 ? { "Retry-After": "60", "Cache-Control": "no-store" } : { "Cache-Control": "no-store" },
});
const valid = (text, max) => typeof text === "string" && text.trim() && text.length <= max;

// Fallback quotas are bounded per Worker isolate, not shared across locations.
let currentWindow = -1;
const quotas = new Map();

async function allowed(binding, key, limit) {
  if (typeof binding?.limit === "function") return (await binding.limit({ key })).success;
  const window = Math.floor(Date.now() / 60_000);
  if (window !== currentWindow) {
    quotas.clear();
    currentWindow = window;
  }
  const count = quotas.get(key) ?? 0;
  if (count >= limit || (!count && quotas.size >= 1024)) return false;
  quotas.set(key, count + 1);
  return true;
}

function webhook(value) {
  let target;
  try { target = new URL(value); } catch { return null; }
  return target.origin === "https://discord.com" && !target.username && !target.password &&
    !target.search && !target.hash && /^\/api\/webhooks\/\d{15,20}\/[\w-]{32,200}$/.test(target.pathname)
    ? target : null;
}

async function cleanForm(request, contentType) {
  let size = 0;
  let tooLarge = false;
  const body = request.body.pipeThrough(new TransformStream({
    transform(chunk, controller) {
      size += chunk.byteLength;
      if (size > MAX) {
        tooLarge = true;
        controller.error(new Error("Body limit"));
      } else {
        controller.enqueue(chunk);
      }
    },
  }));
  let input;
  try {
    input = await new Response(body, { headers: { "Content-Type": contentType } }).formData();
  } catch {
    return reply(tooLarge ? 413 : 400);
  }
  const payload = input.getAll("payload_json");
  if (payload.length !== 1 || typeof payload[0] !== "string" || payload[0].length > 32768) return reply(400);
  let source;
  try { source = JSON.parse(payload[0]); } catch { return reply(400); }
  const embed = source?.embeds?.[0];
  if (!Array.isArray(source?.embeds) || source.embeds.length !== 1 ||
      !valid(embed?.title, 150) || !valid(embed?.description, 4096)) return reply(400);

  const color = CATEGORIES.has(embed.color) ? embed.color : 0x94a3b8;
  const supplied = (name) => Array.isArray(embed.fields)
    ? embed.fields.find((field) => field?.name === name)?.value : undefined;
  const reportedVersion = supplied("Version");
  const version = valid(reportedVersion, 64) && /^\d+\.\d+\.\d+(?:-[A-Za-z0-9.-]+)?$/.test(reportedVersion)
    ? reportedVersion : "Unknown";
  const os = supplied("OS / Arch");
  const environment = valid(os, 96) && /^[\w .·-]+$/.test(os) ? os : "Unknown";
  const result = new FormData();
  const field = (name, value) => ({ name, value, inline: true });
  let attachments = 0;

  for (const [name, file] of input) {
    if (name === "payload_json") continue;
    if (!/^files\[[0-9]\]$/.test(name) || result.has(name) || typeof file === "string" ||
        !MIME.has(file.type) || !file.size) return reply(400);
    if (file.size > FILE_MAX) return reply(413);
    result.set(name, file, "media-" + name[6] + "." + MIME.get(file.type));
    attachments += 1;
  }
  result.set("payload_json", JSON.stringify({
    username: BRAND + " · Feedback", avatar_url: AVATAR,
    allowed_mentions: { parse: [] },
    embeds: [{
      title: embed.title, description: embed.description, color,
      author: { name: BRAND + " · " + CATEGORIES.get(color), icon_url: AVATAR },
      fields: [
        field("Category", CATEGORIES.get(color)), field("Version", version),
        field("Channel", version === "Unknown" ? version : version.includes("-") ? "Pre-release" : "Stable"),
        field("OS / Arch", environment), field("Attachments", String(attachments)),
      ],
      footer: { text: "R&A Network Dev Studio · Telemetry Relay", icon_url: AVATAR },
      timestamp: new Date().toISOString(),
    }],
  }));
  return result;
}

export default {
  async fetch(request, env) {
    if (!["/", "/feedback"].includes(new URL(request.url).pathname)) return reply(404);
    if (request.method !== "HEAD" && request.method !== "POST") return reply(405);
    const hasLimits = typeof env.PER_IP?.limit === "function" && typeof env.RELAY_LIMIT?.limit === "function";
    if (!hasLimits && env.ALLOW_IN_MEMORY_RATE_LIMIT !== "1") return reply(503);
    const target = webhook(env.DISCORD_WEBHOOK_URL);
    if (!target) return reply(503);
    if (request.method === "HEAD") return reply(204);
    const type = request.headers.get("Content-Type") ?? "";
    const size = request.headers.get("Content-Length");
    if (!request.body || !/^multipart\/form-data;\s*boundary=[A-Za-z0-9_-]{16,70}$/.test(type)) return reply(415);
    if (size !== null && (!/^\d+$/.test(size) || Number(size) > MAX)) return reply(413);
    const ip = request.headers.get("CF-Connecting-IP");

    let stage = "rate-limit";
    try {
      if (!(await allowed(env.PER_IP, "ip:" + (ip || "unknown"), 5)) ||
          !(await allowed(env.RELAY_LIMIT, "feedback", 30))) return reply(429);
      target.searchParams.set("wait", "true");
      stage = "parse";
      const body = await cleanForm(request, type);
      if (body instanceof Response) return body;
      stage = "upstream";
      const controller = new AbortController();
      const timeout = setTimeout(() => controller.abort(), 20_000);
      try {
        const payload = body.get("payload_json");
        const jsonOnly = [...body.keys()].length === 1;
        const send = (url) => fetch(url, {
          method: "POST",
          body: jsonOnly ? payload : body,
          headers: jsonOnly ? { "Content-Type": "application/json" } : undefined,
          redirect: "manual",
          signal: controller.signal,
        });
        let response = await send(target.href);
        if ([301, 302, 307, 308].includes(response.status)) {
          const location = response.headers.get("Location");
          const next = location && new URL(location, target);
          if (response.body) await response.body.cancel().catch(() => {});
          if (!next || next.origin !== target.origin || next.username || next.password ||
              next.pathname.replace(/^\/api\/v\d+\//, "/api/") !== target.pathname || next.hash) {
            console.warn("Feedback relay received an unexpected redirect", response.status,
              next?.origin === target.origin ? "same-origin" : "other-origin");
            return reply(502);
          }
          next.search = target.search;
          response = await send(next.href);
        }
        stage = "upstream-response";
        if (response.body) await response.body.cancel().catch(() => {});
        if (response.ok) return reply(204);
        if ([429, 413].includes(response.status)) return reply(response.status);
        return reply(502);
      } finally {
        clearTimeout(timeout);
      }
    } catch (error) {
      const known = ["redirect", "FormData", "Request", "Illegal invocation", "fetch", "body", "AbortSignal"]
        .filter((word) => String(error?.message).includes(word));
      console.warn("Feedback relay failed", stage, error?.name, known.join(","));
      return reply(503);
    }
  },
};
