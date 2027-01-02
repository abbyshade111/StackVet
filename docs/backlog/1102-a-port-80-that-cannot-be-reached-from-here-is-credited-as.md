# A port 80 that cannot be reached from here is credited as one that refuses plain HTTP

**Status:** claimed by cloud session funny-thompson, 2027-01-02

**Found** on 2 January 2027 while building backlog 0923, by reading `crates/sv-check/src/production.rs` (`refused_connection`).

**What happens.** `sv probe` asks the site's port 80 once. When `curl` says it could not connect, `sv` credits V12.2.1 in part, saying the site "refused the connection, so there is no plain-HTTP way in". It goes by the words "couldn't connect to server". `curl` 8.5.0 says those words both for a port that refused and for an address this computer has no way to reach. Measured here on 2 January 2027: `127.0.0.1` on port 1, which refuses, and an address with no route, gave the same sentence and the same exit code, 7.

**When it matters.** The questions over HTTPS, to the same addresses, have been answered by then, so most computers that see this can reach the site. It goes wrong where something between here and the site blocks port 80 alone and says so at once, as some company networks do. The comment in the code already says that is no answer about the site.

**What to do.** With `-v`, `curl` prints one line for each address it tried, and that line says "Connection refused" or "Network is unreachable". Credit only when every address tried refused, and say *not assessed* otherwise. A firewall that answers a connection with a refusal of its own looks just like the site's, and the credit should say that it rests on that.

**Not looked at:** what other versions of `curl` print, and what a blocked port 80 looks like on a real company network.
