---
id: ARCH-PROJECT-FILES-01
title: The files of a model are visible before a run
status: accepted
proven_by: [src/listing.rs, tests/all/window.rs, tests/all/assistant.rs]
---

# The files of a model are visible before a run

**Problem.** The explorer shows only models. A model such as the HUB75 center coupler is made of five
files in two folders, and there was no way to see that or to open one of the others.

**Choice.** *Project files*, below the explorer, is a tree with the model of the file in front, what it
imports, and what those files import.

- **CBF makes the list**, with `list_files`. It reads the text and runs nothing, so the tree is there before
  a run, and also when an import is wrong. It finds a file with the same code as a run. A second reader
  here could disagree with CBF.
- **It runs in a process of its own**, as a model does, but the CAD program is not needed.
  `src/model/worker.py` describes the messages.
- **A file is below every file that uses it**, so it can be there more than once. The second time it is closed.
- **A mistake is red.** An import that finds nothing goes to its line, and the reason is behind the mouse.
- **The tree stays when you open a file in it.** A click in the explorer always shows the files of that model.
- **We look again** when an import in the editor changes, after saving, and when the user comes back to the
  window. The old tree stays until the new one is ready. Typing a size starts nothing.
- **An assistant has the same list**, with `list_files`.

**Limits.** A new model has a tree after it is saved. Files beside the model that it does not use are not in
the tree; *Open…* finds them.
