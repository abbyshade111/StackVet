# cv has no rule for whether an nginx or Caddy file sets the header an app takes sign-in from

**Status:** claimed by cloud session funny-thompson, 2026-12-30

Found 27 December 2026 by cloud session funny-thompson, building backlog 0821.

**What is not read.** Where stackvet.toml says a proxy in front of the app signs people in and names them in a
header (`via = "proxy-header"` under `[stack.auth]`, ADR-171), `cv check` reads the compose file for a port open
around the proxy (`cv.identity-header-open-port`) and lists the proxy itself as not examined. When the proxy is
nginx or Caddy and its file is in the folder, `cv` reads that file already (`crates/cv-rules/src/nginx.rs`,
`crates/cv-rules/src/caddy.rs`) and still says only that it "has no rule for what a proxy does with that header".

**Why it matters.** nginx passes a client's own headers on unless told otherwise, so a `location` that sends
requests to the app and never sets the header lets a visitor write anyone's name in it. That is the same forgery
the compose rule looks for, by a way the compose file does not show.

**What to do.** A rule that, for the header stackvet.toml names, reads each place the proxy sends requests on:

- nginx: a `proxy_set_header` of that name in force where `proxy_pass` is. Take care with how nginx inherits it: a
  block that sets any `proxy_set_header` of its own drops every one set above it.
- Caddy: a `header_up` of that name inside `reverse_proxy`, or a `request_header` that removes it. Read Caddy's own
  page on `forward_auth` and `copy_headers` before saying anything of them, and write down which version was read.

Set and found: a credit in part (one file says so). Sent on with nothing setting it: a finding against V4.1.3.
Anything written with a variable, an `include`, or a directive the reader does not know: not assessed.

**What must not change.** The compose rule and its not-examined line for a proxy that has no file (Tailscale
Serve), which stays as it is.

**A new credit names what could fake it (ADR-169).** The pull request says what a credit here rests on, and ships
a file made to look right: the header set in one `location` and the app also reached from another that does not.

**Size.** Medium. No owner's decision is needed to start.
