---
id: ARCH-SOLIDCRAFT-01
title: SolidCraft is reached through its control port
status: accepted
proven_by: [tests/all/open_program.rs]
---

# SolidCraft is reached through its control port

SolidCraft listens on a port of this computer, unless the user turns that off. It writes the
port in `current.port` and a secret in `<port>.token`. We read both files, and send one line
of JSON for every command. This is described in `docs/control-protocol.md` of SolidCraft.

- **Every command names the design.** So the user can look at another tab during a run.
- **We connect again for every run.** Then it does not matter whether SolidCraft was closed
  and opened in between, and the window does not have to show a connection.
- **No time limit.** A large model can take long. The user decides, with Stop.

`SOLIDCRAFT_CONTROL_DIR` gives another folder for these files, for us and for SolidCraft.

**Limit.** With several windows open, we use the one that was opened last.
