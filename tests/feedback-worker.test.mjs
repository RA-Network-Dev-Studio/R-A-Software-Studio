import assert from "node:assert/strict";
import fs from "node:fs/promises";
import test from "node:test";

const source = await fs.readFile(new URL("../scripts/cloudflare-feedback-worker.js", import.meta.url));
const { default: worker } = await import("data:text/javascript;base64," + source.toString("base64"));

test("relay applies server-owned branding and keeps sanitized attachment data", async (t) => {
  const form = new FormData();
  form.set("payload_json", JSON.stringify({ username: "Spoofed",
    embeds: [{ title: "Report", description: "**Markdown**", color: 0xef4444,
      author: { name: "Spoofed" },
      fields: [{ name: "Version", value: "1.0.2-beta.2" }, { name: "OS / Arch", value: "windows · x86_64" }],
    }],
  }));
  form.set("files[0]", new Blob(["bytes"], { type: "image/png" }), "original.png");
  const request = new Request("https://relay.invalid/feedback", {
    method: "POST", body: form, headers: { "CF-Connecting-IP": "192.0.2.1" },
  });
  const token = "x".repeat(40);
  const limit = { limit: async () => ({ success: true }) };
  const mocked = t.mock.method(globalThis, "fetch", async (_, { body }) => {
    const payload = JSON.parse(body.get("payload_json"));
    assert.equal(payload.username, "R&A Studio Velocity · Feedback");
    assert.match(payload.avatar_url, /ra-velocity-dark\.png$/);
    assert.deepEqual(payload.allowed_mentions.parse, []);
    assert.equal(payload.embeds[0].color, 0xef4444);
    assert.equal(payload.embeds[0].description, "**Markdown**");
    assert.equal(payload.embeds[0].fields.find((field) => field.name === "Channel").value, "Pre-release");
    assert.equal(payload.embeds[0].fields.find((field) => field.name === "Attachments").value, "1");
    assert.equal(body.get("files[0]").name, "media-0.png");
    assert.equal(await body.get("files[0]").text(), "bytes");
    return new Response(null, { status: 204 });
  });
  const response = await worker.fetch(request, {
    PER_IP: limit, RELAY_LIMIT: limit,
    DISCORD_WEBHOOK_URL: "https://discord.com/api/webhooks/" + "1".repeat(18) + "/" + token,
  });
  assert.equal(response.status, 204);
  assert.equal(mocked.mock.callCount(), 1);
});

test("relay requires bindings unless fallback is explicit and resets quotas after a minute", async (t) => {
  let now = 1_800_000_000_000;
  t.mock.method(Date, "now", () => now);
  const env = { ALLOW_IN_MEMORY_RATE_LIMIT: "1", DISCORD_WEBHOOK_URL: "https://discord.com/api/webhooks/" + "1".repeat(18) + "/" + "x".repeat(40) };
  const post = (route, settings = env) => {
    const body = new FormData();
    body.set("payload_json", JSON.stringify({ embeds: [{ title: "Test", description: "Body" }] }));
    return worker.fetch(new Request("https://relay.invalid" + route, {
      method: "POST", body, headers: { "CF-Connecting-IP": "192.0.2.2" },
    }), settings);
  };
  const delivery = t.mock.method(globalThis, "fetch", async () => new Response(null, { status: 204 }));
  assert.equal((await worker.fetch(new Request("https://relay.invalid/feedback", { method: "HEAD" }), env)).status, 204);
  assert.equal((await worker.fetch(new Request("https://relay.invalid/feedback", { method: "HEAD" }), {})).status, 503);
  const disabled = { DISCORD_WEBHOOK_URL: env.DISCORD_WEBHOOK_URL };
  assert.equal((await post("/", disabled)).status, 503);
  assert.equal((await worker.fetch(new Request("https://relay.invalid/feedback", { method: "HEAD" }), disabled)).status, 503);
  for (const route of ["/", "/feedback", "/", "/feedback", "/"]) assert.equal((await post(route)).status, 204);
  assert.equal((await post("/")).status, 429);
  assert.equal(delivery.mock.callCount(), 5);
  now += 60_001;
  assert.equal((await post("/")).status, 204);
  assert.equal(delivery.mock.callCount(), 6);
});

test("relay follows a Discord API redirect without forwarding the webhook to another host", async (t) => {
  const url = "https://discord.com/api/webhooks/" + "1".repeat(18) + "/" + "x".repeat(40);
  const limit = { limit: async () => ({ success: true }) };
  const env = { DISCORD_WEBHOOK_URL: url, PER_IP: limit, RELAY_LIMIT: limit };
  const send = (ip) => {
    const body = new FormData();
    body.set("payload_json", JSON.stringify({ embeds: [{ title: "Redirect", description: "Report" }] }));
    return worker.fetch(new Request("https://relay.invalid/feedback", {
      method: "POST", body, headers: { "CF-Connecting-IP": ip },
    }), env);
  };
  const versioned = url.replace("/api/", "/api/v10/");
  const calls = [];
  t.mock.method(globalThis, "fetch", async (target, { redirect, method }) => {
    assert.equal(redirect, "manual");
    assert.equal(method, "POST");
    calls.push(target);
    if (calls.length === 1) return new Response(null, { status: 308, headers: { Location: versioned } });
    if (calls.length === 3) return new Response(null, { status: 307, headers: { Location: "https://example.org/" } });
    return new Response(null, { status: 204 });
  });
  assert.equal((await send("192.0.2.3")).status, 204);
  assert.deepEqual(calls, [url + "?wait=true", versioned + "?wait=true"]);
  assert.equal((await send("192.0.2.4")).status, 502);
  assert.equal(calls.length, 3);
});
