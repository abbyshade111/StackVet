# cv check reads the hosting platforms' own files: vercel.json, netlify.toml, fly.toml, and render.yaml

**Status:** open

Filed 10 December 2026, from backlog 0737. The owner chose nginx and Caddy first and the platform files in a later
item (ADR-157, Later, 10 December 2026); this is that item.

- **Before any code:** which settings, asked of the owner with a recommendation. A platform file mostly sets headers and
  forcing HTTPS, and many of its defaults are decided by the platform's servers rather than documented per setting, so
  more of what it leaves out may be not assessed. No check of `sv`'s reads these files today (they only help name what
  an app is built with, in `data/claim-corroborators.json`); one rule has one home.
- **Check:** each new reader has its parser tests, and a setting left out is a finding only where the platform's own
  documentation states the default and it is unsafe; otherwise not assessed.
- **Records:** ADR-157, a Later entry, and `data/config-defaults.json` with each default's source.
