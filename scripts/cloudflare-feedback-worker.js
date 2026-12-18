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

  const clean = { title: embed.title, description: embed.description };
  if (Number.isInteger(embed.color) && embed.color >= 0 && embed.color <= 0xffffff) clean.color = embed.color;
  if (valid(embed.author?.name, 80)) clean.author = { name: embed.author.name };
  if (valid(embed.footer?.text, 256)) clean.footer = { text: embed.footer.text };
  const result = new FormData();
  result.set("payload_json", JSON.stringify({ allowed_mentions: { parse: [] }, embeds: [clean] }));

  for (const [name, file] of input) {
    if (name === "payload_json") continue;
    if (!/^files\[[0-9]\]$/.test(name) || result.has(name) || typeof file === "string" ||
        !MIME.has(file.type) || !file.size) return reply(400);
    if (file.size > FILE_MAX) return reply(413);
    result.set(name, file, "media-" + name[6] + "." + MIME.get(file.type));
  }
  return result;
}

export default {
  async fetch(request, env) {
    if (new URL(request.url).pathname !== "/feedback") return reply(404);
    if (request.method === "HEAD") return reply(204);
    if (request.method !== "POST") return reply(405);
    const type = request.headers.get("Content-Type") ?? "";
    const size = request.headers.get("Content-Length");
    if (!request.body || !/^multipart\/form-data;\s*boundary=[A-Za-z0-9_-]{16,70}$/.test(type)) return reply(415);
    if (size !== null && (!/^\d+$/.test(size) || Number(size) > MAX)) return reply(413);
    const ip = request.headers.get("CF-Connecting-IP");
    if (!ip || !env.PER_IP || !env.RELAY_LIMIT || !env.DISCORD_WEBHOOK_URL) return reply(503);

    try {
      if (!(await env.PER_IP.limit({ key: ip })).success ||
          !(await env.RELAY_LIMIT.limit({ key: "feedback" })).success) return reply(429);
      const target = new URL(env.DISCORD_WEBHOOK_URL);
      if (target.origin !== "https://discord.com" || target.username || target.password || target.search ||
          target.hash || !/^\/api\/webhooks\/\d{15,20}\/[\w-]{32,200}$/.test(target.pathname)) return reply(503);
      target.searchParams.set("wait", "true");
      const body = await cleanForm(request, type);
      if (body instanceof Response) return body;
      const response = await fetch(target, {
        method: "POST", body, redirect: "error", signal: AbortSignal.timeout(20_000),
      });
      if (response.body) await response.body.cancel();
      if (response.ok) return reply(204);
      if ([429, 413].includes(response.status)) return reply(response.status);
      return reply(502);
    } catch {
      return reply(503);
    }
  },
};
