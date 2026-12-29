# Nothing lists the outside services an app depends on in one place

**Status:** done, 29 December 2026

**Found** 28 December 2026: the owner asked whether `sv` should write other bills of materials, such as one for cryptography or for hardware, and after hearing what each
would take, said to add this one ("the outside services idea I like a lot as well").

**What happens.** V13.1.1 asks that an app's communication needs are documented, the external services it relies on among them. A system security plan asks for much the same in its
section on external services, and NIST SP 800-53 in SA-9. What `sv` knows of them is in several places: `external-apis` in `stackvet.toml`, the addresses in the code, the sites a page of the
running app reaches (`probe.undeclared-outside-service`), the sign-in providers, and the hosted AI models. Nobody is handed one list.

**What to do.** An optional file, listing each outside service once:

- its host name, what it is for where the app says so, and how `sv` knows of it: named by the owner, read in the code, or reached by the running app;
- those the code or the running app reaches that `stackvet.toml` does not name, said plainly, and those it names that nothing was seen to use;
- what is sent to it, only as the owner gives it. `sv` does not guess what data leaves the app;
- a form a program can read (CycloneDX has one for services), and the same list where the OSCAL export can point at it. Decide which form a plan's tools can use before building.

**What it cannot see,** said in the file: an address built while the app runs, one set at the host, and what an outside service passes on to others.

**What it must not do.** Write a secret: an address may hold a password or a key, so only the host name is kept. Nor credit V13.1.1 or V13.2.4 because the list exists: the first asks
for a document somebody keeps, and the second for a limit that is enforced.

**See also** 0999: a new outside service is the kind of change that reopens a security plan.

**Done** 29 December 2026: `sv sbom --services`, as ADR-185 records, in CycloneDX's own form for services. Two things asked for above are not in it, by that record: the sites a running app reached,
which the report of a run compares, and a place in the OSCAL export, which holds assessment results.
