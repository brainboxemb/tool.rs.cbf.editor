# Contributing

How to work on CBF Editor, and how to make a new version of it.

## Develop

You need [Rust](https://rustup.rs). CBF is a submodule, so clone with it:

```shell
git clone --recurse-submodules https://github.com/brainboxemb/tool.rs.cbf.editor
cargo run -- vendor/cbf/examples
```

Before a pull request:

```shell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

These tests need no CAD program. To also build models in the real windows, open the programs
and name them. The tests open new designs there and leave some of them open.

```shell
CBF_EDITOR_CAD=solidcraft,mitcad cargo test open_program
```

- [Architecture](docs/architecture.md): the parts, with a page for every choice.
- [Fast builds](docs/architecture/build.md): read this before you change a dependency or a workflow.
- Write what people can notice under *Unreleased* in the [changelog](CHANGELOG.md). Do not change the
  version; that is [a step of its own](#make-a-new-version).
- Do not run `cargo update` without care. RustPython only works with the exact versions of
  the `rustpython-ruff` packages in `Cargo.lock`.

## Make a new version

A new version changes three things:

| What | Where |
| --- | --- |
| Which CBF is inside | the submodule `vendor/cbf`, at a release of CBF such as `v0.2.0`, or at its newest `main` |
| The version of CBF Editor | `version` in `Cargo.toml`, and the same number in `Cargo.lock` |
| What is new | `CHANGELOG.md`: *Unreleased* gets the number and the date, with a new *Unreleased* above it |

**You do not have to change them by hand.** Open
[New version](../../actions/workflows/prepare.yml), press *Run workflow*, and choose what is new and which CBF
goes inside. The run ends with a link to the pull request. On your own computer,
`python tools/release.py prepare feature --cbf release` changes the same files.

**Try it before you merge.** The *Windows* check of the pull request has the program, as
`cbf-editor-windows`. Run a model in SolidCraft and in MitCAD, because GitHub cannot test that.

**After the merge** GitHub builds the program and puts `cbf-editor-windows.zip` on the
[releases page](../../releases), a few minutes later. [Why it works like this, and what to do when it fails](docs/architecture/release.md).
