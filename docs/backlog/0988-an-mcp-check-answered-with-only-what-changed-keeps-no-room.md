# An MCP check answered with only what changed keeps no room for the list of the app's text

**Status:** claimed by cloud session funny-thompson, 2026-12-29

**Found,** by reading, in the fourteenth weekly review of the decision records (0981), 28 December 2026. Not reproduced by running.

ADR-030 (25 December 2026) says every answer still fits 40,000 bytes with the list of where the app's text is in it. The
answer that gives only what changed since the last check (`crates/sv-cli/src/mcp/tools.rs`, `structured_since`) is
measured against `ANSWER_BUDGET` without `APP_TEXT_ROOM`, and the list is added afterwards, so one just under the
budget may go over it by the list's size. Take `APP_TEXT_ROOM` off there too, with a test.
