# A run by a proxy's header leaves out three kinds of check that could be made with the header

**Status:** partly done: the checks in a real browser on a run by a proxy's header, and the standing advice of probe.cross-site-request-accepted, which names a session cookie such an app does not have

Found 27 December 2026 by cloud session funny-thompson, building the second half of backlog 0823 (ADR-171, point 6).

A run of an app a proxy signs people in for (`via = "proxy-header"` under `[stack.auth]`) leaves out every check
that needs a sign-in of the app's own, and says so in one line. Three kinds were left out only because they are
written around a sign-in form or a cookie, and what they ask matters as much for such an app:

- The checks in a real browser (`crates/sv-check/src/browser.rs`: whether typed markup comes back as text,
  V3.2.2, and what the pages try to reach). The browser is handed the session's cookies; it would have to be made to
  add the proxy's header to every request its pages make to the app, and to nothing else. Today the run says
  "nothing was in front of the app inside the fence to add that header".
- The private WebSocket (`websocket_session_checks`, V4.4.2 to V4.4.4). The proxy adds its header to the
  handshake too, so a page on another site can open the socket as the signed-in person unless the app checks the
  Origin: for such an app this is the main risk, with no SameSite cookie to soften it. The part about a session of
  the app's own (V4.4.3, V4.4.4) stays left out.
- The redirects outside sign-in (`page_redirect_check`, V3.7.2), which are asked as the first user and need no
  form, only that user's session.

Also worth a look while there: the fix text of `probe.cross-site-request-accepted` ends "and set SameSite on the
session cookie", which does not help an app with no cookie; the finding's own words are right, the standing advice
is not for this kind of app.

**What done looks like.** Each of the three runs with the proxy's header where it runs with a cookie today, with a
test against an app that gets it wrong, and the one line of what was left out no longer names the requirements
they speak to. ADR-171 gets a dated entry.

**Size.** Small to medium each; the browser is the largest. No owner's decision needed.

**Built in part, 27 December 2026, by cloud session funny-thompson.** Two of the three kinds are asked with the
proxy's header:

- The private WebSocket: where a handshake comes from (V4.4.2), by `websocket_origin_check` in
  `crates/sv-check/src/signed_in/proxy_header.rs`. What is asked of a session of the socket's own (V4.4.3, V4.4.4)
  stays left out and is still named in the run's one line.
- The redirects outside sign-in (V3.7.2): `page_redirect_check` asks as the first test user by the header.

Neither `redirects` nor `private-websocket` is named as set and not used any more. Tests:
`crates/sv-check/src/signed_in/proxy_header_asked_tests.rs` (eight) and one in
`crates/sv-manifest/src/proxy_identity_tests.rs`. The record is ADR-171, "Later, 27 December 2026: two of the
questions left out are asked with the header".

**What remains.**

- The checks in a real browser (`crates/sv-check/src/browser.rs`). The browser is handed cookies today; it would
  have to add the proxy's header to every request its pages make to the app, and to nothing else.
- The fix text of `probe.cross-site-request-accepted`, which ends "and set SameSite on the session cookie": advice
  that does not help an app with no cookie.
