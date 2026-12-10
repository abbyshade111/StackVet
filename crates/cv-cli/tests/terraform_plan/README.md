# A real Terraform plan, for `cv check`'s tests (backlog 0736)

`plan/plan.json` is what `terraform show -json` wrote for the configuration in `config/`, with Terraform 1.17.3 and the
AWS provider 6.75.0, on 10 December 2026. It plans two resources, each with a known unsafe setting: a security group
open to SSH from the whole internet, and an ECS task whose container runs as root, privileged. Nothing was applied.

The provider was given placeholder credentials with every lookup switched off, and `terraform plan` sent no request:
its debug log (`TF_LOG=DEBUG`), which names every request the AWS provider sends, named none. To make it again, in a
copy of `config/`:

```
CHECKPOINT_DISABLE=1 AWS_CONFIG_FILE=/dev/null AWS_SHARED_CREDENTIALS_FILE=/dev/null terraform init
CHECKPOINT_DISABLE=1 AWS_CONFIG_FILE=/dev/null AWS_SHARED_CREDENTIALS_FILE=/dev/null terraform plan -refresh=false -out=tfplan
terraform show -json tfplan > plan.json
```

`terraform init` downloads the provider (about 740 MB unpacked) from the Terraform registry; nothing else connects.
