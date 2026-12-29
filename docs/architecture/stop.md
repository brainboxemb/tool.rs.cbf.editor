---
id: ARCH-STOP-01
title: Stop always works
status: accepted
proven_by: [tests/all/run.rs]
---

# Stop always works

A run can wait for two things, and Stop must end both.

- **The model is busy.** We end the process with Python.
- **The CAD program is busy.** Every wait looks ten times per second whether the user wants to
  stop, and then closes the connection.

Closing the file or the window also stops the run.

**Limit.** The CAD program itself finishes the command that it is doing. We have no way to end
that.
