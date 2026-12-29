---
id: ARCH-MITCAD-01
title: MitCAD is reached through mitcad-cli
status: accepted
proven_by: [tests/all/open_program.rs]
---

# MitCAD is reached through mitcad-cli

MitCAD installs `mitcad-cli` next to its window program. `mitcad-cli mcp --connect` passes
messages on to the open window. We start it for every run, and stop it afterwards.

- **We first ask which windows are open**, with `--list-instances`. Without that, a closed
  MitCAD gives an error at the first command, and no advice.
- **We look in the folders of the installer**, and otherwise the system looks for
  `mitcad-cli`. Set `CBF_MITCAD_CLI` for another place. CBF uses the same variable.
- **A new design needs a moment** before it takes commands, so we wait until it is `editable`.
- **We give the design no name.** MitCAD can make a file for a design with a name, and refuses
  the same name the second time.

**Limits.** With several windows open, `mitcad-cli` uses the one that was active last. When a
dialog is open in MitCAD, it refuses a new design; the window then shows its reason. When the
user lets AI assistants write in the folder of the open project, MitCAD makes a file there
for every new design.
