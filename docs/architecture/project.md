---
id: ARCH-PROJECT-01
title: A model says where it finds the models that it uses
status: accepted
proven_by: [src/project.rs, tests/all/assistant.rs, tests/all/window.rs]
---

# A model says where it finds the models that it uses

**Problem.** A model in the workspace imports `star_knob`, and that is in the catalog, which is
another folder. It must build in the same way on every computer, and also without this program.

**Choice.** Two lists, for two different questions:

| | Folders in the explorer | `import_paths` in `proj.yml` |
| --- | --- | --- |
| Question | Which models do I want to see and open? | Where does this model find what it imports? |
| Belongs to | the user, on this computer | one model, and it is in Git with that model |
| Is in | the settings of this program | a file beside the model |
| Example | the workspace and the catalog | `../../../catalog.cad.cbf/models` |

- **What is open does not count for an import.** Otherwise a model builds here, and not for somebody who
  has other folders open. Only models in the same open folder find each other without `proj.yml`, so
  that a simple folder needs no file at all.
- **CBF reads `proj.yml`**, not this program. So a model also works in the checks of the catalog.
  [How CBF looks for a file](https://github.com/brainboxemb/lib.py.cad.cbf/blob/main/docs/architecture/importing.md).
- **It is a text in the editor**, as a model. There is no form for it: a list of folders is as easy to
  type, and a form must keep the comments and the order of somebody else. An assistant writes it with
  `write_model`.
- **`open_project` opens it, or makes a new one.** That one is saved at once, because it changes nothing:
  all folders in it are comments. The examples are the other open folders, since counting `..` by hand
  goes wrong easily.
- **A mistake is found by a run**, and not while typing, as in a model. The result then leads to the line
  in `proj.yml`. A second reader here could disagree with CBF.
- **At most 5 folders in the explorer.** We look through all of them again and again. The list in
  `proj.yml` has no limit.

**Different from CBPF.** The file and `import_paths` are the same. `entry` and `targets` are gone, because
the model has the [name of its folder](explorer.md) and not `model.py`. `'.'` and `schema` are gone too:
beside the model always counts, and there is only one form.
