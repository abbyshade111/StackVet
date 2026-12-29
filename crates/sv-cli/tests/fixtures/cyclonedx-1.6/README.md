# CycloneDX 1.6's own schema, for the tests

The JSON schema CycloneDX publishes for version 1.6, and the two it refers to, so that `crates/sv-cli/tests/crypto_bom.rs` can hold what `sv sbom --crypto` prints to
it without the network (ADR-183).

- **From:** https://github.com/CycloneDX/specification, commit `5f3ee8066491d31ec6a6d02968243d9688d7e49c`, as carried by the Python package `cyclonedx-python-lib`
  7.6.2, whose changes are: the two schemas it refers to are named `spdx.SNAPSHOT.schema.json` and `jsf-0.82.SNAPSHOT.schema.json`, the list of values for `$schema`
  is taken out, and `version` is not required. The files here are that package's, unchanged.
- **License:** Apache License 2.0, copyright OWASP Foundation, as is the package.
- **Used by** the tests only. Nothing here is in `sv`.
