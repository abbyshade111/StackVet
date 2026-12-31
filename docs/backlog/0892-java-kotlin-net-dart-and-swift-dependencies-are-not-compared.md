# Java, Kotlin, .NET, Dart, and Swift dependencies are not compared with known vulnerabilities

**Status:** claimed by user-and-rmf, 30 December 2026

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, StackVet 6). The owner's
word was to fix what the review found in its order; this one is filed, not built, because each ecosystem wants its
lock file read and its version ordering right.

**What happens.** `advisories.rs` knows six ecosystems. An app in one of the others gets a bill of materials and no
comparison, and the report says so in a line a person may not read.

**What to do.** Add Maven, NuGet, Pub, and SwiftPM to the map, each with its own version ordering and tests against
real advisories. Medium.
