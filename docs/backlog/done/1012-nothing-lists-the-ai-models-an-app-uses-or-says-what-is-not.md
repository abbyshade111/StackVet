# Nothing lists the AI models an app uses, or says what is not known of them

**Status:** done, 28 December 2026

**Found** 28 December 2026: the owner asked whether `sv` should write other bills of materials, such as one for cryptography or for hardware, and after hearing what each
would take, said to add this one ("I agree, yes please").

**Order,** by the owner's word of 28 December 2026: after 1011.

**What happens.** AISVS C6.2.1 asks that every model artifact publishes a machine-readable AI bill of materials listing its datasets, weights, licenses, and where the data came
from; C6.2.2 that it is signed; and C6.2.3 that a build fails when something in it is missing. `sv` has no check for any of the three. It does read parts of it: model files in the
folder (`crates/sv-check/src/model_files.rs`), and models downloaded by name (`ast.model-download-not-pinned`).

**What to do.** An optional file, in CycloneDX's form for models (an AI bill of materials, or AI BOM), for an app that uses AI:

- each model `sv` can name: a hosted one the code calls, one downloaded by name and at which version, and a model file in the folder, with its checksum;
- for each, the datasets, the license, and where the data came from, only as the owner gives them, marked as the owner's word. What nobody gave is listed as not known;
- in the file itself, what `sv` cannot see: a model chosen by a setting at the host, or by the service the app calls.

**Settle first.** C6.2.1 is about whoever publishes a model. For an app that only calls one, the file is still useful to its owner, but the requirement may not apply: keep to what
`data/knowledge/applicability.json` and the app's answers say. Where the owner writes what they know needs a place in `stackvet.toml`, which is a decision for the record.

**What it must not do.** Credit C6.2.1 for a file with parts not known, or C6.2.2 because `sv` seals its own files: the requirement asks for the model's bill of materials to be signed
before it is deployed.

**Done** 28 December 2026: `sv sbom --models`, as ADR-184 records. The facts are "as stackvet.toml gives it, not checked", and not "the owner's word", since an AI coding tool usually writes that
file (ADR-022).
