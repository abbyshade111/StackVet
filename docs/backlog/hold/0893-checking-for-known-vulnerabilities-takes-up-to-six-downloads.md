# Checking for known vulnerabilities takes up to six downloads by hand

**Status:** on hold: the owner asking for an `sv advisories update` command; the default folder is built (ADR-179)

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, StackVet 7). The owner's
word was to fix what the review found in its order; this one is filed, not built, because anything that downloads is a
change to the network fence and is the owner's to decide.

**What happens.** The person downloads a zip for each ecosystem and names the folder on every run. The MCP server
reads none, so an AI coding tool that asks `sv` gets no vulnerability comparison.

**What to do.** Let the owner set a default folder once, which the MCP server also reads. Separately, decide on an `sv
advisories update` the owner types, which would be a new exception in the fence.

**The owner's choice, 26 December 2026.** Asked, with a recommendation for each item that waited on a decision, the owner answered "I agree with all of your recommendations." The recommendation here was in two parts. **Yes** to a default folder for the downloaded data, set
once, which the MCP server also reads. **Not decided:** an `sv advisories update` command, which would be a new
exception in the network fence; the recommendation was to add it only if the six downloads by hand are a bother,
and the owner has not said they are. Build the first part; leave the second until the owner asks.

**The owner's choice, 1 January 2027.** Shown every item that waited on a decision, with a recommendation for each, the owner answered "I agree with all". Here: no command now; only if the downloads by hand become a bother.
