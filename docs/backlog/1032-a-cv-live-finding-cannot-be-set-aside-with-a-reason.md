# A cv live finding cannot be set aside with a reason

**Status:** claimed by user-and-rmf, 30 December 2026

**Found,** while building backlog 0903, 29 December 2026, by the cloud session funny-thompson.

**What happens.** A finding of `cv check`'s can be set aside in `stackvet.toml`'s `[[finding-review]]`, with a reason and an
end date. One of `cv live`'s cannot, and its pages do not say it can: a zone or a repository set a certain way on purpose
is a finding each week.

**What to do.** Decide first what names such a finding. It is about an account's setting and not a file in the folder, so
the entry's `file` would hold the provider's name for the setting, and nothing but the end date would end the entry. The
entry has to name the repository or the zone too, so that one account's answer never covers another's. `cv live` reads a
folder only with `--app`, so without it there is no `stackvet.toml` to read, and the report should say so.
