# An Express container is a finding though its .env file may set NODE_ENV

**Status:** claimed by cloud session funny-thompson, 2026-12-30

**Found,** building backlog 1057 on 30 December 2026. An app that has the `dotenv` package reads a `.env` file into its environment as it
starts, and Express then takes `NODE_ENV` from there. For a systemd service `cv` says so and assesses nothing where the service sets no
`NODE_ENV`. For a container it still reports a finding.

**What to build.** The same for a container, unless the files show that no `.env` file is in the image.

**What makes it wrong if not looked at.** Most images should hold no `.env` file, and a `.dockerignore` that leaves it out, or a `COPY` that
does not take it in, settles that. Where the app has `dotenv` and neither is so, the answer is not known. Taking the finding
away from every app with `dotenv` would hide the many that do run in development mode.
