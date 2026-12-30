---
id: ARCH-MCP-01
title: AI assistants reach the open window through MCP
status: accepted
proven_by: [tests/all/assistant.rs]
---

# AI assistants reach the open window through MCP

**Problem.** An assistant starts an MCP server itself, and talks to it through stdin and stdout.
But the user has the window open already, and wants to see there what the assistant does.

**Choice.** The assistant starts this program with `--mcp`. That process only passes calls on to
the window that is open, as `mitcad-cli mcp --connect` does for MitCAD.

```text
assistant ──stdin/stdout──► cbf-remote --mcp ──port──► the open window ──► Session::execute
```

- **The window listens on a port that only this computer can reach.** It writes the port and a new
  secret in `<port>.json`, in the folder `control` beside its settings, and removes that file when
  it closes. `CBF_REMOTE_CONTROL_DIR` gives another folder.
- **Without the secret there is no answer.** Other programs and web pages can connect to a port
  too, and whoever can run a model can do everything that the user can do.
- **A script can use the port as well.** One line of JSON in, one line out;
  `src/api/port.rs` describes them.
- **It is off until the user turns it on**, under the robot at the right of the toolbar. Without
  that there is no port at all. The window remembers the choice.
- **Claude Desktop is a second choice in that menu.** Only then we add ourselves to its settings,
  `claude_desktop_config.json`, and the same check mark takes us out. Everything else in that file
  stays. The mark is on only when Claude starts this very file, so after moving the program you
  set it again.
- **Two kinds of MCP.** Since version 2026-07-28 every call stands alone. Older assistants start
  with `initialize`. The difference is small here, so we answer both.
- **We wrote MCP ourselves.** We need five kinds of messages. A library would bring a second way
  to do work at the same time (async) into the program.
- **Every call has its own thread and its own connection.** So `stop_run` works while `run_model`
  waits.
- **A call waits 45 seconds at most.** Many assistants give up after a minute. Then the answer says
  that the run is busy, and `read_result` waits again.

**Limits.** With several windows open, an assistant uses the one that was opened last. An assistant
can run a model, and a model is a program; see [A process for every run](process.md).
