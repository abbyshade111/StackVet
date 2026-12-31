# An iPhone app's CocoaPods packages are not listed and not named as missing

**Status:** open

**Found** on 30 December 2026, building backlog 0892 (ADR-189), by reading the code. No app was tried.

Many iPhone apps install packages with CocoaPods, which keeps them in `Podfile.lock`. `sv` looks for neither that file nor `Podfile`. The packages are not listed, and nothing says so, so an app that has them beside npm packages that are locked and clean can be told its list is complete, and be credited for
V15.1.2 and V15.2.1. The rule since 8 October (ADR-037) is that a file `sv` cannot read is named.

**Fix.** Find `Podfile`, with `Podfile.lock` beside it, and name them as Elixir's and Deno's are named, so the list is not complete. Carthage's `Cartfile` and `Cartfile.resolved` are the same case. OSV had no list for CocoaPods among those `sv` compares, so look again before deciding whether to read the lockfile.

**Shown to work when** an npm app that is locked and clean, with a `Podfile` beside it, is credited for neither requirement and the report names the file.
