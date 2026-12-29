---
id: ARCH-DESIGN-01
title: Every run gets a design of its own
status: accepted
proven_by: [tests/all/open_program.rs, tests/all/run.rs]
---

# Every run gets a design of its own

**Problem.** The CAD program is open because the user works in it. A model must never change
that work.

**Choice.** Every run opens a new, empty design in a tab of its own, and all commands go to
that design.

- The design opens with the first command. CBF first translates the whole model, so a model
  with a mistake opens nothing.
- CBF refuses a design that is not new. So even a mistake here cannot damage other work.
- After a problem in the CAD program, the half-built design stays open. It often shows what
  is wrong. The window says that it is not complete.

- A new run closes the design of the last run of the same model, after the new one is ready.
  People run a model many times while they write, and SolidCraft allows 32 open designs.
- We only close a design that is still exactly as we made it. When the user changed or saved
  it, it stays open.

**Limit.** This only works in SolidCraft. MitCAD has no command to close a design, so there
every run adds a tab.
