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

You do not need to work out which ones your app needs: run `sv audit .` without anything more and it
names the kinds your app uses, with the address of each download. Make a folder called `osv` beside
the app, unpack each download into a folder of its own inside it (for example `osv/PyPI`), and run
`sv audit . --advisories ./osv`, or `sv report . --advisories ./osv` to put the result in the report.
The list grows every day, so download it again before a check you rely on; a copy from last month says
nothing about what was found since. A kind of package with no download here is reported as not assessed.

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
