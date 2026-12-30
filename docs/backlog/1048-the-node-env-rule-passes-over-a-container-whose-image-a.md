# The NODE_ENV rule passes over a container whose image a variable names, with no word

**Status:** claimed by cloud session funny-thompson, 2026-12-30

**Found,** building backlog 1045 on 30 December 2026, by comparing what `cv` said of random tasks in `.tf` files with what it said of the
plans Terraform made of them.

**What happens.** `cv.express-node-env` answers for a container that names `NODE_ENV` or runs the official `node` image. One whose
image comes from a variable (`image: ${IMAGE}` in a compose file, `var.image` in Terraform), or whose environment does, is neither
judged nor named, though the app depends on Express and the container may be the one that runs it. Where another container is
in scope, nothing in the report says that this one was passed over. It is so in every kind of deployment file.

**What to do.** When the app depends on Express, say of a container whose image or environment cannot be read that `NODE_ENV` was not
assessed for it. A container whose image is written out and is another program's (`postgres:16`) stays out, as now.
