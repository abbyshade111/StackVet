# New checks and probes for the ASVS requirements StackVet says nothing about

**Status:** done, 13 December 2026

Filed at the owner's request, 20 October 2026, from DESIGN, "What could be added for the ASVS requirements StackVet
says nothing about (20 October 2026)", which has each requirement's proposal and why. Severity: low (each adds
coverage; none fixes a wrong answer). Each part is a new or extended rule: it needs a test that breaks what it guards,
regenerated coverage, and a decision record where it changes what `sv` runs or what a report concludes. None needs `sv`
to open a new network connection. The level 1 and 2 ones come first; 71 of the 103 requirements are level 3 and wait
for backlog 0507.

1. **Stock default credentials in connection addresses and compose files** (V13.2.3, L2): static, finding only; the
   fix backlog 0431 offered. Small.
   Built 24 October 2026: two findings-only pattern rules in `data/secret-rules.json`,
   `secrets.default-credential-address` (a database or broker address whose user and password are both stock
   defaults, such as postgres:postgres or guest:guest) and `secrets.default-credential-setting` (a database or
   broker image's password setting given one, in a compose or settings file). They cite V13.2.3, and V13.3.1 and
   SBD-AC-05 too, as a password written into the code; each finding says a default kept only for a test copy is
   fine if the real service has its own. Pattern rules can now be findings-only (`findingsOnly`), so a clean
   secrets scan does not claim V13.2.3, and `tools/coverage.py` reads them so: V13.2.3 is "Can only be found
   failing". Tests in `crates/sv-check/src/secrets/default_credentials_tests.rs`, with the defaults built from
   pieces. Broken on purpose: without the findings-only filter, a clean scan offered V13.2.3; with the patterns
   emptied, the found cases went red; and before `coverage.py` knew the flag, the page said "Can be checked".
   **Part status:** done, 24 October 2026
2. **LaTeX started with shell escape** (V1.2.8, L2): static, finding only. Small.
   Built 24 October 2026: `ast.latex-shell-escape`, a code rule that only ever reports. pdflatex, xelatex,
   lualatex, or latexmk started with `-shell-escape`, `--shell-escape`, or `-enable-write18`, through Python's
   `subprocess` and `os.system`, PyLaTeX's `generate_pdf(compiler_args=...)`, Node's `child_process`, or a shell
   script; `-no-shell-escape` is not reported. Every other language says it is not looked for there yet, and
   credits nothing either way. Thirteen witnesses in `crates/sv-check/src/ast/tests.rs`. V1.2.8 is "Can only be found
   failing". Broken on purpose: without the boundary before the dashes, both `-no-shell-escape` cases were
   reported; with the program names emptied, the seven found cases went unfound.
   **Part status:** done, 24 October 2026
3. **TURN relay settings** (V17.1.1, V17.1.2): static, from the coturn file, crediting in part. Small to medium.
   Built 24 October 2026 (ADR-146): `crates/sv-check/src/turn_relay.rs` reads every `turnserver.conf`, and a coturn
   service's `command` flags in a compose file. V17.1.1 is credited in part when the settings refuse every reserved
   range (0.0.0.0/8, 10.0.0.0/8, 100.64.0.0/10, 169.254.0.0/16, 172.16.0.0/12, 192.168.0.0/16, fc00::/7, fe80::/10),
   with `no-multicast-peers` set and `allow-loopback-peers` not; an `allowed-peer-ip` inside a range undoes it. V17.1.2
   is credited in part when `user-quota` and `total-quota` are both above 0. Either short is a finding that says what;
   no relay settings say nothing. Six tests in `crates/sv-check/src/turn_relay/tests.rs`. Broken on purpose: with the
   range coverage always yes, the test that takes out each range went red; with `allowed-peer-ip` ignored, the test
   of an address let back in went red.
   **Part status:** done, 24 October 2026
4. **Malformed signaling messages, then a normal one** (V17.3.2, L2): probe. Medium.
   Held 24 October 2026, at the owner's word ("Hold part 4"), when the build turned out larger than planned. Built
   on the branch `claude/0625-4`: the optional `signaling = { path, message, answer }` entry under `[stack.run]`,
   the probe's three connections and what they conclude, and WebSocket frames that match RFC 6455's own example.
   A test against a real WebSocket server (aiohttp) found that a server reads frames sent in the same packet as the
   handshake as a second HTTP request: a client must wait for the server's `101` before sending them. Both of the
   sidecar's ways of sending a request (the `nc -e` script and the exec session) send it whole, so both must learn
   to wait, and a Docker test should run the real sidecar against a real WebSocket server. ADR-149 stays proposed.
   **Still on hold, 20 November 2026, at the owner's word:** few apps built with an AI tool use WebRTC, and
   this part has the most left to build of the four held parts. ADR-149 stays proposed.
   **Taken off hold, 13 December 2026, at the owner's word** ("if you see a way forward with it, go ahead and build
   it, please"). The way forward: the sidecar sends the handshake alone, reads the answer's head a line at a time to
   its blank line, and sends the frames only when that answer is a `101`, in both its ways of sending (the `nc -e`
   script and the exec session); a request with no frames is sent as before. A Docker test runs the real sidecar
   against a real server that, as aiohttp did, does not read frames that arrive with the handshake, and shows the
   normal message unanswered when sent at once and answered when sent after the `101`. The work on `claude/0625-4` is
   brought up to `main` and finished on a new branch. Two changes from that work: the finding is Medium, as this
   part's line says, not High; and a third connection with no answer, in a run that lost its sidecar, is not
   assessed, never a finding.
   **Built, 13 December 2026:** the sidecar sends a WebSocket handshake that carries messages alone and the messages
   only after a `101`, in each of its three ways of sending one after another (the exec session, an exec of its own,
   and a batch, which now sends each such request on its own in its place); sent all at the same moment, none goes.
   After the messages, two seconds for answers and then a goodbye (a close frame), so a connection ends at once rather
   than at the 15-second limit. `signaling = { path, message, answer }` under `[stack.run]`; answered after the
   malformed messages is credited in part, no answer is a Medium finding, `probe.signaling-stops-after-malformed`
   (ADR-149, accepted). A Docker test runs the real sidecar against a server that does not read what comes with the
   handshake. The part is done.
   **Part status:** done, 13 December 2026
5. **Access tokens with too little scope, and for another person with the same email** (V10.3.2, V10.3.3, L2): probe,
   from the stand-in provider. Medium.
   V10.3.3 built 24 October 2026 (ADR-148): the test provider mints an access token for a different person who has
   the first person's email address, and `crates/sv-check/src/oidc/tokens.rs` sends it as a bearer token to `shows`,
   where the first person's own token shows what they saved (V10.5.2's question saves it through `create`). Reaching
   it is a finding; not reaching it, with the first person's own token showing it before and after, is credited in
   part. Three tests in `crates/sv-check/src/oidc/subject_tests.rs`, and the provider's contract test runs the script.
   Broken on purpose: with the control skipped, an app that saved nothing was credited; with the script minting the
   other person under the first one's subject, the contract test went red. V10.3.2 is the next pull request.
   V10.3.2 built 24 October 2026 (ADR-148): a new optional entry, `scoped = { path, scope }` under
   `[stack.run.oidc]`, names a route that takes the provider's access token only with that scope; the provider mints
   one token with it and one without, and the one without taken there is a finding, refused (with the one with it taken
   before and after) credited in part. Three tests in `crates/sv-check/src/oidc/scope_tests.rs`, and the provider's
   contract test checks the scope it grants. Broken on purpose: with the token "without" given the scope after all,
   the credit test went red; with the script ignoring `scope`, the contract test went red.
   **Part status:** done, 24 October 2026
6. **Authorization-server metadata and settings** (V10.4.16, V10.6.1; V10.4.3, V10.4.8): one read of the app's own
   `/.well-known` documents, and a settings check for django-oauth-toolkit and node-oidc-provider. Medium.
   The published details built 24 October 2026 (ADR-147): two read-only requests to the app's own copy,
   `/.well-known/oauth-authorization-server` and `/.well-known/openid-configuration`, read by
   `crates/sv-check/src/as_metadata.rs`. Weak client authentication (or none listed, which RFC 8414 reads as
   `client_secret_basic`) is a finding against V10.4.16, and only key-based methods are credited in part; a response
   type holding `token` is a finding against V10.6.1, and only the allowed types are credited in part; `plain` PKCE
   is a finding against V10.4.6, never a credit. Seven tests in `crates/sv-check/src/as_metadata/tests.rs`. Broken on
   purpose: without RFC 8414's default, the details that list no methods were not reported; with the response types
   always allowed, the implicit flow went unfound. The settings half is the next pull request.
   The settings built 24 October 2026 (ADR-147): `crates/sv-check/src/as_settings.rs` reads django-oauth-toolkit's
   `OAUTH2_PROVIDER` and node-oidc-provider's configuration. A code over ten minutes is a finding against V10.4.3, and
   one of a minute or less is credited in part; a django-oauth-toolkit refresh limit left unset or `None` (never
   expires, its default) and node-oidc-provider's `rotateRefreshToken: true` are findings against V10.4.8. Six tests in
   `crates/sv-check/src/as_settings/tests.rs`. Broken on purpose: with an unset limit read as one, the defaults test
   went red; with the one-minute line at ten, the five-minute code was credited.
   **Part status:** done, 24 October 2026
7. **Authorization-server probes with an owner-declared test client** (V10.4.1, V10.4.2, V10.4.5, V10.4.6, V10.4.10,
   V10.4.12, V10.4.13, V10.6.2): redirect address, code reuse, PKCE, refresh reuse, client authentication, response
   mode, PAR, sign-out without a hint. Large.
   The first pull request built 24 October 2026 (ADR-151): `[stack.run.oauth-client]` in stackvet.toml, and
   `crates/sv-check/src/signed_in/oauth_client.rs`, which signs the first test user in and asks the server for a code
   with the registered redirect address, with three changed ones (V10.4.1), and exchanges the code twice (V10.4.2).
   The codes and tokens it issues are blanked from the record. Fourteen tests in `oauth_client_tests.rs` and one in
   `script/issued_keep_out_tests.rs`, against a fake authorization server. Broken on purpose, one at a time: the
   redirect read, the gate after the changed addresses, the second exchange's read, the introspection answer, the
   blanking, the list of what was issued, the refusal of a written-down secret, the note to an app that is no
   authorization server, and the reading of a crash or a limiter's answer as no refusal (ADR-021); each turned its
   own test red.
   The second pull request built 25 October 2026: `oauth_client/pkce.rs` (V10.4.6: a code asked for with no PKCE
   challenge and with `plain`, and one exchanged with the wrong verifier) and `oauth_client/refresh.rs` (V10.4.5, for a
   public client: a used refresh token sent again, and the newer one after it). The fake server moved to
   `oauth_client_fake.rs`; ten tests in `oauth_client_pkce_tests.rs`. Broken on purpose, one at a time, each of the
   eight guards turned its own test red.
   The third pull request built 25 October 2026: `oauth_client/client_auth.rs` (V10.4.10, for a confidential client: a
   code exchanged with no client authentication and with the wrong secret) and `oauth_client/response_mode.rs`
   (V10.4.12: a code asked to come back in the fragment and by a posted form). Nine tests in
   `oauth_client_auth_tests.rs`. Broken on purpose, one at a time, each of the eight guards turned a test red.
   The fourth pull request built 25 October 2026: `oauth_client/par.rs` (V10.4.13: a code for a request not pushed
   first, and a server that takes only pushed ones) and `oauth_client/logout.rs` (V10.6.2: a sign-out with no hint and
   with a forged one). The note for a first request that gave no code now names all eight requirements, not two. Nine
   tests in `oauth_client_par_tests.rs`. Broken on purpose, one at a time, each of the eight guards turned a test red,
   two of them only after tests were added for them.
   The fifth pull request built 25 October 2026, and ADR-151 accepted with it: with no `[stack.run.oauth-client]`
   and a published `registration_endpoint`, `sv` registers a client of its own and runs every check with it, its
   secret blanked with the rest. Four tests in `oauth_client_register_tests.rs`. Broken on purpose: with no
   registration tried, three went red; with the secret, or the management token, left out of the blanking, and with
   the consent-page note left off, one each.
   **Part status:** done, 25 October 2026
8. **CodeQL's C/C++ suite for the unmanaged code that turns V1.4 on** (V1.4.2, L2): outside tool, finding only. Medium.
   Built 24 October 2026 (ADR-150): a `codeql-cpp` adapter in `data/adapters.json`, turned on with the other CodeQL
   adapters. Its database is made with `--build-mode=none`, so none of the app's build scripts run, and the bundle's
   C/C++ security-extended suite (98 queries, measured into `data/codeql-suites.json`) runs over it. Seven
   integer-overflow queries each cite V1.4.2 as found failing only. The C/C++ queries come in the CodeQL bundle the
   owner installs, so `sv` fetches nothing new and ADR-111's fence is unchanged. Run end to end on a one-file C app
   with a planted `malloc(count * size)`: V1.4.2 read "needs attention" from line 8. Broken on purpose: with one rule
   mapped to a query the suite does not hold, the adapter tests went red.
   **Part status:** done, 24 October 2026
9. **Upload probes** (V5.2.5, V5.2.6, V14.2.8): an archive with a link in it, an image huge in pixels, image metadata
   kept. Small to medium.
   **To build, at the owner's word of 20 November 2026,** all three: they reuse the upload routes every run
   already tries, so each is a new file sent through the same route, with a record.
   **Proposed, 11 December 2026:** ADR-161, with the owner's word of that day that the level 3 probes of parts 9,
   10, and 11 run only when stackvet.toml holds the app to level 3.
   **Built, 11 December 2026,** in three pull requests (ADR-161, accepted; its as-built entries hold each probe's
   breaks): V5.2.5, a zip or tar holding a link (#2749); V5.2.6, an image whose header says 30,000 by 30,000 pixels
   (#2750); and V14.2.8, a JPEG photo carrying a made-up camera and place, fetched back. Each runs only at level 3 and
   is credited in part at most.
   **Part status:** done, 11 December 2026
10. **Response and caching probes** (V4.2.2, V14.2.5, V3.5.8, V3.5.7): Content-Length against the body; a private page
    with `.css` added and a missing static file answered with the main page; cross-site embedding headers on a private
    resource; script files compared signed in and signed out. Small to medium each.
    **To build, at the owner's word of 20 November 2026:** V3.5.7 and V3.5.8, each the same request signed in
    and signed out, which the signed-in suites already make; and V14.2.5 *in part*: whether the app answers a private
    page's address with `.css` added with the private page. Whether a cache in front would keep that answer is the
    hosting account's setting, which `sv run` cannot see and ConfigVet will read (ADR-157, Later, 20 November 2026).
    V4.2.2 is not built: web frameworks set Content-Length themselves, so the probe would almost never find anything.
    **Proposed, 12 December 2026:** ADR-162, three probes run only at level 3 (ADR-161), each built in a pull request
    of its own: V14.2.5 in part, then V3.5.8, then V3.5.7.
    **V14.2.5 in part built, 12 December 2026:** a private page asked for as the signed-in user at `/account.css` and
    `/account/sv-probe.css`; the person's page in reply is a finding, a refusal at both is credited in part (ADR-162,
    accepted for it).
    **V3.5.8 built, 12 December 2026:** a private page asked for as the signed-in user the way another site's image
    would be, after the same request from the app's own page; served with no `Cross-Origin-Resource-Policy` is a Low
    finding, refused or kept to its site is credited in part (ADR-162, accepted for it).
    **V3.5.7 built, 12 December 2026:** the scripts the front page and the private pages load from the app's own site
    asked for as the signed-in user and as somebody not signed in; the user's copy holding what they saved, or their
    sign-in name where the stranger's does not, is a Medium finding, every script the same both ways is credited in
    part (ADR-162, accepted). The part is done.
    **Part status:** done, 12 December 2026
11. **Signed-in flow probes** (V1.2.10, V2.4.2, V6.3.5, V7.5.3, V8.3.2, V6.7.2): formula-starting values in a
    spreadsheet export; a declared flow submitted at machine speed; the suspicious sign-in notice in the mail catcher;
    owner-named sensitive actions without a fresh sign-in; a role taken away while a session is open; WebAuthn
    challenges. Medium each.
    **To build, at the owner's word of 20 November 2026:** V8.3.2 (a role taken away while a session is open
    applies at once) and V7.5.3 (a sensitive action asks for a fresh sign-in), each needing a `stackvet.toml` entry
    naming the route, and so a record. V1.2.10, V2.4.2, V6.3.5, and V6.7.2 wait: human timing is hard to credit
    honestly, few apps have WebAuthn, the suspicious-sign-in notice needs more of the mail catcher, and formula
    injection matters only to apps that export spreadsheets.
    **Proposed, 12 December 2026:** ADR-163, two probes run only at level 3 (ADR-161), each with its own
    `stackvet.toml` entry and each built in a pull request of its own: V8.3.2 (`grant-admin` and `revoke-admin`), then
    V7.5.3 (`sensitive`).
    **V8.3.2 built, 12 December 2026:** `grant-admin` and `revoke-admin` under `[stack.run.users]`. The admin makes the
    second test user an admin, that user signs in and opens an admin page, the admin takes the role away, and the same
    session asks again. Refused, with a new sign-in refused too, is credited in part; still served is a Medium finding,
    `probe.role-kept-after-revoke` (ADR-163, accepted for it). V7.5.3 is next.
    **V7.5.3 built, 12 December 2026:** `[[stack.run.users.sensitive]]`, each action the owner counts as highly
    sensitive, with `{password}`, `{marker}`, a `check` page, and an optional `confirm`. Each is sent with a wrong
    password, then the right one, each from a sign-in of its own shown working first; taken with a wrong password, or
    with none asked for, is a Medium finding, `probe.sensitive-action-without-sign-in`, and refused beside the right
    password taking is credited in part (ADR-163, accepted). The part is done.
    **Part status:** done, 12 December 2026
12. **Static, finding only** (V6.5.8, V11.6.2, V6.3.6, V3.2.3): a one-time code checked against a time from the request;
    weak key-exchange parameters; email used as a sign-in factor; DOM-clobbering patterns. Small to medium.
    Built in four pull requests, each rule only ever a finding, so no record (the plan's Phase E): weak key-exchange
    parameters first, the same shape as `weak_keys.rs` (V11.6.1); then the one-time code checked against a time from
    the request; then email as a sign-in factor; then the DOM-clobbering patterns, the largest.
    The first built 25 October 2026: `crates/sv-check/src/weak_key_exchange.rs`, "ast.weak-key-exchange" (V11.6.2), run
    with the other configuration checks: a Diffie-Hellman prime under 2048 bits (Python's `dh.generate_parameters`,
    Node's `createDiffieHellman`, Java's key generators, Ruby's `OpenSSL::PKey::DH`, `openssl dhparam`), Node's
    `modp1`, `modp2`, and `modp5` groups, and Node's `createECDH` on a curve under 192 bits. A 192-bit curve is left to
    `weak_keys.rs`, which reads it wherever it is named, so one line is not reported twice. Six tests; broken on
    purpose, the size read, the comment skip, the groups, the curves, and the hookup each turned a test red.
    The second built 25 October 2026: "ast.otp-time-from-request" in `data/ast-rules.json` (V6.5.8): a one-time code
    checked against a time from the request, in pyotp's `verify(…, for_time=…)`, speakeasy's `totp.verify` and
    `verifyDelta` with `time`, `epoch`, or `timestamp`, and pquerna/otp's `ValidateCustom` and `GenerateCodeCustom`,
    the value read from the request or a name set from it. Four tests in `ast/otp_time_tests.rs`; broken on purpose,
    the request values, the keyword, the names followed, Go's argument position, and the function names each turned
    a test red.
    The third built 25 October 2026 (V6.3.6), `crates/sv-check/src/email_sign_in.rs`, in two halves, each only ever a
    finding: "config.email-sign-in-package", a dependency made for signing in by email (django-sesame,
    django-magiclink, drfpasswordless, passport-magic-link, npm's and Ruby's passwordless, Magic's SDKs,
    devise-passwordless, laravel-passwordless-login), placed at the line of the dependency file that names it; and
    "config.email-code-sign-in", stackvet.toml's `email-code` entry, placed at its line. Packages that offer email
    among many ways in (NextAuth's email provider, django-allauth) are not read. A finding in the signed-in suite, where
    the emailed code is shown to sign in, was tried first and left out: the suite's fake app signs in by email to test
    V6.5.1 and V6.6.2, which allow it below level 3, and 34 tests of a correct app would each have had to expect it.
    Five tests; broken on purpose, the ecosystem compare, the names made plain, the entry read, its line, and the
    hookup each turned a test red.
    The fourth built 25 October 2026 (V3.2.3), two rules in `data/ast-rules.json`, each only ever a finding at low
    confidence: "ast.dom-clobbering-fallback", a property of `window` or `document` the browser does not define, read
    with a `||` or `??` fallback (`window.config || {}`), the shape DOM clobbering takes over; and
    "ast.document-global-stored", a property the browser does not define set on `document`, which the requirement's
    text names ("avoiding storing global variables on the document object"). The browser's own properties, names that
    begin with a capital (constructors, read to see whether the browser has them), and vendor-prefixed names are left
    alone. Five tests in `ast/dom_clobbering_tests.rs`, each case read as JavaScript and as TypeScript; broken on
    purpose, each rule's object names and its list of the browser's own names, and the fallback's operators, each
    turned a test red.
    **Part status:** done, 25 October 2026

Already filed elsewhere: V10.5.3 is backlog 0620.

**The plan, 24 October 2026, at the owner's word** ("yes, write the plan into 0625 and start Phase A"). Checked
against `main` that day: every requirement in the twelve parts still reads "No check yet" in `docs/REQUIREMENTS.md`,
so none is overtaken. Level 3 is no longer waiting: backlog 0507 made it an opt-in (`[app] level = 3`, ADR-130), so
the level-3 parts can appear in a report, for an app that asks for level 3. The design entry's warning that V15.4's
`never` rule would be wrong at level 3 is not a live fault: a level-3 copy of `examples/flask-booking`, run that day,
shows V15.4.1 to V15.4.4 as not verified, not as not applying.

Each part is built as the Rust rules of backlog 0661 were: a claim of the part; a decision record first, as proposed,
where the part changes what `sv` runs or sends, adds a stackvet.toml entry, or credits anything; then the build, with
a test that breaks what it guards, regenerated coverage, and the example snapshots run after the last edit. One build
pull request at a time. In this order:

- *Phase A, static rules that only ever report, no record:* the stock default credentials (the first part), then
  LaTeX with shell escape (the second).
- *Phase B, a settings check that credits in part, with a record:* the TURN relay settings (the third).
- *Phase C, sign-in providers and authorization servers:* the server's own metadata and its settings (the sixth part,
  one record, two pull requests), the cheap first step the others build on; then tokens with too little scope or for
  another person with the same email (the fifth, a record, since its `resource-server` condition moves V10.3.1); then
  the authorization-server probe set (the seventh, a record for its test-client entry in stackvet.toml, built in four
  pull requests: redirect matching and code reuse; PKCE and refresh reuse; client authentication and response mode;
  PAR and sign-out without a hint).
- *Phase D:* malformed signaling messages (the fourth, a record for its new stackvet.toml entry); CodeQL's C/C++ suite
  (the eighth, a record, since it changes what `sv` runs).
- *Phase E, level-3 only:* the static rules of the twelfth part (no record), then the upload probes (the ninth), the
  response and caching probes (the tenth), and the signed-in flow probes (the eleventh), each with a record. Whether
  these are worth building now, with most apps held to level 1 or 2, is for the owner to say when Phase D is done.

About thirty build pull requests in all. **The owner's word on the eighth part, 24 October 2026:** "I approve of
fetching CodeQL's C/C++ pack, that's fine." That fetch is a change to what `sv` connects to, so its record (ADR-111,
whose exception is Semgrep fetching its rules, and `docs/ARCHITECTURE.md`'s fence) is written with the part's claim,
quoting these words. The owner asked for more about the seventh part's test client before deciding on it. **The owner's word, 24 October 2026, when Phase D was done:** on the seventh part's test client, "Yes, build it"
(ADR-151, proposed with its claim, five pull requests in place of four, the last for dynamic registration); on Phase E,
"Part 12 only", so the twelfth part's static rules are built after the seventh, and the ninth, tenth, and eleventh
wait.

**The owner's word on the held parts, 20 November 2026,** asked for suggestions and answering "Go with your picks":
part 4 stays on hold; part 9 is built whole; part 10 builds V3.5.7, V3.5.8, and V14.2.5 in part, and not V4.2.2; part 11
builds V8.3.2 and V7.5.3, and its other four wait. All of parts 9, 10, and 11 are level 3, so their checks appear only
for an app that asks for level 3 (ADR-130). Each is built as the plan above says: a claim, a record first where it
changes what `sv` sends or adds a `stackvet.toml` entry, and a test that breaks what it guards.
