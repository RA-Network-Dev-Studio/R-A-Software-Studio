# Feedback relay setup

1. Create a Workers Free project and use `scripts/cloudflare-feedback-worker.js` as its entry point. Configure the bindings below. Pick unused numeric namespace IDs for this account.
2. Rotate any webhook embedded in a previously distributed build. Add the replacement to the worker with `npx wrangler secret put DISCORD_WEBHOOK_URL`, then deploy with `npx wrangler deploy`.
3. Set `RA_FEEDBACK_PROXY_URL` to the public HTTPS Worker URL ending in `/feedback`. In GitHub, set it as a repository Actions variable. For a local public build, set the PowerShell environment variable and run `./scripts/build-release.ps1`.
4. Test a normal submission, an oversized request and the rate limit through a staging Discord channel.

```toml
name = "velocity-feedback"
main = "scripts/cloudflare-feedback-worker.js"
compatibility_date = "2026-12-01"

[[ratelimits]]
name = "PER_IP"
namespace_id = "51001"
simple = { limit = 4, period = 60 }

[[ratelimits]]
name = "RELAY_LIMIT"
namespace_id = "51002"
simple = { limit = 40, period = 60 }
```

The Worker enforces a 25 MiB total request limit, 10 MiB per attachment and at most ten attachments. It disables Discord mentions and returns status without the upstream response. The Free plan has platform quotas. The public endpoint is unauthenticated, with counters scoped per Cloudflare location. [Rate limiting](https://developers.cloudflare.com/workers/runtime-apis/bindings/rate-limit/) · [Free plan quotas](https://developers.cloudflare.com/workers/platform/pricing/)

Without a relay URL, the build displays a configuration message in Feedback. Only local private builds may embed a direct webhook by setting `RA_ALLOW_PRIVATE_EMBEDDED_WEBHOOK=1` and `RA_FEEDBACK_WEBHOOK_URL`. Those executables contain recoverable credentials and must stay private.

### Release builds

Set the GitHub Actions secret `RA_FEEDBACK_PROXY_URL` to the public HTTPS relay URL.
The release workflow accepts the repository variable of the same name as a fallback.
For local packaging, the build helper also reads the Windows user environment.
The client receives the relay URL; the Discord credential stays in the Worker secret.
