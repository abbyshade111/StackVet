# The MCP server and the GitHub Action run no outside tools

**Status:** done, 2026-12-29

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, StackVet 10). The owner's
word was to fix what the review found in its order; this one is filed, not built, because it needs a container image
published, which is the owner's.

**What happens.** Twenty-seven requirements are reached only when an outside tool is installed. The person `sv` is for
will not install five tools, so those stay not assessed.

**What to do.** An image with the measured version of each tool that the Action and the MCP server use when the person
opts in.

**Built,** 29 December 2026: `sv mcp --tools`, Semgrep's rules from a folder the person downloaded (`SV_SEMGREP_RULES`), and
the recipe for an image with Semgrep and Bandit (`tools-image/`), under ADR-182. Those two tools reach 24 of the requirements only a
tool reaches (31 by then); the other 7 need CodeQL. Publishing the image and the Action's option are backlog 1015.
