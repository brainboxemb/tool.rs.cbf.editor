---
id: ARCH-PROJECT-01
title: A project is a folder, with a file when it needs more
status: accepted
proven_by: [src/project.rs, tests/all/assistant.rs, tests/all/window.rs]
---

# A project is a folder, with a file when it needs more

**Problem.** A model in the workspace imports `star_knob`, and that is in the catalog, which is
another folder. Two things are different here: which models you want to see and open, and where a
model may import from.

**Choice.** A folder works without any file: the explorer shows all its models, and they can import
each other. For more, there is `proj.yml` in the folder that you open:

```yaml
model_folders:
  - models
import_paths:
  - ../catalog.cad.cbf/models
```

| | `model_folders` | `import_paths` |
| --- | --- | --- |
| What is it | what you work on | what your models only use |
| In the explorer | yes | no, or a large catalog would hide your own few models |
| `import` finds it | yes | yes, after `model_folders` |
| Example | `models/clamp/clamp.py`, which you are drawing | `star_knob.py` of the catalog, because the clamp says `import star_knob` |

- **Without `model_folders`**, this is the whole folder. Without `import_paths`, there is nothing more.
- **The order counts.** CBF looks beside the model, then in `model_folders`, then in `import_paths`. The first
  folder that has the name wins, so a new version in the workspace goes before the old one in the
  catalog. [How CBF looks for a file](https://github.com/brainboxemb/lib.py.cad.cbf/blob/main/docs/architecture/importing.md).
- **Paths start at the file**, so it can be in Git and works on every computer that has the same
  folders side by side.
- **At most 5 folders in a list.** Every run looks through all of them.
- **A mistake in the file stops a run**, and the explorer shows it. Going on without the file could
  build another model than you expect. A folder that is not there is only shown, because most models
  do not need it.

The window and an assistant change it with the same command, `set_project`. That keeps the comments
in the file. Only a folder that you move in its list loses the comment beside it.

**Different from CBPF.** The name of the file and `import_paths` are the same. But there, every model had
its own `proj.yml`, with `entry` or a list of `targets`. Here one file is for a whole folder:

- `entry` and `targets` are gone. The explorer finds the models, and their titles are in the models.
- `'.'` in `import_paths` is gone. CBF always looks beside the model.
- One folder, such as `../catalog.cad.cbf/models`, is enough for all models in it.
- `schema` is gone. There is only one form.
