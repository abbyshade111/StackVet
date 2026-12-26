# A start script whose package.json is somewhere sv does not look reads as a command that starts no development server

**Status:** claimed by cloud session funny-thompson, 2026-12-26

**Found,** 25 December 2026, while building backlog 0876, by reading; not built there.

**What happens.** A Dockerfile or a Procfile that starts the app with `npm start` (or `yarn`, `pnpm`, `bun`, and a
script's name) is read by looking up that script in the package.json beside it, or the one at the top of the app
(`scripts_beside`, `crates/sv-check/src/launch.rs`). When neither is there, or neither has that script, the command
reads as one that starts no development server, and `config.development-server-started` passes. An app whose
Dockerfile is at the top and whose package.json is in a subfolder it changes into (`WORKDIR /app/web`) is the usual
case. Backlog 0876 fixed the case where the package.json is there and cannot be read; this is the case where it is
somewhere `sv` does not look.

**What to do.** Follow `WORKDIR` and a `cd` before the command to find the package.json the script is in. Where the
script still cannot be found, say not assessed, naming the script, in place of the pass. Take care with what the
pattern takes for a script: `bun server.js` and `yarn node server.js` run a file, not a script, and must stay as they
are.

**What must not change.** A script that is found and starts no development server still passes, and `npm ci` and
`npm install` are not scripts.
