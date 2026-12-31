# Checking the packages against known vulnerabilities

Whether any package the app uses has a published vulnerability is *not assessed* until you give
StackVet a copy of the list of known ones. It never downloads that list itself: the names of the
packages your app depends on are yours, and a check that quietly sends them somewhere is one you did not
agree to. The list comes from OSV, a free public database, as one zip file per kind of package:

| Kind of package | Download |
|---|---|
| JavaScript (npm) | https://osv-vulnerabilities.storage.googleapis.com/npm/all.zip |
| Python | https://osv-vulnerabilities.storage.googleapis.com/PyPI/all.zip |
| Rust | https://osv-vulnerabilities.storage.googleapis.com/crates.io/all.zip |
| Ruby | https://osv-vulnerabilities.storage.googleapis.com/RubyGems/all.zip |
| PHP | https://osv-vulnerabilities.storage.googleapis.com/Packagist/all.zip |
| Go | https://osv-vulnerabilities.storage.googleapis.com/Go/all.zip |
| Java and Kotlin (Maven and Gradle) | https://osv-vulnerabilities.storage.googleapis.com/Maven/all.zip |
| .NET (NuGet) | https://osv-vulnerabilities.storage.googleapis.com/NuGet/all.zip |
| Dart and Flutter (pub) | https://osv-vulnerabilities.storage.googleapis.com/Pub/all.zip |
| Swift | https://osv-vulnerabilities.storage.googleapis.com/SwiftURL/all.zip |

You do not need to work out which ones your app needs: run `sv audit .` without anything more and it
names the kinds your app uses, with the address of each download. Make a folder called `osv` beside
the app, unpack each download into a folder of its own inside it (for example `osv/PyPI`), and run
`sv audit . --advisories ./osv`, or `sv report . --advisories ./osv` to put the result in the report.
The list grows every day, so download it again before a check you rely on; a copy from last month says
nothing about what was found since. A kind of package with no download here is reported as not assessed.

## Java, Kotlin, .NET, Dart, and Swift

StackVet compares these too, in the repository and in no release yet. What it can say depends on the files your project keeps:

| Your project | What StackVet reads | When there is none |
|---|---|---|
| Java or Kotlin with Gradle | `gradle.lockfile` | Turn on dependency locking in the build, then run `./gradlew dependencies --write-locks` |
| Java with Maven | The versions written in `pom.xml` | Maven has no lockfile |
| .NET | `packages.lock.json`, or `packages.config` | `dotnet restore --use-lock-file` |
| Dart or Flutter | `pubspec.lock` | `dart pub get`, or `flutter pub get` |
| Swift | `Package.resolved`, the one Xcode keeps inside a project included | `swift package resolve`, or build once in Xcode |

- **With no lockfile, a version written in a Java or .NET build file is still compared.** An old one is a finding. A clean result is not counted,
  because the packages those packages bring in are not in the list.
- **For Dart and Swift, finding nothing is never counted.** The public list holds very few records about them: 14 for Dart and 68 for Swift on
  30 December 2026, where Java had 7,485. The report says how many yours held. In a pipeline, `sv audit` ends with status 2, not 0, for such an app,
  even when nothing was found.
- **What the app runs on is not looked at:** the Java runtime, .NET and ASP.NET Core themselves, the Dart and Flutter kits, and what comes with a
  phone. Keep those up to date by their own notices.

## Packages StackVet does not compare

StackVet names the package files of these too, and compares nothing in them: Elixir, Deno, CocoaPods, Carthage, Scala, Clojure, Perl, R, Erlang, C and C++ (Conan and vcpkg), Crystal, Haskell, Julia, OCaml, Bower, Elm, Gleam, Zig, Nim, Bazel, Ruby gemspecs no lockfile covers, Ivy, and Paket.
With one of them in your app, the list of packages is not whole. A clean result is not counted, `sv audit` ends with status 2, and the report says which file it was. Look those packages up another way.

If the file is a sample's or a tool's and not your app's, name its folder in `stackvet.toml`, under `not-the-app`. The bill of materials then leaves it out and can be whole. `sv audit` still ends with status 2: naming a folder never hides what is in it.

A package manager that is not in this list, or in the ones above, is not seen at all.

## A package that is malicious

The same list records packages that somebody published to do harm, often under a name close to a well-known one, or one an AI coding
tool made up, and versions of a real package put out by somebody who had got into its owner's account. A package your app uses
that is recorded as one is said first, as critical, and no time frame of yours applies to it. Take it out, and then treat every
computer that installed it as reached: a package can run code of its own the moment it is installed.

This part of StackVet knows only what is in the list. A malicious package that nobody has recorded yet is not found by it, and neither is a
package that does not exist.

## A package whose name is one letter off

This needs no downloaded data. `sv check` and `sv report` compare the names your app asks npm and PyPI for with a list of the best-known packages, which comes with `sv`. When a name is one letter from
a well-known one, as `loadsh` is from `lodash`, `sv` asks whether it is the one you meant. Many such packages are honest, so it is a question, and it counts for or against nothing. When `sv` asks
nothing, that does not show that your packages are the right ones: a made-up name that resembles nothing well known is not seen, and neither are the packages of other languages.

## Naming the folder once

You can keep one folder for all your apps and name it once, so that `sv audit`, `sv report`, `sv bundle`, and StackVet's tools
in your AI coding tool all use it without being told. Keep it outside your apps, for example a folder called `osv` in your home
folder. Then write its whole path as the first line of a file called `advisory-folder`, in the folder where StackVet keeps your
keys. On a Mac or Linux:

```bash
mkdir -p ~/.config/stackvet && echo "$HOME/osv" > ~/.config/stackvet/advisory-folder
```

On Windows, in PowerShell:

```powershell
New-Item -ItemType Directory -Force "$HOME\.config\stackvet"; Set-Content -Encoding utf8 "$HOME\.config\stackvet\advisory-folder" "$HOME\osv"
```

Two things are different about a folder named this way, because nobody looks at it before each check:

- **It has to be recent.** When the newest record about a kind of package your app uses was published more than 30 days ago, what
  the data finds is still reported, and nothing is counted as checked. The report says so, with what to download again.
- **It has to be outside the app being checked.** The tool that writes your app can write any file in there, a made-up list of
  vulnerabilities included.

`--advisories` still names a folder for one run, and comes first. So does the setting `SV_ADVISORY_DIR`, for a pipeline, which
the two rules above hold for as well. StackVet run in Docker cannot see your home folder, so this is for StackVet installed on
your computer.

## For a program to read

For a program to read, such as a pipeline that checks each of a repository's lockfiles and keeps track of
what it finds from one run to the next, add `--out` and a folder: `sv audit . --advisories ./osv --out
./audit` also writes `audit/audit.json`. It holds the same findings as `report.json` would, each with the
fingerprint that names it from run to run, and an entry saying which database was used, how many records
it held, its newest record, and whether the comparison covered the whole app. With no database, the file
says nothing was compared, rather than holding an empty list that looks clean. What `sv audit` prints, and
the status it ends with, are the same with `--out` as without it.

### What each finding says about its package

In `report.json` and `audit.json` alike, a finding about a known vulnerability has a `vulnerability` block, so a program need not
read the sentences. This lists those that are past their due date, and first any that has none:

```bash
jq '[.findings[].vulnerability | select(. != null and .overdue != false)] | sort_by(.due)' report.json
```

| Field | What it says |
|---|---|
| `advisory`, `also_named` | The advisory, and the vulnerability's other names, its CVE number among them when it has one |
| `package`, `ecosystem`, `version` | The package, what kind it is, and the version found |
| `installed` | `true` when a lockfile says that version is installed; `false` when it is only what the app asks for |
| `malicious` | `true` when the package is recorded as made to do harm, or as bringing in one that is. It is taken out, not fixed in time |
| `fixed_in` | The versions that fix it, nearest first |
| `published`, `days_allowed`, `due` | The day the advisory was published, the days you allow (`fix-within-days` in `stackvet.toml`), and the last of them |
| `overdue` | Whether that day had passed when `sv` ran |
| `no_due_date` | Why there is no due date, when there is none. `due` and `overdue` are then left out |
| `rated` | `false` when the advisory has no rating StackVet can read: the seriousness shown is a placeholder, and the shortest of your time frames applies |

Five things to know before a program acts on it, for example to fill in a plan of action and milestones (POA&M):

- **An empty `fixed_in` does not mean there is no fix.** It means the advisory names none that StackVet can use. Do not record it as
  "no fix available" without looking.
- **A version is in `fixed_in` only when no record of that vulnerability still calls it affected.** A different vulnerability may
  still affect it. Run the check again after upgrading.
- **No due date is not "on time".** A finding with `no_due_date` counts as past due, as it does everywhere in the report. Asking only
  for `overdue` being `true` misses it, and it may be the most serious one: that is what happens to a critical vulnerability when
  `fix-within-days` says nothing for critical.
- **The days are counted from publication,** not from the day you found it. If your plan counts from the day of discovery, use
  `days_allowed` with your own date. A file kept for later gets old, so compare `due` with today rather than trusting `overdue`.
- **A risk you accepted is still listed.** It is still a vulnerability, so it stays in `findings`; `set_aside` in `report.json` says
  which were accepted, by whom, and why.
