---
id: ARCH-WINDOW-01
title: The window only draws
status: accepted
proven_by: [tests/all/window.rs]
---

# The window only draws

The files in `src/window` each draw one part of what the session holds. When the user clicks or
types something, they return an `Action`. That is nearly always a
[command](commands.md), and `src/window/mod.rs` gives it to the session.

- **Dialogs belong to the window.** Choosing a file or a folder comes first, and the command
  follows. The session is free during a dialog, so a run or an assistant goes on.
- **Slow work never happens while drawing.** Looking for models and running a model have their own
  threads, and the session takes over the result when it is ready.
- **Drawing and doing go together.** The window keeps the session from the start of drawing until
  its commands are done. So an assistant cannot change the text between a key and its effect.
- **All colors are in one file**, `src/window/colors.rs`, for the dark and the light theme. A test
  checks that every text differs enough from what is behind it.

The tests use the window without a screen, by the texts on the buttons.
