# cv check reads the hosting platforms' own files: vercel.json, netlify.toml, fly.toml, and render.yaml

**Status:** claimed by a Claude Code session on the owner's Mac (ConfigVet group 3), 10 December 2026

Filed 10 December 2026, from backlog 0737. The owner chose nginx and Caddy first and the platform files in a later
item (ADR-157, Later, 10 December 2026); this is that item.

- **Before any code:** which settings, asked of the owner with a recommendation. A platform file mostly sets headers and
  forcing HTTPS, and many of its defaults are decided by the platform's servers rather than documented per setting, so
  more of what it leaves out may be not assessed. No check of `sv`'s reads these files today (they only help name what
  an app is built with, in `data/claim-corroborators.json`); one rule has one home.
- **Check:** each new reader has its parser tests, and a setting left out is a finding only where the platform's own
  documentation states the default and it is unsafe; otherwise not assessed.
- **Records:** ADR-157, a Later entry, and `data/config-defaults.json` with each default's source.

## Proposed record, 10 December 2026 (Status: proposed)

Asked which rules the first round has, the owner chose the explicit settings (10 December 2026). Each platform's own
documentation was read that day. Few defaults are stated there, so a setting left out is judged only where one is.

| Rule | File and setting | Cites | Left out |
|---|---|---|---|
| `cv.fly-https-not-forced` | `fly.toml`: `force_https` on `[http_service]` or a plain-HTTP port | V12.2.1 | not assessed: no default stated |
| `cv.fly-old-tls` | `fly.toml`: `tls_options.versions` holding TLS 1.1 or older | V12.1.1 | not assessed: no default stated |
| `cv.render-datastore-open` | `render.yaml`: a database's or Key Value's `ipAllowList` holding `0.0.0.0/0` | none | a database: Render's own example says it "defaults to allow all", so a finding |
| `cv.vercel-svg-images` | `vercel.json`: `images.dangerouslyAllowSVG` | none | Vercel: "disabled by default for security purposes" |
| `cv.platform-hsts-weak` | a `Strict-Transport-Security` header in `vercel.json`, `netlify.toml`, or `render.yaml` with `max-age` under a year | V3.4.1 | Vercel's two-year default; Netlify and Render state none, so nothing is said |

- **Uncited rules:** `cv.render-datastore-open` and `cv.vercel-svg-images` cite nothing. No requirement speaks to a
  data store open to the internet, and V1.3.4 is about SVG a user supplies, not the optimizer's switch.
- **Secrets:** a secret written in one of these files is left to `sv`'s own secret scan, so one rule keeps one home.
- **Dependencies:** `cv-rules` reads TOML through the `toml` crate, already in the workspace and used by `sv-check`.
