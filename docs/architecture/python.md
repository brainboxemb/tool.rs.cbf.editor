---
id: ARCH-PYTHON-01
title: Python and CBF are inside the program
status: accepted
proven_by: [tests/all/run.rs]
---

# Python and CBF are inside the program

**Problem.** Installing Python and the right version of CBF is a lot of work on Windows, and
another Python on the computer can get in the way.

**Choice.** The program contains RustPython, its standard library, and the files of CBF.

- `vendor/cbf` is a Git submodule: one fixed commit of CBF. `build.rs` puts its files in the
  program. To use a newer CBF, move the submodule and run all tests, also with the real CAD
  programs.
- The title of the window, the settings and `get_status` show the day and the commit of this CBF.
- A newer CBF is a small change: Cargo only compiles our own code again, and none of the libraries.
- Python ignores all settings and packages on the computer of the user.
- CBF compares file names to know which code is its own. So its files get names in a folder
  that does not exist, `/cbf-editor`.

**Other models.** A model can import another one by its file name. CBF looks beside the model, and then
in the folders of the [`proj.yml`](project.md) beside it, and in the open folder that has the model.
[How CBF does this](https://github.com/brainboxemb/lib.py.cad.cbf/blob/main/docs/architecture/importing.md).

**Limits.** A model can use CBF, the standard library and other models, and no other packages. RustPython is
slower than the usual Python. For a model that does not matter: starting takes less than a
second, and the CAD program does the work.

**Versions.** `Cargo.lock` keeps the packages of RustPython (`rustpython-ruff_*`) at the
versions that it was made with. Newer ones do not compile, so do not run `cargo update`
without looking at those.
