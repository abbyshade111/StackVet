# cv reads no systemd service: one with no User= runs as root

**Status:** claimed by cloud session funny-thompson, 2026-12-30

**Found,** building backlog 1036 on 30 December 2026. `cv` names a systemd service as a file it has no reader for.

**What it could judge.** systemd's own manual (`systemd.exec`, version 255) says that a system service with no `User=` runs as root. That is
what `cv.container-root` asks of a container, so the same rule could ask it of a service: a finding for `User=root`, `User=0`, or none, and
credit in part for another. `DynamicUser=yes` gives it a user of its own. A command that starts with `+` runs as root all the same.

**What makes it wrong if not looked at.** A drop-in (`shop.service.d/user.conf`) can set `User=` beside the file, and so can the
computer it runs on. A unit in a folder of user services runs as that user. A template unit (`shop@.service`) can name its user from what it is
started with (`%i`).
