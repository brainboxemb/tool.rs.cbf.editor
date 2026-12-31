---
id: ARCH-EXPLORER-01
title: The explorer shows models, not files
status: accepted
proven_by: [src/explorer.rs, tests/all/window.rs]
---

# The explorer shows models, not files

**Problem.** A folder with models also has tests, tools and pictures. A file name such as
`mft_top.py` says less than a title.

**Choice.** The explorer shows only model files, by their title.

- **A model** is a Python file that names its shape `model`, as `model = ...` or
  `with Component("Table") as model:`, and that imports `cbf`, has the name of its
  folder, or has a `proj.yml` beside it. The last two are for a variant such as
  `model = EdgeCoupler(tube="rail")`, which imports only the file with the shape. We only read
  the text. Running every file to find out would be slow, and not safe.
- **Its title** is `title` in the header, as in the catalog. Without that it is the first line
  of the text at the top, and otherwise the file name.
- **A model has the name of its folder**, as `star_knob/star_knob.py` in the catalog. Then the other
  files in that folder are helpers, and the explorer leaves them out. In CBPF every model was called
  `model.py`, and all tabs had the same name. A folder without such a file shows all its models, and
  so does the folder that you open, so a loose `try.py` stays there.
- **`proj.yml` is a button behind its model**, because [it belongs to it](project.md). The other files of a model are in
  [the project files](project-files.md) below the explorer.
- **A folder with only one model** is not shown, because its title already says enough.
- Folders of Git, Python and build tools are skipped.

At most 5 folders can be open, each with its own place in the tree. When two have the same name, such
as `models`, the folder above it is shown too. A folder that is not there stays in the list, because it
can be on another computer that is off.

The search field looks at the title and the path. The list is made again after saving, and
when the user comes back to the window.
