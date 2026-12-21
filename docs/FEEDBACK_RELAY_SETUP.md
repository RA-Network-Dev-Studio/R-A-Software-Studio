# Feedback relay setup

1. Sign in with `npx wrangler login` and deploy with `npx wrangler deploy --config scripts/wrangler.toml`.
2. Run `./scripts/set-cloudflare-secret.ps1` and enter the Discord webhook at the masked terminal prompt.
3. Set `RA_FEEDBACK_PROXY_URL` to the public HTTPS Worker URL ending in `/feedback` in GitHub Actions Secrets and the Windows User Environment.
4. Verify `HEAD /feedback` returns 204, then send a test report to the intended Discord channel.

The Worker accepts POST on either `/feedback` or `/`. Without the optional rate-limit bindings it limits requests in memory per isolate. The fallback counters are bounded and are reset per minute. Cloudflare's Free plan quotas still apply.

The relay enforces a 25 MiB total request limit, 10 MiB per attachment, and ten attachments per request. It disables Discord mentions. The client binary embeds only the public relay URL.
