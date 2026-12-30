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
2. Start `cbf-editor.exe`, and choose the folder with your models.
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
- **A model can use a shape of another model:** `import star_knob` finds `star_knob.py` beside it, or
  anywhere in the folder that you opened. For models in another place, see
  [A project with more folders](#a-project-with-more-folders).
- **A folder can have one model with helpers.** In `star_knob`, the explorer shows only `star_knob.py`. A
  `detailed.py` beside it is a helper: you can import it, and open it with *Open…*. Without a file
  with the name of the folder, you see all models in it.
- **A model is a Python file that uses `cbf` and makes `model`.** The explorer shows its
  title, or the first sentence of its explanation. The
  [modeling guide](https://github.com/brainboxemb/lib.py.cad.cbf/blob/main/docs/guide/modeling.md)
  tells how to write one.

**Get the program.** Every [Windows build on GitHub](../../actions/workflows/windows.yml) builds it. Open
the newest green one and download `cbf-editor-windows`. Windows can warn about it, because the
program is not signed.

**Does it not find the CAD program?** The message in the window says what to do. In
SolidCraft the control port must be on; for MitCAD, `mitcad-cli` must be installed.
See [SolidCraft](docs/architecture/solidcraft.md) and [MitCAD](docs/architecture/mitcad.md).

## A project with more folders

A folder with models needs nothing else. To use models from another folder too, such as the catalog,
click the button with the folders above the explorer. That makes `proj.yml` in the folder that you
opened. You can also write it yourself:

```yaml
# Your own models. You see them in the explorer, to open and change them.
model_folders:
  - models

# Models that yours only use. You do not see them in the explorer.
import_paths:
  - ../catalog.cad.cbf/models
```

For example, you work on `models/clamp/clamp.py`. That is in the explorer. It needs a knob of the
catalog, so it says `import star_knob`. CBF finds `star_knob.py` with `import_paths`, and the other
models of the catalog do not fill your explorer.

Paths start at the file, and each list has at most 5 folders. When a name is in more folders, the
first one wins: first `model_folders`, then `import_paths`. [Why it works like this](docs/architecture/project.md).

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
- The title of the window shows the version. Raise it in `Cargo.toml` with every change that
  people can notice.
- To use a newer CBF, check out that version in `vendor/cbf` and commit the submodule.
- Do not run `cargo update` without care. RustPython only works with the exact versions of
  the `rustpython-ruff` packages in `Cargo.lock`.

[MIT license](LICENSE). The icons in the window are from [Phosphor](https://phosphoricons.com), also
with the MIT license.
