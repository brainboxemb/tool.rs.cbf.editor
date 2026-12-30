---
id: ARCH-PROCESS-01
title: A model runs in a process of its own
status: accepted
proven_by: [tests/all/run.rs]
---

# A model runs in a process of its own

**Problem.** A model file is a program. It can take long, never end, or stop Python
completely. The window must keep working, and must be able to end it.

**Choice.** This program starts itself a second time with `--run-model`. That process runs
Python with CBF, and nothing else. The two exchange one line of JSON at a time;
`src/model/worker.py` describes the lines.

- The process never talks to the CAD program itself. It asks the window program, which has
  the connection. So the secret of SolidCraft stays out of the model.
- CBF describes every command after its answer (`on_message`), and the process passes that on.
  So CBF decides what builds and what only asks, and we know nothing of the commands.
- What a model prints goes another way (stderr), and is shown under the result.
- The same process can [list the files of a model](project-files.md). Then it runs nothing.
- Every run starts with a fresh Python, so nothing of an earlier run is left.

**This is no protection.** A model can do everything that the user can do, such as remove
files. Only run models that you trust. That is also true for a model that
an AI assistant wrote.
