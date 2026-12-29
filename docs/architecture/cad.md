---
id: ARCH-CAD-01
title: Only one folder knows about a CAD program
status: accepted
proven_by: [tests/all/open_program.rs, tests/all/run.rs]
---

# Only one folder knows about a CAD program

**Problem.** SolidCraft and MitCAD are reached in different ways. When that knowledge is
everywhere, a second program means changes everywhere.

**Choice.** `src/cad/` has one folder per program, and each gives the same two things (`Cad`):

- open an empty design;
- run one command of CBF, and return the answer.

The rest of this program only knows the list `Program`. It does not look inside a command or
an answer: those are between CBF and the CAD program.

**The other half is in Python.** CBF asks for a session with other functions for every
program. `src/model/worker.py` has a small class for each. Together they are all that is
needed for a new program.
