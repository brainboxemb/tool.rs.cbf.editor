# Architecture

CBF Editor is an editor for CBF models, which it builds in a CAD program that is open. A person
uses it with the mouse and the keyboard, and an AI assistant uses it through MCP. Both do the same
things in the same window.

## Principles

These decide when there is a choice. Each has a page that explains it.

1. **Everything is a command.** A click and an MCP call are the same command, and go the same way.
   [More](architecture/commands.md)
2. **The core works without a window.** The session knows nothing about a screen. The window and
   MCP are two ways to use it. [More](architecture/window.md)
3. **Every command is described once.** The code, the check of its parameters and the tool for an
   assistant come from the same few lines. [More](architecture/commands.md)
4. **Never lose work.** When something could get lost, the program refuses and says why. It never
   guesses. [More](architecture/files.md)
5. **Never touch the designs of the user.** Every run builds in a design of its own.
   [More](architecture/design.md)
6. **CBF decides what a model means.** This program passes the commands of CBF on, and does not
   look inside. CBF does not know that this program exists. [More](architecture/cad.md)
7. **Nothing else to install.** Python, CBF and the MCP server are inside the one program.
   [More](architecture/python.md)

## The parts

```text
      a person                            an AI assistant
         │ mouse, keyboard                    │ MCP
         ▼                                    ▼
┌─────────────────┐                  ┌─────────────────┐
│     window      │                  │     api/mcp     │  cbf-editor --mcp
│ draws, and asks │                  │ passes calls on │  a process of its own
└────────┬────────┘                  └────────┬────────┘
         │                                    │ api/port: this computer only
         │ Command                            │ Command
         └─────────────────┬──────────────────┘
                           ▼
        ┌────────────────────────────────────┐
        │              session               │
        │ does every command, or refuses it  │
        └───┬──────────────┬─────────────┬───┘
            ▼              ▼             ▼
       ┌──────────┐   ┌──────────┐   ┌───────┐
       │ document │   │ explorer │   │ model │
       └──────────┘   └──────────┘   └───┬───┘
                             ┌───────────┴────────────┐
                             ▼                        ▼
                      ┌─────────────┐      ┌─────────────────────┐
                      │   worker    │      │         cad         │
                      │ Python, CBF │      │ SolidCraft / MitCAD │
                      └─────────────┘      └─────────────────────┘
```

| Part | Does | Never |
| --- | --- | --- |
| `api` | describes the commands, and lets other programs send them | decides what a command does |
| `window` | draws the session, and asks the user | changes a file or starts a run itself |
| `session` | does the commands; holds what is open and what is busy | knows about a screen or MCP |
| `document` | the open files, and what is not saved yet | throws away text by itself |
| `project` | makes a new `proj.yml` beside a model | reads what is in it; CBF does that |
| `explorer` | finds the models in a folder | runs a file to look inside |
| `listing` | remembers which files each model uses | looks for them itself; CBF does that |
| `model` | runs a model, in a second process with Python | looks inside a command of CBF |
| `cad` | talks to the open SolidCraft or MitCAD | changes another design |

## The commands

An assistant sees each of these as a tool. `src/api/mod.rs` describes them.

| To | Commands |
| --- | --- |
| look | `get_status`, `list_models`, `list_files`, `read_model`, `read_result`, `read_commands`, `read_guide` |
| work on a model | `open_folder`, `close_folder`, `new_model`, `open_model`, `show_model`, `write_model`, `open_project`, `save_model`, `close_model` |
| build | `choose_program`, `run_model`, `stop_run` |

## A run, step by step

1. Someone sends `run_model`, with a click or through MCP.
2. The session takes the text in the editor, and starts a second process with Python and CBF.
3. CBF translates the model, and asks for one CAD command at a time.
4. The first command opens a new design in the CAD program. All commands go there.
5. The session keeps the result with the file. The window draws it, and an assistant that waits
   gets it as an answer.

## Every choice has a page

| Page | About |
| --- | --- |
| [Commands](architecture/commands.md) | why a click and an MCP call are the same |
| [MCP](architecture/mcp.md) | how an AI assistant reaches the open window |
| [The window](architecture/window.md) | who draws and who decides |
| [Never lose work](architecture/files.md) | files that are not saved, or changed elsewhere |
| [Finding models](architecture/explorer.md) | what counts as a model, and its title |
| [Projects](architecture/project.md) | where a model finds the models that it uses |
| [Project files](architecture/project-files.md) | which files a model uses, before a run |
| [A process for every run](architecture/process.md) | why a model runs in a second process |
| [Python inside the program](architecture/python.md) | why nothing else has to be installed |
| [Stop always works](architecture/stop.md) | how a run ends when the user wants that |
| [One module per CAD program](architecture/cad.md) | what is special for SolidCraft or MitCAD, and what is not |
| [A design of its own](architecture/design.md) | never change what the user is working on |
| [The open SolidCraft](architecture/solidcraft.md) | how we find it and talk to it |
| [The open MitCAD](architecture/mitcad.md) | how we find it and talk to it |
| [Fast builds](architecture/build.md) | how we compile large libraries only once, and what we test |
| [A new version](architecture/release.md) | how a new version is made and released, and with which CBF |
| [Headers](architecture/headers.md) | why every file starts with a text |
