# cv reads no inline or JSON patch of a Kustomize overlay

**Status:** claimed by cloud session funny-thompson, 2026-12-31

**Found,** building backlog 0905 on 30 December 2026.

**What happens.** A patch written inside a `kustomization.yaml`, and one in JSON patch form, can turn on `hostNetwork` or
`privileged`. `cv` says that the overlay's patches were not applied, and reports nothing the patch writes out. A patch that is
a file of its own in a manifest's form is read, and an unsafe setting in it is a finding.

**What to do.** Read an inline patch in a manifest's form as the file kind is read, with its lines in the
`kustomization.yaml`. For a JSON patch, read an `add` or a `replace` whose path ends in a setting a rule knows.
