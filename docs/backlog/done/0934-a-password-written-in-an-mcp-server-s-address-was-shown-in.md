# A password written in an MCP server's address was shown in the finding

**Status:** done, 2026-12-26

**Found,** 26 December 2026, while building backlog 0933, by a test: an example app whose MCP settings held an
address with a name and password before the host.

**What happened.** Two findings wrote what they read into their own words, as written:

- `config.mcp-transport-unencrypted` showed the whole address in its description
  (`http://name:password@host/path?key=...`).
- `config.mcp-server-unpinned` showed the package it starts, which may be an address
  (`git+https://name:password@host/...`), in its description; and the credit for servers started at an exact
  version named each package the same way.

A finding's words go into every report file, so the password went with them. This project's rule is that `sv`
never shows a key. The credential scan may well flag the same line, and it masks what it shows; this finding did
not.

**Built,** 26 December 2026, in the pull request for backlog 0933.

- **The plain-HTTP finding names the server only,** `http://host:port`, in its title and its description: no name
  and password, no path, and no query. Its line says where the whole address is.
- **A package named by an address is kept without the name and password before its host,** from the moment it is
  read, so no finding, title, or credit can show them (`crates/sv-check/src/launch.rs`).
- **Checked by breaking it:** with the package kept as written, and with the whole address back in the
  description, the test fails each time
  (`nothing_a_finding_says_shows_a_name_and_password_written_in_an_address`,
  `crates/sv-check/tests/one_fingerprint_each.rs`).
- **Not built:** a key in a package's path or query (`...?token=...`) is still shown as written. The path is the
  package's name, so cutting it would leave nothing to name.
- **Not looked at:** whether another check writes an address it read into its own words. This was found by chance,
  not by a survey.
