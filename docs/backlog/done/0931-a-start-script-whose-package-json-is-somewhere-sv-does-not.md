# A start script whose package.json is somewhere sv does not look reads as a command that starts no development server

**Status:** done, 2026-12-26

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

**Built,** 26 December 2026 (ADR-167, Later, of that day).

- **The folder the command runs in is followed:** the last stage's `WORKDIR` lines (a new stage starts again, and
  `WORKDIR web` after `WORKDIR /srv` is `/srv/web`), a `cd` before the command, and a folder the command's own flag
  names (`npm --prefix web start`, `yarn --cwd web start`, `pnpm -C web start`). Each ending of that path is tried,
  longest first, since where an image's folders are in the app is not written anywhere `sv` reads.
- **A script that is surely a script and is not found is not assessed,** naming the command, the script, and each
  place looked in. Surely a script: `start`, or a name after `run` that is not a file's.
- **What did not change,** each held by a test: `bun server.js`, `bun run server.ts`, `yarn node server.js`,
  `pnpm exec next start`, `npm ci`, `npm install`, and `npm start` where the package.json has scripts and no `start`
  (npm then runs `node server.js`). A script that is found and starts no development server still passes.
- **Broken on purpose, four ways:** the folder not followed (four tests failed), a script not found passing (one),
  a file taken for a script (one), and npm's default start forgotten (two).
- **Not built:** a folder set through a variable (`WORKDIR $APP_HOME`) is not followed. It ends as not assessed when
  the script is not found elsewhere, which is true. And a bare `yarn thing` or `pnpm thing` that is not found stays a
  pass, since it may be a program and not a script.
