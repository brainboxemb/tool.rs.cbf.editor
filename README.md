# CBF Editor

Write [CBF](https://github.com/brainboxemb/lib.py.cad.cbf) models and see them in SolidCraft
or MitCAD. It is one program: Python and CBF are inside it.

![The window: models on the left, the editor, and below it the commands of the last run](docs/images/window.png)

- **[CBF](https://github.com/brainboxemb/lib.py.cad.cbf)** is the Python library that the models
  use, with a guide and short examples.
- **[CBF catalog](https://github.com/brainboxemb/catalog.cad.cbf)** has complete models. You can
  open its `models` folder in this program.

## Use it

1. Open SolidCraft or MitCAD.
2. Start `cbf-editor.exe`, and add the folder with your models.
3. Click a model in the explorer, choose SolidCraft or MitCAD, and press Run (F5).

The model appears in a new tab of the CAD program. Below the editor you see the volume and
size of every solid. When there is a mistake in the model, you see the line; click it to go
there.

- **Your own designs stay as they are.** A run only builds in its own new tab. In SolidCraft,
  a new run replaces the tab of the last one, unless you changed or saved it. In MitCAD every
  run adds a tab, because MitCAD has no command to close one.
- **The button with the numbered list** shows or hides the line numbers.
- **Commands, next to Result, shows what went to the CAD program.** Click a line
  to see the whole command and its answer beside the list. The arrow keys go to the next one.
- **Run uses the text in the editor**, also when it is not saved yet.
- **You can have 5 folders open**, such as your workspace and the catalog. The button beside its name
  removes a folder from the list, and not from your computer.
- **A model can use a shape of another model:** `import star_knob` finds `star_knob.py` beside it, or
  anywhere in the open folder that the model is in. For a model in another folder, see
  [Use models from another folder](#use-models-from-another-folder).
- **A folder can have one model with helpers.** In `star_knob`, the explorer shows only `star_knob.py`. A
  `detailed.py` beside it is a helper: you can import it, and open it with *Open…*. Without a file
  with the name of the folder, you see all models in it.
- **A model is a Python file that uses `cbf` and makes `model`.** The explorer shows its
  title, or the first sentence of its explanation. The
  [modeling guide](https://github.com/brainboxemb/lib.py.cad.cbf/blob/main/docs/guide/modeling.md)
  tells how to write one.

**Get the program.** Download `cbf-editor.exe` from the [newest release](../../releases/latest). Windows
can warn about it, because the program is not signed. For a change that is not released yet, open the newest
green [Windows build](../../actions/workflows/windows.yml) and download `cbf-editor-windows`.
To make a new version yourself, see [Make a new version](#make-a-new-version).

**Does it not find the CAD program?** The message in the window says what to do. In
SolidCraft the control port must be on; for MitCAD, `mitcad-cli` must be installed.
See [SolidCraft](docs/architecture/solidcraft.md) and [MitCAD](docs/architecture/mitcad.md).

## Use models from another folder

You work on `rail_clamp` in your workspace, and it needs a knob of the catalog. Then a file `proj.yml`
beside the model says where the catalog is:

```text
workspace.cad.cbf/models/rail_clamp/rail_clamp.py    says: import star_knob
workspace.cad.cbf/models/rail_clamp/proj.yml
catalog.cad.cbf/models/star_knob/star_knob.py
```

```yaml
import_paths:
  - ../../../catalog.cad.cbf/models
```

- Paths start at `proj.yml`. The folders in them count too, and the first that has the name wins.
- **The button *proj.yml*** opens the file of the model in front, or makes a new one. A new file explains
  itself, and has your other open folders as examples. Remove the `#` of the one that you need.
- It is a text as every other file: change it, save it, and run the model. A mistake shows its line.
- The explorer shows the file below its model.
- A model that uses nothing from elsewhere needs no `proj.yml`.
- A model that you import uses its own `proj.yml`, so you do not repeat its folders.

This is not the list of folders in the explorer. That one is only for what you see, and a model builds
the same whether the catalog is open there or not. [Why it works like this](docs/architecture/project.md).

## Let an AI assistant use it

Everything that you can click, an AI assistant can do too, through MCP. It works in the window
that you have open, so you see what it does, and you can type in the same model.

This is off until you turn it on.

1. Start CBF Editor, and click the gear at the right of the toolbar.
2. Choose *Connect* beside your assistant, and restart the assistant. This works for Claude
   Desktop, Claude Code, Codex, Copilot CLI and VS Code. For another one, turn on *Make CBF Editor
   available*, and copy the text under *Other assistants* to its MCP settings.
3. Keep CBF Editor open, and ask for something, such as "make the plate 5 mm thicker and build it".

Your text is safe: the assistant is refused when it would overwrite what you typed. But a model is
a Python program, and the assistant can run one.

## Develop it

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
  version; that is a step of its own, below.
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

**After the merge** GitHub builds `cbf-editor.exe` and puts it on the [releases page](../../releases), a few
minutes later. [Why it works like this, and what to do when it fails](docs/architecture/release.md).

[MIT license](LICENSE). The icons in the window are from [Phosphor](https://phosphoricons.com), also
with the MIT license.
