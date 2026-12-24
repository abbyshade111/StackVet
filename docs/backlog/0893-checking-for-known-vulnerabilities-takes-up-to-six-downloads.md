# Checking for known vulnerabilities takes up to six downloads by hand

**Status:** open

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, StackVet 7). The owner's
word was to fix what the review found in its order; this one is filed, not built, because anything that downloads is a
change to the network fence and is the owner's to decide.

**What happens.** The person downloads a zip for each ecosystem and names the folder on every run. The MCP server
reads none, so an AI coding tool that asks `sv` gets no vulnerability comparison.

**What to do.** Let the owner set a default folder once, which the MCP server also reads. Separately, decide on an `sv
advisories update` the owner types, which would be a new exception in the fence.
