---
id: ARCH-FILES-01
title: Never lose work
status: accepted
proven_by: [src/document.rs, tests/all/window.rs]
---

# Never lose work

- **Run does not save.** It uses the text in the editor. So trying something changes no file.
- **That is also true for what a model imports.** When that file is open and not saved, the run uses
  its text in the editor.
- **Closing asks first** when something is not saved. An AI assistant is
  [refused](commands.md) instead.
- **A file can change elsewhere**, by Git or another editor. We look when the user comes back
  to the window, and before a run. Without changes of our own we take over the new text.
  Otherwise the text stays, and saving asks first.
- **Line ends stay as they are.** Windows files often have two characters at the end of a
  line. Saving keeps that, or Git would show every line as changed.
