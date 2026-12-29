# The MCP server and the GitHub Action run no outside tools

**Status:** claimed by cloud session funny-thompson, 2026-12-28

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, StackVet 10). The owner's
word was to fix what the review found in its order; this one is filed, not built, because it needs a container image
published, which is the owner's.

**What happens.** Twenty-seven requirements are reached only when an outside tool is installed. The person `sv` is for
will not install five tools, so those stay not assessed.

**What to do.** An image with the measured version of each tool that the Action and the MCP server use when the person
opts in.
