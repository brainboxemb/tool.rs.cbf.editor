---
id: ARCH-COMMAND-01
title: A click and an MCP call are the same command
status: accepted
proven_by: [tests/all/assistant.rs, tests/all/window.rs]
---

# A click and an MCP call are the same command

**Problem.** When the code of a button does the work, only a hand on the mouse can start it. An AI
assistant then needs a second version of everything, and the two slowly become different.

**Choice.** Everything that this program can do is a `Command`. A click, a key and an MCP call all
make the same command, and `Session::execute` does it.

```text
click on Run ──────────────► RunModel { file: 3 } ──┐
                                                    ├──► Session::execute
run_model {"file": 3} ─────► RunModel { file: 3 } ──┘
```

- **A command is described once**, in `src/api/mod.rs`. The text above it and the types of its
  fields become the tool that an assistant sees. There is no second list to keep up to date.
- **Only the session changes something.** The window gets the open files to read. Even typing is
  a command: `WriteModel`, with the new text.
- **A command names its file by number**, and never means "the file in front". The user can go
  to another tab at any moment.
- **The session refuses when work could get lost**, such as closing a file that is not saved. It
  does not ask, because it does not know who sent the command. The window turns that refusal into a
  question for the user. An assistant gets the reason as a text. For both, the next step is the
  same command with `discard` or `overwrite`.
- **To write, you show what you have read.** Every text has a version. When the user typed
  something in the meantime, the version differs, and the text of the assistant is refused.

**What is not a command.** How the window looks: colors, line numbers, the search field, a dialog
to choose a file. Those change nothing in the models. The button that lets assistants in is no
command either, so that an assistant cannot press it.

**A new button** starts with a new command. Then assistants have it too.
