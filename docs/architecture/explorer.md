---
id: ARCH-EXPLORER-01
title: The explorer shows models, not files
status: accepted
proven_by: [src/explorer.rs, tests/all/window.rs]
---

# The explorer shows models, not files

**Problem.** A folder with models also has tests, tools and pictures. In the catalog, every
model file has the same name: `model.py`.

**Choice.** The explorer shows only model files, by their title.

- **A model** is a Python file that imports `cbf` and gives a value to `model`. We only read
  the text. Running every file to find out would be slow, and not safe.
- **Its title** is `title` in the header, as in the catalog. Without that it is the first line
  of the text at the top, and otherwise the file name.
- **A folder with only one model** is not shown, because its title already says enough.
- Folders of Git, Python and build tools are skipped.

The search field looks at the title and the path. The list is made again after saving, and
when the user comes back to the window.
