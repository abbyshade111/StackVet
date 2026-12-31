# An iPhone app's CocoaPods packages are not listed and not named as missing

**Status:** claimed by user-and-rmf, 30 December 2026

**Found** on 30 December 2026, building backlog 0892 (ADR-189), by reading the code. No app was tried.

Many iPhone apps install packages with CocoaPods, which keeps them in `Podfile.lock`. `sv` looks for neither that file nor `Podfile`. The packages are not listed, and nothing says so, so an app that has them beside npm packages that are locked and clean can be told its list is complete, and be credited for
V15.1.2 and V15.2.1. The rule since 8 October (ADR-037) is that a file `sv` cannot read is named.

**Tried** on 30 December 2026 with `sv` 0.4.0, and it is wider than this item's title. An npm app, locked and clean, had one other package file put beside it. With `mix.exs`, `sv audit` names the file and ends with status 2. With each of these 26 it ends with status 0 and says there was nothing it could not compare: `Podfile`, `Cartfile`, `build.sbt`,
`project.clj`, `deps.edn`, `cpanfile`, `renv.lock`, `rebar.config`, `conanfile.txt`, `conanfile.py`, `vcpkg.json`, `shard.yml`, a `.cabal` file, `stack.yaml`, `Project.toml`, `dune-project`, an `.opam` file, `bower.json`, `elm.json`, `gleam.toml`, `build.zig.zon`, a `.nimble` file, `MODULE.bazel`, a `.gemspec`, `ivy.xml`, and
`paket.dependencies`. The build takes them all, and names one only where the file really says what the app installs: a `.gemspec` whose `Gemfile` is locked, for one, is already read.

**Fix.** Find `Podfile`, with `Podfile.lock` beside it, and name them as Elixir's and Deno's are named, so the list is not complete. Carthage's `Cartfile` and `Cartfile.resolved` are the same case. OSV has no list for CocoaPods or Carthage (looked at again on 30 December 2026), so there is nothing to compare them with, and they are named and not read.

**Shown to work when** an npm app that is locked and clean, with a `Podfile` beside it, is credited for neither requirement and the report names the file.
