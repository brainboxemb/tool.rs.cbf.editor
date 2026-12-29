---
id: ARCH-WINDOW-01
title: One file decides, the others draw
status: accepted
proven_by: [tests/all/window.rs]
---

# One file decides, the others draw

`src/window/mod.rs` has the state of the window, and does what the user asks. The other files
in that folder draw one part each. When the user clicks something, they return an `Action`.
So everything that can happen is in one list, and the same for a button and for a key.

Slow work never happens while drawing. Looking for models and running a model have their own
threads, and the window takes over the result when it is ready.

The tests use the window without a screen, by the texts on the buttons.
