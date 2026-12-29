# Lists of what is in the app, for a program or an assessor

People who approve software often ask for a list of what is in it. Such a list is called a bill of materials. `sv sbom` prints them in CycloneDX, a common form that other
programs read. Each is printed to the screen, so send it to a file to keep it.

| The list | How to make it | What it is called |
|---|---|---|
| The packages the app installs, with their versions | `sv sbom . > sbom.cdx.json` | A software bill of materials (SBOM) |
| The cryptography its code uses | `sv sbom . --crypto > cbom.cdx.json` | A cryptography bill of materials (CBOM) |
| The AI models it uses | `sv sbom . --models > aibom.cdx.json` | An AI bill of materials (AI BOM) |

`sv report` writes the first one beside every report. The others are made only when you ask for them. None of them starts the app or uses the network.

## The cryptography list

**What it is for.** Some rules ask an organization to know where it uses cryptography, and to plan a move away from the kinds a large quantum computer could break. US federal
agencies are asked for this. ASVS asks for a list like it too, in V11.1.2 and V11.1.4. This is a list to start from.

**What is in it:**

- **Each algorithm the code names,** such as `AES-256-GCM` or `RSA-2048`, with every file and line where it is used.
- **Each use `sv` could not name.** Code can say "encrypt this" and leave the choice of algorithm to a setting. The list says where that is, and does not guess.
- **Key files and secret settings, by name only.** `sv` does not open the files or look for the settings' values. No key is in the list.
- **The cryptography packages the app uses,** with their versions.
- **Which library each use is from,** when the code and the app's list of packages show it. That can be a package, or what comes with the language, such as Node's own `crypto`.
- **When it was made, and from which commit,** when the app is kept in git. If something was changed and not committed, the list says so. Make a new list when the code changes.

**What a quantum computer would break** is marked, from NIST's own document on the subject, NIST IR 8547. A marked algorithm still works today. NIST calls it deprecated after 2030
and disallowed after 2035. An algorithm with no mark is one NIST's tables do not settle, which does not mean it is safe.

**What it cannot tell you.** The list never says it is complete, because `sv` cannot know that. It never sees:

- keys kept in a cloud provider's key service, or in your hosting settings;
- how connections are encrypted, when your host sets that up;
- cryptography inside the packages the app uses;
- an algorithm chosen by a setting, or by a package's default.

When `sv` knows of something missing, such as a file it could not read or a language it does not read for this, the list says so and is marked `incomplete`. Otherwise it is marked
`unknown`. It can also list something by mistake, when code is quoted in text. Test code is left out, and the list says how much.

**What to do with it.** Read it through, and ask your AI coding tool about each use that has no name. Add what `sv` cannot see. Then write down what each key protects, where it is
kept, and who else has it, which only you know.

**Having the list meets no requirement by itself.** It changes nothing in your report, even when it is kept in the app's folder.

## The AI models list

**What it is for.** People who approve software may ask which AI models are in it, what each was trained on, and under what license. AISVS asks whoever publishes a model for a list like this, in
C6.2.1.

**What is in it:**

- **Each model the code asks for by name,** such as `gpt-4o`, with every file and line.
- **Each model it downloads,** and whether it is pinned to one version. One that is not can change without you knowing.
- **Each model file in the folder,** with its checksum. `sv` does not load it.
- **Each place that uses a model without naming it,** because a setting or a library chooses.
- **What is not known of each model:** its license, what it was trained on, and where that data came from.

**What you can add.** Those last three are not in an app's code. If you know them, put them in `stackvet.toml`, once for each model:

```toml
[[model]]
name = "org/name"                 # as the code has it, or a model file's path
license = "Apache-2.0"
datasets = ["the name of a dataset"]
data-origin = "where that data came from"
```

The list then shows them "as stackvet.toml gives it, not checked". Leave out what you do not know. If your AI coding tool filled them in, check them on the model's own page first: such a
tool can make up a license that sounds right.

**What it cannot tell you.** It never sees a model chosen by a setting at your host, or which model a service really answers with. Like the cryptography list, it never says it is complete, and
having it meets no requirement by itself.

## Reading the cryptography list in a pipeline

To list the algorithms marked as breakable by a quantum computer, each with how many places use it:

```bash
sv sbom . --crypto 2>/dev/null | jq -r '.components[] | select(.cryptoProperties.algorithmProperties.nistQuantumSecurityLevel == 0) | "\(.name): \(.evidence.occurrences | length)"'
```

To list which library offers which algorithms:

```bash
sv sbom . --crypto 2>/dev/null | jq -r '.dependencies[] | "\(.ref): \(.provides | map(sub("crypto:algorithm:"; "")) | join(", "))"'
```

**This does not say a library is validated,** as FIPS 140 has it. Look that up by the library's exact version and build.

Do not make a pipeline pass because the first of these prints nothing. Look first at what the list says is missing:

```bash
sv sbom . --crypto 2>/dev/null | jq -r '.metadata.properties[] | select(.name == "stackvet:missing") | .value'
```
