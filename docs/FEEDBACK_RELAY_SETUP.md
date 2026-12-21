# Feedback relay setup

1. Sign in with `npx wrangler login` and deploy with `npx wrangler deploy --config scripts/wrangler.toml`.
2. Run `./scripts/set-cloudflare-secret.ps1` and enter the Discord webhook at the masked terminal prompt.
3. Set `RA_FEEDBACK_PROXY_URL` to the public HTTPS Worker URL ending in `/feedback` in GitHub Actions Secrets and the Windows User Environment.
4. Verify `HEAD /feedback` returns 204, then send a test report to the intended Discord channel.

The Worker accepts POST on either `/feedback` or `/`. Wrangler configures PER_IP for 5 requests per IP per 60 seconds and RELAY_LIMIT for 30 requests per 60 seconds. Cloudflare shares each counter across isolates within a single location. Both bindings are required by default. Set ALLOW_IN_MEMORY_RATE_LIMIT to "1" explicitly in [vars] only when deploying without the bindings. Those bounded counters reset per minute and are isolated to one Worker instance.

The relay enforces a 25 MiB total request limit, 10 MiB per attachment, and ten attachments per request. It disables Discord mentions. The client binary embeds only the public relay URL.
