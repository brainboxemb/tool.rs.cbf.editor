---
id: ARCH-BUILD-01
title: Libraries are compiled once
status: accepted
proven_by: [.github/workflows/check.yml, .github/workflows/windows.yml]
---

# Libraries are compiled once

**Problem.** Python and the window are large libraries. Compiling them takes minutes, while a
change in our own code needs seconds. So everything here is about not compiling them again.

**Choices.**

- **GitHub keeps the compiled libraries**, with the Rust Cache action. `main` fills this store,
  and every pull request can use it. Only a change in `Cargo.toml`, `Cargo.lock`, `.cargo` or
  the version of Rust compiles them again.
- **The tests and the program use the same features of every library.** Otherwise Cargo builds
  the library twice. That is why `eframe` has `accesskit` here. Check it after a change of the
  dependencies: these two lists may only differ in added lines.

  ```shell
  cargo tree --prefix none -f '{p} [{f}]' -e normal,build
  cargo tree --prefix none -f '{p} [{f}]' -e normal,build,dev
  ```

- **All tests in `tests` are one program.** Each program needs its own copy of Python.
- **Libraries are a bit optimized while developing** (`opt-level = 1`) and have no debug
  information. Our own code is not optimized, so it compiles fast.
- **Windows builds once, as a release.** The tests start the same file that people download.
  A change in the documentation does not build it at all.

**No Docker image.** CBPF Remote had one, with the compiled libraries inside. It only worked
for some checks on Linux; Windows takes longest and could not use it. It also needed its own
workflow and a new version after every change of a dependency. Here the Linux check takes
less than a minute with the store of GitHub alone.

**What we test.** The tests check what this program adds: a design of its own, the line of a
mistake, stop, files that are not lost. Whether a shape is right is tested in CBF. So a test
uses one box, also in the real window of a CAD program.
