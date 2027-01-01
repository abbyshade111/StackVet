//! The spec `sv init` prints. This is what the user hands to their AI coding tool, and it is the
//! only interface between the back-and-forth that builds the app and the checks that grade it.
//!
//! It is written to be pasted into a chat, so it says what each answer is used for and is explicit
//! that over-claiming is cheap and under-claiming is not.

pub const STARTER_MANIFEST: &str = r#"# stackvet.toml — what this app is, so `sv` knows which security requirements apply.
# Written by your AI coding tool. The report's "What the app says about itself" shows each answer here
# beside what the code shows, and `sv review` asks you to confirm the two that set the level.
manifest-version = 1

[app]
name = ""
description = ""          # plain language, one or two sentences
audience = "customers"    # just-me | my-team | customers | public
deployment = "internet"   # local-only | local-network | internet
# build-loop-record = false  # the person's choice only: stops sv writing down each check made while building
# report-paper = "a4"       # the paper report.pdf is laid out on; US Letter when left out
# level = 3                 # hold the app to ASVS and AISVS level 3; only ever raises the level `audience` and
#                           # [data] categories set, and `sv review` asks you to confirm it with them

[stack]
languages = []            # e.g. ["python", "typescript"]

[stack.run]
# How to run the app, so `sv` can test it rather than only read it.
# Leave blank and every check that needs a running app reports "not assessed".
image = ""                # container image, e.g. "python:3.12-slim"
build = ""                # a step that needs no network, e.g. "python manage.py collectstatic --noinput"
# install = true            # install the app's packages before the run: see below
start = ""                # e.g. "uvicorn app:app --host 0.0.0.0 --port $PORT"
#   Listen on 0.0.0.0, not 127.0.0.1 or localhost: `sv` runs the app in a container and asks it
#   from a second one, and an app listening on 127.0.0.1 answers only from inside its own.
test = ""                 # e.g. "pytest -q". Name requirement ids in your test names — see below.
test-report = ""          # where `test` writes its report (JUnit XML, TAP, or JSON), e.g. "junit.xml". See below.
# test-time-limit = 600     # seconds the tests may run before `sv` stops them; ten minutes if left out
health = "/"              # a path that returns 200 once the app is up
# graphql = "/graphql"      # where it answers GraphQL, if it does
# websocket = "/ws"         # where it accepts WebSocket connections, if it does
# websockets = ["/ws", "/chat"]  # several, in place of `websocket`; one named is checked in part only
# signaling = { path = "/ws", message = '{"type":"ping"}', answer = "pong" }   # only for video or voice calls
#   (WebRTC): the signaling WebSocket, a message it answers, and a word in the answer; malformed messages are sent
#   there, and the normal one must still be answered after them (V17.3.2)
# records = ["/topic/1", "/order/{seed:ORDER}"]   # for `sv weaken`: one real record of each kind, so it can try the
#   pages about one (`/topic/<id>/edit`), each at the record it begins like. It must be there once the app is up, or
#   once `seed` has run. A number or code that is new at every start: have `seed` print it as a `NAME=value` line.
# seed = "python seed.py"   # makes them, when the app's test users need no `seed` of their own (below): never both
# services = ["postgres"]   # the databases it needs to start, of "postgres", "pgvector", "redis", "mysql", "mongodb"
# env = { DATABASE_PATH = "/tmp/app.db" }  # set only in the copy of the app `sv` runs: see below
#   `services`: `sv` starts each one named beside the app, empty, on the same closed network, and
#   throws it away afterwards. The app must make its own tables (in `start`, before it serves, or in
#   `seed`) and read where the database is from the environment: DATABASE_URL (`postgresql://...`)
#   or PGHOST, PGPORT, PGUSER, PGPASSWORD, and PGDATABASE; REDIS_URL, or REDIS_HOST and REDIS_PORT;
#   DATABASE_URL (`mysql://...`), MYSQL_URL, or MYSQL_HOST, MYSQL_PORT, MYSQL_USER, MYSQL_PASSWORD, and
#   MYSQL_DATABASE, for MariaDB too; DATABASE_URL (`mongodb://...`), MONGODB_URI, or MONGO_URL.
#   With two of them, DATABASE_URL is the first in that order. "pgvector" is PostgreSQL with that
#   extension: name it in place of "postgres"; everything said of PostgreSQL here is true of it.
#   It must not insist on an encrypted (TLS) connection to it here. For another name, or an address
#   in another form, cite the parts in `env`: {postgres:url}, {postgres:host}, {postgres:port},
#   {postgres:user}, {postgres:password}, {postgres:database}, {redis:url}, {redis:host},
#   {redis:port}, the six {mysql:...} parts named as PostgreSQL's are, {mongodb:url}, {mongodb:host},
#   {mongodb:port}, {mongodb:database}, as in
#   env = { DB_URL = "postgresql+asyncpg://{postgres:user}:{postgres:password}@{postgres:host}/{postgres:database}" }
#   Never the address of a real database: nothing in the app's container can reach one.
#   `env`: the app's folder is read-only while `sv` runs it, and its container can write only /tmp.
#   Keep where the app writes its data configurable by an environment variable, with the default
#   the real app should use (its own data folder, never /tmp, which every user of a machine can
#   write and a restart empties), and point the copy `sv` runs at /tmp here. Never a password,
#   key, or token: a name that says it holds one is refused, and a value that must not be
#   written here is printed by `seed` and cited as `{seed:NAME}`.
#   `install = true`: the app runs with no network and a read-only folder, so `build` cannot install
#   packages. With `install = true`, `sv` installs them first, in a separate container that is
#   given only requirements.txt (every line pinned, `name==1.2.3`), package.json with
#   package-lock.json, or both, at the top of the app's folder; never the app's code, and it runs
#   none of the packages' own install code. Then the fenced app gets them read-only, where it looks
#   for them anyway (Python's on `PYTHONPATH`, Node's in a `node_modules` above the app), with their
#   commands, such as `gunicorn`, on `PATH`. Only with one of Docker's own `python` or
#   `node` images (`python:3.12-slim`, `node:22-alpine`): that container can reach the internet,
#   and in any other image what it runs is whatever that image's author put there. A package that
#   has no ready-made download, or needs its install script, cannot be installed this way: build
#   an image with it and name it with `image`. Leave it out and nothing is downloaded.
#   `seed`, `admin`, and the other keys about signing in go under [stack.run.users], further down,
#   never here: uncomment that table's own header line too, or they land in this table and `sv`
#   refuses the file.

# [stack.run.oidc]
# Only if people sign in through another service ("Sign in with Google" and the like). For the run,
# the app is given a test provider of `sv`'s own instead of the real one, and must use it: read
# OIDC_ISSUER, OIDC_CLIENT_ID, and OIDC_CLIENT_SECRET from the environment when they are set.
# start = "/login/google"   # the path that sends the browser to the provider to sign in
# private = "/account"      # a page only a signed-in person sees
# backchannel-logout = "/backchannel-logout"   # only if the provider can end sessions here (OIDC back-channel logout)
# logout = { path = "/logout", form = { csrf_token = "{csrf}" } }   # signs out of a sign-in through the provider (V7.4.1)
# scoped = { path = "/api/reports", scope = "reports:read" }   # an API route that takes the provider's access token
#                           # only with this scope; a token without it is sent there and must be refused (V10.3.2)

# [stack.run.oauth-client]
# Only if OTHER apps sign their users in through this one (`authorization-server = true`). The seed
# registers one test client in the copy of the app `sv` runs, set to skip the consent page, and
# prints its secret as a `NAME=value` line; `sv` signs the first test user in and asks the server
# what it does with a changed redirect address and a sign-in code used twice (V10.4.1, V10.4.2).
# With django-oauth-toolkit, the seed makes an `Application` with `skip_authorization=True`. Left out,
# `sv` registers a client of its own if the server publishes a registration address, but a client
# registered that way usually meets the consent page, which `sv` does not click through.
# id = "sv-test"
# redirect = "http://localhost/callback"   # one redirect address registered for the client
# secret = "{seed:CLIENT_SECRET}"          # printed by the seed; never the secret itself

# [stack.run.ai]
# Only if the app has a feature that sends what people type to an AI model. For the run, the app is
# given a test model of `sv`'s own instead of the real service, and must use it: read
# OPENAI_BASE_URL, ANTHROPIC_BASE_URL, and GOOGLE_GEMINI_BASE_URL (and the placeholder keys in
# OPENAI_API_KEY, ANTHROPIC_API_KEY, GEMINI_API_KEY, and GOOGLE_API_KEY) from the environment when they
# are set; the OpenAI, Anthropic, and Google Gen AI libraries do this by themselves. Nothing is sent to an AI service and nothing is spent.
# This table only says how `sv` reaches the feature. Whether the app has one is said by
# `enabled` under [capabilities.ai], further down: there is no `enabled` here, and `sv` refuses a
# file that has one.
# chat = { path = "/api/chat", json = { message = "{prompt}" } }   # sends one message; {prompt} is the text
# signed-in = true          # the feature needs a signed-in user (uses [stack.run.users])
# base-url-env = ["LLM_BASE_URL"]   # other variables the app reads the model's address from
# kill-switch = "AI_DISABLED=1"   # the setting that turns the feature off; a second copy of the app
#                                 # is started with it and must answer without calling the model
# mcp-url-env = "MCP_SERVER_URL"  # where the app reads its MCP server's address, if it gives the
#                                 # model tools from one; it is given a test MCP server there
# record-tool = { name = "get_note", args = { id = "{id}" } }   # a tool of the app's own the model
#                                 # calls to read one record; the test model asks it, as the second
#                                 # user, for the first user's `owned` record (needs signed-in)
#                                 # add `read-only = true` only if the tool changes nothing: the
#                                 # run then also calls it again after every result, up to 40
#                                 # times, to see whether the app stops the model
# reads-owned = true              # the feature searches people's own `owned` records to answer; the
#                                 # second user asks about a private note the first one saved

# [stack.run.fetch]
# Only if a feature fetches a web address a person gives it (a link preview, an import from a web
# address). The run gives it the address of a test server on the app's own private network, which
# nobody allowed, and one that redirects, and sees whether either was fetched.
# request = { path = "/preview", form = { url = "{url}", csrf_token = "{csrf}" } }
# signed-in = true          # if the feature needs a signed-in user
# follows-redirects = true  # only if following a redirect is what the feature is for

# [stack.run.mcp-server]
# Only if the app itself serves tools to AI models over MCP's HTTP transport. The run asks it to
# start a session as usual, then from a foreign web page (an `Origin` it has never heard of) and
# under a foreign name (a `Host` it is not), and ends a session and tries to use it again.
# path = "/mcp"             # where the MCP endpoint answers
# token-env = "MCP_TOKEN"   # if it takes one fixed access token, the variable it reads it from; the
#                           # run gives it a random one and asks whether none, or a made-up one, works
# public = true             # instead, if it is meant to answer anyone with no token at all
# probe-tool = { name = "echo", args = { text = "hello" } }   # a tool safe to call again and again,
#                           # with arguments it accepts; the run sends it an unknown argument, one far
#                           # too long, one of the wrong type, and a very large request

# [stack.run.users]
# Optional: how to sign in, so `sv run` can check what a signed-in user can reach — other users'
# data, admin pages, whether logging out really ends the session. Leave it out and all of that is
# reported as "not assessed"; to use it, remove the `#` from the line above as well as from each key. `sv` makes two ordinary accounts, A and B, with fresh passwords.
# The app's folder is read-only while `sv` runs it: point its data at /tmp with the `env` setting
# above, under the run section, and keep the app's own default elsewhere.
# `sv` signs in up to 70 times in one run, all from one address, a few of them on purpose with a
# wrong password, and last of all the wrong passwords of the guessing check (`failed-sign-ins`
# under [policy], plus two). An app should limit sign-in attempts. The copy `sv` runs must keep
# stopping wrong passwords at the number `failed-sign-ins` declares, as the real app does: never
# raise that limit for it, or the guessing check reports a limit the app has as missing. Only if
# the app also has a limit that counts every sign-in, right passwords too (for example, by
# address), let the copy `sv` runs allow 70 of those, through a setting only the test copy is
# started with, and keep the real limit everywhere else. A sign-in a limit refuses is named in the
# report, and the checks that needed it are not assessed.
# seed = "python seed.py"   # creates them; gets SV_USER_A, SV_PASSWORD_A, SV_USER_B, SV_PASSWORD_B,
#                           # and SV_ADMIN, SV_ADMIN_PASSWORD when `admin` is listed, and
#                           # SV_USER_TOTP, SV_PASSWORD_TOTP, SV_TOTP_SECRET when `totp` is set,
#                           # and SV_ADMIN_TOTP_SECRET too when both are
#   `sv` runs it once in each copy of the app it starts, inside that copy's container, after the
#   app answers on `health`, never before. So the app must make its own tables when it starts,
#   and the seed must work on the fresh database of a new copy.
# signup = { path = "/signup", form = { email = "{user}", password = "{password}", csrf_token = "{csrf}" } }
#   Leave it out when the app has no sign-up page: like `login`, it is a request, never true or false.
#   A sign-up that needs a value the manifest must not carry, such as an invite code: have `seed`
#   print it as a `NAME=value` line (`echo "INVITE=$FAMILY_INVITE_CODE"`, or one the seed makes),
#   and cite it in the form as `{seed:NAME}` (the invite field given `{seed:INVITE}`). Never write the
#   value itself here: `sv` reads it inside the fence when the seed runs, and writes it nowhere.
#   A value that works once, as an invite code often does: print one per account, `INVITE_1=…`,
#   `INVITE_2=…`, and on, and each sign-up takes the next; the report says when it ran short.
# login  = { path = "/login",  form = { email = "{user}", password = "{password}", csrf_token = "{csrf}" } }
# logout = { path = "/logout", form = { csrf_token = "{csrf}" } }
# end-other-sessions = { path = "/account/sessions/end", form = { password = "{password}", csrf_token = "{csrf}" } }
#   Where a signed-in person ends their other sessions, giving the password again (V7.5.2). Left out
#   when the app has no such control. `sv` signs the first user in twice and ends the other session.
# admin-end-sessions = { path = "/admin/users/{user}/sessions/end", form = { csrf_token = "{csrf}" } }
#   Where an admin ends a user's sessions, `{user}` for the user's address (V7.4.5). Needs `seed` and
#   `admin`. Both of these end the first user's sessions, and `sv` sends them near the end of its run.
# grant-admin  = { path = "/admin/users/{user}/role", form = { role = "admin", csrf_token = "{csrf}" } }
# revoke-admin = { path = "/admin/users/{user}/role", form = { role = "member", csrf_token = "{csrf}" } }
#   Where an admin makes a user an admin, and takes it away again, `{user}` for the user's address
#   (V8.3.2). Asked only at level 3, and needs `seed` and `admin`: `sv` makes the second user an admin,
#   signs them in, takes the role away, and asks whether the session they already had lost it at once.
#   Every request in this table is a form POSTed to `path` unless it says otherwise: add
#   `method = "PUT"` (or "PATCH", "DELETE", "GET") where the app's route takes another method, and
#   give `json = { ... }` in place of `form` for an API that takes JSON (each value is text). A
#   sign-in that answers with a token in JSON rather than a cookie: `token-field` names the field.
#   A request sent the wrong way is answered as an unknown route, and a check that needed it says
#   it could not tell.
# private = ["/account"]    # pages only a signed-in user should see
#                           # List every one, not one: several checks ask each page listed here, and
#                           # with only one they can credit only in part, one sample of the pages a
#                           # requirement names.
#                           # A single-page app (React, Vite, and the like) sends every visitor the
#                           # same page and fetches the data after: list the addresses it fetches
#                           # from (`"/api/me"`) too, or that page alone cannot show anything is private.
#                           # List a search page with a term (`"/search?q=test"`) and any JSON API
#                           # (`"/api/recipes"`): the checks for other sites reading the app ask only the
#                           # pages listed here, and those for a value run as code (SQL, a template, or a
#                           # command) or opened as a file ask these and the ones under `public`.
#                           # At level 3, each is also asked with `.css` added (`/account.css`), to see
#                           # the app does not serve the page there for a cache to keep.
#                           # And as another site's page would load it as an image, to see the app
#                           # refuses that or sends `Cross-Origin-Resource-Policy: same-origin`.
#                           # The scripts this page and the front page load are asked for signed in
#                           # and signed out, to see none holds the person's own data.
# public = ["/prices"]     # pages meant for everybody, signed in or not. List only what the app's owner means
#                           # anybody to see; never a page to make a check pass. Each counts only once the
#                           # owner confirms it in `sv review`, and only when the run, not signed in, is
#                           # shown it. For a page with a part to fill in, list one address that works
#                           # (`"/blog/hello"`), and a search with a term, as for `private`. A page not listed here, under `private`, or under `admin`, and
#                           # asked for by nothing else, keeps V8.2.1 "checked in part".
# redirects = ["/go"]      # the app's own pages that send the browser on to an address they are given
#                           # (a "continue to" link); each is given an address outside the app. The
#                           # sign-in page's own return address is asked without being listed; any
#                           # other page that sends people on is asked only if it is listed here.
# admin = ["/admin"]        # pages only an admin should see (needs `seed`); the admin account is
#                           # made only when this is listed. List every one, as for `private`.
# admin-actions = [{ path = "/admin/announce", form = { text = "{marker}", csrf_token = "{csrf}" }, check = "/announcements" }]
#   Requests only an admin should be able to make (needs `seed`, and `admin` listed, since that is
#   what makes the admin account). Each is sent by the first ordinary
#   user and then by the admin, so list only what is safe to do twice in a test copy of the app. Put
#   `{marker}` in a field and name in `check` a page where that text shows once the action has been
#   done, within the page's first 4,000 characters: that is how `sv` tells whose request worked.
#   Without `check`, only an ordinary user's request answered as a success is reported.
# once = { path = "/book", form = { slot = "1", csrf_token = "{csrf}" }, completed = "Booked" }
#   An action that should go through only once, such as booking the last seat or redeeming a
#   one-time code. It is sent 20 times at the same instant, half as the first user and half as the
#   second, and the answers that carry `completed` (in the page, or in the address it sends the
#   browser to) are counted for each. It going through for both users is the finding, and exactly one
#   copy going through is credited; a repeat that says `completed` again is neither, so choose words
#   only a first taking shows. The app has to start the run with exactly
#   one of the thing to take, which either user could take (set it up in `seed`), and nothing else in
#   the run may take it. A `private` page is needed, to show both users were signed in. Add
#   `reset = { path = "/cancel", form = { slot = "1", csrf_token = "{csrf}" } }`, a request that puts
#   the thing back when sent by the user who holds it, and each user first takes it alone and gives it
#   back, which shows a user refused in the race could have taken it; without `reset` that is not
#   shown, and the credit says so.
# owned = { create = { path = "/notes", form = { text = "{marker}", csrf_token = "{csrf}" } }, read = "/notes/{id}" }
#   `owned`: a record one user creates that nobody else may see. The second test user is refused
#   reading it, and also looks for it on every `private` page and at `list`, the page that lists a
#   user's own records. Add `update` and `delete`, the requests that change and delete a record
#   (`{id}` for which one, `{marker}` for the new text), and the second user tries each on the first
#   user's record: V8.2.2 is checked only when changing or deleting was refused too, and checked in
#   part when only reading was tried. A refusal counts only when the same request, sent by the first
#   user at a record of their own, does change or delete it, so give each the method its route takes.
#   For example, inside the braces above:
#   list = "/my-notes", update = { path = "/notes/{id}/edit", form = { text = "{marker}", csrf_token = "{csrf}" } },
#   delete = { path = "/notes/{id}/delete", form = { csrf_token = "{csrf}" } }
#   or, for a JSON API: update = { method = "PUT", path = "/api/notes/{id}", json = { text = "{marker}" } },
#   delete = { method = "DELETE", path = "/api/notes/{id}" }. A JSON create answer's id is read from
#   `id-field` (default `id`); without `read`, the create answer's `Location` is followed.
#   The first user also saves a record with 100,000 characters in the `{marker}` field: kept whole is
#   a low finding (V2.2.1), refused is checked in part. Add `limits`, the range a field of `create`
#   must stay in, and one value below it and one above are sent too; a record saved with either is a
#   finding, and checked in part needs both refused and a value inside the range saved, so `create`'s
#   own value for the field should be inside it. Inside the braces above, for example:
#   limits = [{ field = "quantity", min = 1, max = 10 }]
# creates = [{ path = "/comments", form = { text = "{marker}", csrf_token = "{csrf}" } }]
#   Other requests that each create a record, held to `requests-per-minute` under [policy] as
#   `owned`'s create is; `{marker}` where a value must differ from one record to the next.
#   Add `read = "/comments/{id}"` (and `id-field` for a JSON answer) to an entry whose record can be read back:
#   then the owner field is tried on it too, as on `owned`, and V15.3.3 is checked for that entry (ADR-087).
#   Add `page = true` to an entry that saves a page of the member's own, served for the browser to show (a
#   pasted page, a game): the first user saves a page holding a marked script through it and `sv` reads it back
#   at `read`. Served as an attachment, with a `sandbox` policy, or as something other than a page, V3.2.1 is
#   credited in part; served as a page of this app, it is a finding (ADR-126).
# change-password = { path = "/password", form = { current = "{password}", new = "{new_password}", csrf_token = "{csrf}" } }
# change-email = { path = "/account/email", form = { password = "{password}", email = "{new_email}", csrf_token = "{csrf}" } }
#   Changing the signed-in user's email address, with `{password}` where the app asks for the
#   password again. Only ever done to an account made for it through `signup`.
# change-phone = { path = "/account/phone", form = { password = "{password}", phone = "{new_value}", csrf_token = "{csrf}" }, shows = "/account" }
# change-two-factor = { path = "/account/two-factor", form = { password = "{password}", phone = "{new_value}", csrf_token = "{csrf}" }, shows = "/account/security" }
# change-recovery = { path = "/account/recovery", form = { password = "{password}", email = "{new_value}", csrf_token = "{csrf}" }, shows = "/account" }
#   Changing the phone number, the two-factor settings (`{new_value}` is the phone number the codes
#   go to), and what recovers the account (a recovery address), each with `{password}` where the
#   app asks for the password again, and `shows`, the private page that lists the new value once
#   the change takes. Only ever done to an account made for it through `signup` (ADR-105).
# not-offered = ["two-factor"]
#   Any of `phone`, `two-factor`, and `recovery` the app has none of, in place of its `change-`
#   entry. It counts only once the owner confirms it with `sv review`; until then it is your word.
# delete-account = { path = "/account/delete", form = { password = "{password}", csrf_token = "{csrf}" } }
# upload = { path = "/upload", field = "file", form = { csrf_token = "{csrf}" }, serves-at = "/files/{name}", max-bytes = 1048576 }
#   Declare every upload the app takes: an upload not declared here is never tried, and the report
#   cannot tell it from one that is safe. Several are a list, `upload = [{ path = "/avatar", ... }, { path = "/files", ... }]`:
#   each is tried, and an upload check is credited only when it holds on every one.
#   `field` is the form field the file goes in; `serves-at` is where an upload can be fetched back,
#   with {name} standing for its file name — leave it out if uploads are never served over the web.
#   `max-bytes` is the largest file you say the app accepts, which is what it is held to.
#   If the app takes only some kinds of file, add `accepts = ["html"]` (extensions or media types, in your order):
#   every file `sv` sends is the first of those it can make (gif, png, jpg, html, pdf, txt, csv, json), a GIF without it.
#   At level 3 (`[app] level = 3`) it also sends an image whose header says 30,000 by 30,000 pixels, of the first
#   image kind on `accepts` (gif, png, or jpg), after a real one-pixel image of that kind.
#   And, when `accepts` names jpg and `serves-at` is given, a photo carrying a made-up location, fetched back to see
#   whether the app removed it.
#   If the app unpacks compressed files, add `unpacks-archives = ["zip", "gzip", "tar", "7z"]` (only those it
#   unpacks; `tar` and `7z` are stored, uncompressed), `max-unpacked-bytes` (the most one may unpack to), and
#   `max-files` (the most files one zip may hold): `sv` sends one just over each, after its other uploads, at most
#   1 GiB unpacked. At level 3 (`[app] level = 3`) it also sends a zip or tar holding a link to a file inside it.
# reset = { request = { path = "/forgot", form = { email = "{user}", csrf_token = "{csrf}" } }, use = { path = "/reset", form = { token = "{code}", password = "{new_password}", csrf_token = "{csrf}" } } }
#   A forgotten-password reset. The run gives the app a mail server that keeps what it is sent, at
#   SMTP_HOST and SMTP_PORT (no encryption, any user name and password accepted); `{code}` is the
#   code or the token from the link in the email. Add `code-pattern = "…"`, a regular expression
#   whose first group is the code, when it is not a link's `token`, `code`, or `key`.
# email-code = { request = { path = "/login/code", form = { email = "{user}", csrf_token = "{csrf}" } }, use = { path = "/login/verify", form = { code = "{code}", csrf_token = "{csrf}" } } }
#   Signing in with a code or link the app emails, beside the password. The code is used in the
#   same browser session that asked for it; `code-pattern` works as for `reset`.
# activation = { use = { path = "/activate", form = { code = "{code}", csrf_token = "{csrf}" } } }
#   Activating an account with the code the app emails at sign-up (needs `signup`). `code-pattern`
#   works as for `reset`.
# flow = { steps = [{ path = "/checkout/address", form = { street = "1 Main St", csrf_token = "{csrf}" } }, { path = "/checkout/pay", form = { card = "4242", csrf_token = "{csrf}" } }, { path = "/checkout/confirm", form = { csrf_token = "{csrf}" } }], completed = "Order placed" }
#   Anything done in more than one step, in order. `completed` is text the last step answers with
#   only when the whole thing really finished — in the page, or in the address it sends you on to.
#   The probes go through it once in order, then try skipping steps as another user. Where the
#   app has more than one such flow (a checkout, an application, a reset), name each instead:
#   `flows = [{ steps = [...], completed = "Order placed" }, { steps = [...], completed = "Sent" }]`.
#   With one flow named, the result can only be "checked in part". Give `flow` or `flows`, not both.
# totp = { path = "/login/2fa", form = { code = "{code}", csrf_token = "{csrf}" } }
#   The code step of a two-factor sign-in, sent after the password in the same session. Needs
#   `seed`: make one more account from SV_USER_TOTP and SV_PASSWORD_TOTP, and enroll it in
#   two-factor sign-in with SV_TOTP_SECRET (base32, as an authenticator app takes it). The probes
#   work out its codes themselves and try one twice, and one from a few minutes ago. If admins
#   sign in with a code too, enroll the SV_ADMIN account with SV_ADMIN_TOTP_SECRET (also base32):
#   the admin checks then finish the admin's sign-in with its code. Both secrets are made fresh for
#   each run and never appear in a report.
# browser = { text-form = "/notes/new", shows = "/notes" }
#   Checks made in a real browser (a headless Chromium on the same fenced network), signed in as the
#   first user: that the sign-out control on each private page can really be seen; that clicking it,
#   with a sign-in made for the purpose, empties what the app kept in the browser's storage; and,
#   with `text-form`, that text typed into that page's form is shown as text and not run as code on
#   the page that shows it (`shows`, or wherever the form leads when that is left out). It also
#   lists what the signed-in pages try to send to other sites, and looks in it for the test
#   account's own details. `browser = {}` asks all but the typed text.
#   Where the app shows a person's text in more than one place, name each form instead:
#   `browser = { text-forms = [{ form = "/notes/new", shows = "/notes" }, { form = "/profile" }] }`.
#   Each is typed into and its page read; with one form named, the result can only be "checked in
#   part", one sample of the places text is shown. Give either `text-form` or `text-forms`, not both.
# private-websocket = "/ws"
#   A WebSocket that only a signed-in user should be able to open. The handshake is sent with the
#   first user's session, then with no session, with one the probes made up, and after signing out.
#   Several, each tried the same: `private-websockets = ["/ws", "/chat"]`, in place of
#   `private-websocket`. With one named, the result can only be "checked in part".
# [[stack.run.users.sensitive]]   # one table per action the app counts as highly sensitive (V7.5.3),
#                                   # after every other line of [stack.run.users]
# path = "/transfer"
# form = { amount = "1", note = "{marker}", password = "{password}", csrf_token = "{csrf}" }
# check = "/transfers"   # a private page where `{marker}` shows once the action has taken
#   `{password}` where the app asks for the password again. An app that asks for it on a page of its
#   own first adds `confirm = { path = "/confirm-password", form = { password = "{password}" } }`.
#   Asked only at level 3: `sv` sends each with a wrong password, then the right one, as an account
#   made for it when there is `signup`, otherwise the first user. An action that cannot be undone
#   is fine to list: the copy of the app is thrown away afterwards.

# [stack.auth]
# Every way to sign in, by the path or the name the code uses: the sign-in form's path, each "sign in
# with" provider's, a magic link's, an API key's header. `sv` lists the ways in it finds in the code
# beside the question about them, and reports any this list does not name. Leave it out to compare
# nothing; a path names the paths below it too ("/auth/google" covers "/auth/google/callback").
# pathways = ["/login", "/auth/google", "x-api-key"]
#
# If a proxy in front of the app signs people in and tells the app who is asking in a header on every
# request (Tailscale Serve, oauth2-proxy, Cloudflare Access, Google's Identity-Aware Proxy), say so
# with the two lines below, and keep `auth = true`. The app is then not asked about passwords or
# sign-in sessions, which it does not keep. Write them only if the app keeps neither: `sv` reads the
# code for a password check, a password field, or a session, and asks about both again where it finds
# one. Everything then rests on only the proxy being able to reach the app, which `sv` cannot check.
# `sv run` then sends that header itself, naming each of its two test users in turn, where it would
# fill in a sign-in form: under [stack.run.users] leave out `login` and `signup`, keep `private`,
# `owned`, and the rest, and give a `seed` only if the app lets in only the people it already knows.
# via = "proxy-header"
# header = "Tailscale-User-Login"

[data]
# What kinds of information the app holds about people. Starts commented out, like the capabilities:
# a list nobody filled in is read as unanswered, and the app is held to ASVS level 2, the level for
# apps that hold sensitive information, until it is answered. (An app whose audience is customers or
# the public is held to level 2 whatever it holds.) Remove the `#` and list what it holds,
# or write [] if it holds nothing about people at all.
# contact | financial | payment-card | health | government-id | credentials
# children | location | files | business-confidential | other-personal
# (spelled as listed: a name not on the list is held to the higher level, and the report says so)
# categories = ?

[capabilities]
# Every answer below starts commented out, so a line nobody answered is read as unanswered, never as a
# quiet "no". For each one you can answer, remove the `#` and replace `?` with true or false.
# auth = ?                    # does anyone sign in?
# oauth = ?                   # sign-in through Google/Microsoft/etc.
# authorization-server = ?    # do OTHER apps sign their users in through THIS one?
# mcp-server = ?              # do AI tools connect to THIS app over MCP, to use tools it offers?
# jwt = ?                     # self-contained tokens (JWT) rather than opaque session ids
# uploads = ?                 # can anyone upload a file?
# payments = ?                # does it take money?
# email = ?                   # does it send email?
# public-api = ?              # can other programs connect with an API key?
# scheduler = ?               # are there background or scheduled jobs?
# multi-tenant = ?            # do separate customer organizations share one system?
# webrtc = ?                  # real-time audio or video calls
# out-of-band-auth = ?        # sign-in codes sent by phone, SMS, or push (emailed ones: `email-code`, above)
# shared-hostname = ?         # do other applications share this app's address?
# rich-text = ?               # does it show formatted text people write: an editor's rich text, Markdown, CSS, templates?
# (No `ai` here: whether the app has an AI feature is `enabled` under [capabilities.ai], below.)
# multiple-services = ?       # does this run as more than one service talking over a network?
# external-apis = ["api.example.com"]   # host names it calls; [] if it calls none
tls = "terminated-upstream"   # off | self | terminated-upstream

[repository]
# How the code is developed and shipped. Ten AISVS Appendix C requirements turn on the first one.
# ci-cd = ?                   # GitHub Actions, GitLab CI, Jenkins or similar
# hosted-scm = ?              # hosted source control with branch protection or a merge queue
# outside-contributors = ?    # code contributions from people outside the team
# iac = ?                     # Terraform, CloudFormation or CI workflow files in the repository
# Folders that are not the app: test fixtures, example apps, sample code. Still checked, and their
# findings still count, listed apart; what they use cannot change which requirements apply.
# `*` stands for one folder name. The report lists them, so never put the app's own code here.
# not-the-app = ["examples", "crates/*/tests/fixtures"]

# CodeQL is off unless turned on here. Its license allows it only on an app released under an
# open-source license, for academic research, or with a paid GitHub Advanced Security license;
# `sv` cannot tell which applies, so turn it on only when one does.
# [tools]
# codeql = true

# What is known of each AI model the app uses, for the list `sv sbom --models` prints. `sv` lists it as this file gives it, not
# checked, so write only what a person or the model's own page says, and leave out what is not known. It credits nothing.
# [[model]]
# name = "gpt-4o-2024-08-06"        # as the code has it, or a model file's path from this folder
# license = "..."
# datasets = ["..."]                # what it was trained on, by name
# data-origin = "..."               # where that data came from

# What is known of each outside service the app calls, for the list `sv sbom --services` prints. `sv` lists it as this file
# gives it, not checked, so write only what a person says or the code shows, and leave out what is not known. It credits
# nothing. Name the service under `external-apis` too: that is the list the app is compared with.
# [[outside-service]]
# name = "api.example.com"          # its host name alone, never a whole address, which can hold a key
# purpose = "..."                   # what the app uses it for
# sends = ["..."]                   # what is sent to it: email addresses, order details

# A folder the owner leaves out of the checks, with the reason the report prints beside it. It
# counts only once the owner confirms it in `sv review` in their own terminal; until then it is
# read as `not-the-app`. Once confirmed, no finding there counts except a key or password, which
# counts wherever it is. Propose one only when the owner asks, and never for the app's own code.
# [[left-out]]
# folder = "tests/recorded"
# why = "Recorded answers from the payment provider, replayed in tests, not code that runs."

[capabilities.ai]
# enabled = ?                 # does the app have an AI feature at all?
# can-act = ?                 # may it change data, not just answer?
# stores-history = ?          # is conversation history kept between visits?
# moderation = ?
# rag = ?                     # does it search documents of the app's own: a document store, search index, or vector database?
# web-search = ?              # does it search the web or read web pages? (a web search is this, not rag)
# generates-media = ?        # does it make images, audio, or video? (matters only at level 3: `level = 3` under [app])
# mcp = ?                     # does it reach tools over the Model Context Protocol?
# training = ?                # does this app train or fine-tune a model?
# self-hosted = ?             # does it host or deploy model files itself, rather than calling a vendor's API?
# multi-agent = ?             # several AI agents that must identify each other?
# multimodal = ?              # does it take images, video or audio, rather than typed text only?

# Numbers you state as policy, which the checks hold the running app to.
# Leave one out and nothing is claimed about it either way.
[policy]
# failed-sign-ins = 5     # wrong passwords in a row the app should allow before pushing back
# within-minutes = 15     # the window `failed-sign-ins` applies within (recorded, not tested: every
#                         # attempt this makes lands within a few seconds)
# failed-codes = 5        # wrong emailed sign-in codes in a row before pushing back (with `email-code`)
# ai-requests-per-minute = 20   # messages a minute the AI feature passes on before refusing (with `ai`)
# requests-per-minute = 30   # records a minute one user can create through `owned` (and each of
#                            # `creates`) before the app
#                            # pushes back; one more than this is sent
# idle-timeout-minutes = 15       # how long a session may sit unused (checked by `sv run --slow`)
# session-lifetime-minutes = 60   # how long a session may last however busy (`sv run --slow`, up to 90)
# The most days a known vulnerability may stay unfixed, by how serious it is. `sv audit` compares
# each one's age with these; a severity left out is counted as overdue whatever its age.
# fix-within-days = { critical = 7, high = 30, medium = 90, low = 180 }
# Words nobody should be able to build a password from: the app's name, your organization's, a
# product or project name. The sign-up probe tries a password made of the first one of at least
# four letters, and the app should refuse it.
# context-words = ["myapp", "myorganization"]
# limit = { name = "projects per account", at-most = 3, path = "/projects", form = { title = "{marker}" } }
#   A business limit your documentation states (V2.3.2): the signed-in run makes `at-most` of them, then one more.
#   The extra one going through is a finding; it refused (not a 429 from a rate limiter) is the limit seen held.

# How the app is built. These are the questions no tool can settle, so a person has to answer them.
# Each one is "yes", "no", "not-sure", or "planned", `where` names the file that does it, and `by` says who
# answered: "owner" for you, "ai-tool" for the AI coding tool that wrote the app.
#   yes       — the word of whoever answered that the control is there. Yours is reported as
#               "attested by the owner"; the AI tool's as "stated by the AI coding tool", which is
#               weaker still, because it is the author grading its own work. Neither is evidence,
#               and each requirement stays on the list of tests to write.
#   no        — the control is not there. The report says so, as something to fix.
#   not-sure  — adds nothing, and is the right answer when you do not know. Leaving a question
#               out entirely comes to the same thing.
#   planned   — decided, and not built yet: the answer to give before there is code, with `where`
#               naming the file it will be in. It counts for nothing. Once the app has code, a
#               planned file that is not there is reported as decided, never built; once it is
#               there, change the answer to yes or no.
# An answer without `by` counts as the AI tool's: write by = "owner" only for an answer the
# owner gave. It counts as the owner's only once they run `sv review` in their own terminal, which
# records it with a `seal`; until then it counts as the AI tool's. Run `sv report` to see the
# questions that apply to this app.
#
# A person can confirm what the AI tool answered, after looking for themselves, and it then counts as
# much as their own word, shown as "stated by the AI coding tool, confirmed through sv review". The AI
# tool may propose one, saying what the person could look at:
#   confirmed = { by = "ai-tool", how = "what to look at, and what it should show" }
# It counts only once the person runs `sv review` in their own terminal and records it: that writes
# their name, the date, the answer and `where` it confirms, and a seal. An entry written any other
# way, `by = "owner"` included, is a proposal; `sv` cannot tell who typed a line in this file.
# It stops counting after 90 days, when the answer changes, or when the `where` file changes after `on`.
[design]
# "V8.3.1" = { answer = "yes", where = "server/auth.py", by = "owner" }
# "V2.2.2" = { answer = "not-sure", by = "ai-tool" }
# "V13.2.1" = { answer = "planned", where = "server/services.py", by = "owner" }
# "V15.3.1" = { answer = "yes", where = "views/index.ejs", by = "ai-tool", confirmed = { by = "ai-tool", how = "Open a product page and its source; only the fields shown should be sent." } }

# Checks made by hand: the ones no tool can make, such as the certificate on the live site or two
# people booking the same slot. `sv questions` lists them, with how to make each one. Record what
# happened, keyed by the requirement id:
#   result = "done"     — checked, and it holds. Reported as "checked by hand by the owner" when
#                         by = "owner", never as "checked", which means an automated check looked.
#   result = "problem"  — checked, and it failed. The report lists it as something to fix.
#   result = "not-yet"  — adds nothing.
#   on  = the day it was checked, as "YYYY-MM-DD". A check older than 90 days counts for nothing
#         until it is made again, because certificates expire and apps change.
#   how = one sentence of what was done and what was seen. Required: it is the evidence, and the
#         report prints it.
#   by  = "owner" or "ai-tool", as for [design]; left out, it counts as the AI tool's, and
#         "owner" counts as the owner's only once recorded through `sv review`.
#   confirmed = { by = "ai-tool", how } — proposes that a person make a check the AI tool made; as
#         for [design], it counts, as much as their own check made by hand, once they have made it
#         and recorded it through `sv review`.
#   reviewer = for AC.4.1 only, a person reviewing the code the AI tool wrote: "someone-else" or
#         "the-requester". The requirement counts a review only by someone other than the person who
#         asked the tool for the code; `sv review` asks which, and seals the answer with the entry.
[checked-by-hand]
# "V12.2.2" = { result = "done", on = "2026-09-26", by = "owner", how = "Opened the live site; the padlock shows a trusted certificate for the right name, valid to December." }

# Findings a person has looked at and set aside. One [[finding-review]] each, naming the finding by
# the rule, file, and fingerprint the report prints beside it:
#   verdict = "false-alarm"    — the code is fine. The finding leaves the list of things to fix,
#                                and holds until the flagged line changes, or a line above it
#                                that sets a value it uses.
#   verdict = "accepted-risk"  — a real problem, lived with for now. It stays on the list, labeled,
#                                and lapses after 90 days.
#   verdict = "counts"         — a finding in test code (a test file's Bandit finding, ADR-091) that a
#                                person has read and found real. It counts as a finding, not as
#                                information. Refused for any other finding.
#   why = what was looked at and what it showed, at least 40 characters (80 for a key or password,
#         saying why it is not a real one; a key or password cannot be an accepted risk).
#   by  = "ai-tool" for the AI tool's proposal. Every entry is only a proposal, and the finding
#         still counts, until a person has read the code and recorded it by running `sv review` in
#         their own terminal, which writes their name in `by`, the day in `on`, and a `seal`.
# Setting a finding aside never makes its requirement "checked": a person's word that a warning
# was wrong does not show the protection is there.
# [[finding-review]]
# rule = "ast.open-redirect"
# file = "app.py"
# fingerprint = "v2-3f2a9c1e0b7d4a55"
# verdict = "false-alarm"
# why = "The next= value is looked up in a fixed list of our own paths on the line above."
# by = "ai-tool"

# The answers that set the level, [app] audience and [data] categories (and [app] level when it is
# there), as the owner confirmed them. Written only by `sv review`, which shows them and asks; never write it yourself. Until it
# holds, the report says the level rests on answers nobody has confirmed, and an answer changed
# after it was confirmed is unconfirmed again. It never changes the level.
# [scope-review]

# [policy] fix-within-days as the owner confirmed it. Written only by `sv review`, which shows the time
# frames and asks; never write it yourself. Confirmed, it is the documentation V15.1.1 asks for (how
# soon a known vulnerability is fixed), on your word; changed afterwards, it is unconfirmed again.
# [policy-review]

# The capability answers above as the owner confirmed them. Written only by `sv review`, which lists the
# answers and asks; never write it yourself. A confirmed answer is shown as yours, not your AI coding
# tool's; it switches no requirement on or off, and changed afterwards it is unconfirmed again.
# [capabilities-review]

# The pages meant for everybody (`public` above) as the owner confirmed them. Written only by `sv review`, which
# shows each and asks; never write it yourself. A page added to `public` later is not covered by it.
# [public-review]

# Lines of the checklist before going live (before-going-live.md) that you ticked in `sv review`.
# Written only by `sv review`, which offers each thing to do not yet ticked; never write it yourself,
# and never tick a line in the Markdown, which is written again with each report. Each one only marks
# the line done in the next checklist: it credits nothing, and it is never a check by hand, which has
# a question of its own in `sv review`.
# [[checklist-done]]
"#;

pub const INSTRUCTIONS: &str = r#"Hand this to your AI coding tool, along with the starter file above.

  Fill in stackvet.toml for the app in this folder. Every answer decides which OWASP ASVS
  requirements are judged to apply.

  - If there is no code yet, write it first, before any code, for the app as it will be. It is the
    design brief: decide each answer with the person, and what you decide here is what the app is
    built to and checked against. Then, before writing the code for each feature the app will have,
    go through the design-time prompts for it (`sv prompts` lists every one) and its brief
    (`sv brief --feature …`), which includes them.
  - Once there is code, answer for the app as it actually is, not as it is meant to become.

  Three rules:

  1. Every capability line starts commented out, with `?` where the answer goes. Remove the `#` and
     write true or false for each one you can answer. A line left commented out is read as
     "nobody answered": every requirement that turns on it is reported as not assessed, never as
     resolved, which is the honest answer when nobody knows. The same holds for `[data]
     categories`: left commented out, the app is held to the higher level; `[]` says it holds
     nothing about people, so write it only when that is true. The one line written in already is
     `tls`, which is read as `terminated-upstream` unless you say otherwise.

  2. If you are unsure whether a capability is present, say true. A capability claimed but absent
     costs a requirement that did not need meeting. A capability present but denied is the one
     mistake that matters: it is how a real requirement gets marked "not applicable". Never write
     false to get a line out of the way.

  3. Once there is code, do not describe the app you were asked to build. Describe the code that is
     there. If the payment flow was planned and then dropped, payments is false. Before there is
     code, and for a feature still to be written, a capability the app is planned to have is true:
     rule 2, applied to the plan. Change the file before you add a capability the plan does not have.

`sv` does not take this file at its word. It looks for each claim in the code and reports what it
finds: confirmed, contradicted, asserted-but-unsupported, or unverifiable, or unanswered for a line
left commented out. A claim of "no" never
switches off a requirement the code says applies.

  Naming requirements in your tests

  If a test exists to satisfy a particular OWASP requirement, write that requirement's id into the
  test — in its name, or in a comment on the line above it:

      def test_V1_2_4_search_uses_bound_parameters():   # or: # covers V1.2.4
          ...

  `sv` reads those ids back and, for each test the test report says passed (or, with no test report, when
  the whole suite passes), reports that requirement as tested by the app's own tests, naming the file and line so anybody can go and look.
  That is a status of its own, below a check of `sv`'s, never checked. Only an id in a code file counts,
  and a requirement about documentation, deployment or design is never credited by a test. Ids may be written
  with underscores or dots; `V1.2.4` and `V1_2_4` are the same requirement.

  This is the only way a test counts. Matching tests to requirements by what they are called would
  credit a requirement on the strength of a name somebody chose for other reasons, and `sv` will
  not do that. A test that names nothing is not evidence about anything in particular, which is a
  perfectly fair thing for a test to be — most tests are.

  Which tests to write

  `sv report` lists, under "Tests worth writing first" in compliance.md, the level 1 requirements
  that apply to the app and have nothing stronger than someone's word, and no test naming it; report.json
  (`tests_to_write`) and `sv mcp` give the whole list, every level, lowest first. Work down it: for each requirement the app really meets, a test that shows it, with the
  id in its name. Where the app does not meet one yet, that is the thing to fix first, and the test
  follows.

  Writing a test report

  If your test command can write a report of its own, say where in `test-report` and have the command
  write it there. `sv` reads JUnit XML, which every common runner can write (`pytest
  --junitxml=/sv-reports/junit.xml`, `gotestsum --junitfile=…`, `jest --reporters=jest-junit`,
  Maven's surefire, RSpec's JUnit formatter); TAP (`node --test --test-reporter=tap
  --test-reporter-destination=/sv-reports/tests.tap`, `bats --formatter tap`); the JSON `go test -json`
  writes (`go test -json ./... > /sv-reports/go-test.json`); and the JSON jest and Vitest write
  (`jest --json --outputFile=…`, `vitest run --reporter=json --outputFile=…`). It tells which by how
  the file opens, and refuses a report it cannot read whole rather than counting part of it.

  It matters more than it sounds. Without a report `sv` sees one exit code, so a suite with a
  single failing test credits nothing at all — not even the forty tests that passed and named a
  requirement. With one, those still count. And when every test passes, `sv` cannot tell without a report
  which tests ran: one that was skipped counts too, with a note that says so. With one, only the tests it
  says passed count, and the report lists the requirements that were named and not counted.

  Write it under `/sv-reports`. Your app's own folder is mounted read-only while it runs, because
  `sv` reads code and does not let the code it is checking rewrite itself mid-check, so that is the
  one place a runner can put a file. A relative path in `test-report` is taken as relative to it.

  Name only what the test really covers. Nothing here can check that the test does what it says,
  and a test pointed at the wrong requirement leaves that requirement looking examined when nothing
  examined it.

  Running `sv` in a CI workflow

  By default a check that finds something still exits 0; only a check that could not run fails. So a
  workflow step that runs `sv` must ask it to fail: `sv check . --fail-on attention:high` stops on
  anything high or critical (`attention` alone on any finding of low severity or worse), and the same flag works for
  `sv report`. A step without it passes whatever was found.
"#;
