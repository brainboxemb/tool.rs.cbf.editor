# Architecture

CBF Remote is a window to write CBF models and build them in a CAD program that is open.

```text
window ── the editor, the explorer and the result
  │
  ├── document    the open files, and what is not saved yet
  ├── explorer    finds the models in a folder
  └── model       runs a model
        │
        ├── worker    a second process: Python, with CBF inside
        └── cad       the open SolidCraft or MitCAD
```

CBF decides what a model means and which commands a CAD program gets. This program only
passes them on. CBF does not know that this program exists.

| Page | About |
| --- | --- |
| [One module per CAD program](architecture/cad.md) | what is special for SolidCraft or MitCAD, and what is not |
| [A design of its own](architecture/design.md) | never change what the user is working on |
| [The open SolidCraft](architecture/solidcraft.md) | how we find it and talk to it |
| [The open MitCAD](architecture/mitcad.md) | how we find it and talk to it |
| [A process for every run](architecture/process.md) | why a model runs in a second process |
| [Python inside the program](architecture/python.md) | why nothing else has to be installed |
| [Stop always works](architecture/stop.md) | how a run ends when the user wants that |
| [Finding models](architecture/explorer.md) | what counts as a model, and its title |
| [Never lose work](architecture/files.md) | files that are not saved, or changed elsewhere |
| [The window](architecture/window.md) | who draws and who decides |
| [Fast builds](architecture/build.md) | how we compile large libraries only once, and what we test |
| [Headers](architecture/headers.md) | why every file starts with a text |
