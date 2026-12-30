# cv gives no outside tool a CloudFormation template, though Checkov and Trivy read them

**Status:** open

**Found,** building backlog 1036 on 30 December 2026. Checkov and Trivy both read CloudFormation. `cv` gives them none, and each tool's line in
the report says so.

**What to do.** With the real tools at the versions `data/cv-adapters.json` names, find out whether each takes a template by name, what each says of
one it cannot read, whether it needs the network, and what it does with `!Ref` and a parameter's default, which `cv` calls not known. Then hand
them over, and map what they find to requirements only after reading each one's text. Backlog 1043 asks the same for `.tf` files, and the two can be measured together.
