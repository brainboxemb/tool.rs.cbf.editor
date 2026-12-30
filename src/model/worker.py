"""Build one model with CBF, and send every CAD command to the window program.

This runs in the Python inside the program, in a process of its own. It reads and writes
one line of JSON at a time:

    in   {"program": ..., "path": ..., "text": ..., "model_path": [...],
         "unsaved": {...}}                             the model, once
    out  {"command": ..., "params": ...}               run this in the CAD program
    in   {"result": ...} or {"error": ...}             the answer
    out  {"done": {"name": ..., "params": ..., ...}}   what CBF says about that command
    out  {"solids": [...], "warnings": [...]}          ready
    out  {"problem": {"line": ..., "text": ...}, "warnings": [...]}

Or it only lists the files that a model uses, and runs none of them:

    in   {"list": ..., "model_path": [...], "unsaved": {...}, "folders": [...]}
    out  {"files": [{"path": ..., "project": ..., "imports": [...], "problem": ...}]}

---
architecture: [ARCH-PROCESS-01, ARCH-PYTHON-01, ARCH-PROJECT-FILES-01]
"""

import json
import os
import sys
import traceback
import warnings
from importlib.util import spec_from_file_location
from pathlib import Path

ROOT = os.path.join(os.path.abspath(os.sep), "cbf-editor")
"""A folder that does not exist. CBF compares file names to know which code is its own."""


class CbfFiles:
    """Import CBF from the files in the program."""

    def find_spec(self, name, path=None, target=None):
        start = name.replace(".", "/")
        for file, inside in ((f"{start}/__init__.py", []), (f"{start}.py", None)):
            if file in CBF_FILES:
                place = os.path.join(ROOT, *file.split("/"))
                return spec_from_file_location(
                    name, place, loader=self, submodule_search_locations=inside
                )
        return None

    def create_module(self, spec):
        return None

    def exec_module(self, module):
        file = "/".join(Path(module.__file__).relative_to(ROOT).parts)
        exec(compile(CBF_FILES[file], module.__file__, "exec"), module.__dict__)


class Pipe:
    """The lines to and from the window program."""

    def __init__(self):
        self._in, self._out = sys.stdin.buffer, sys.stdout.buffer

    def read(self):
        return json.loads(self._in.readline())

    def write(self, message):
        self._out.write(json.dumps(message).encode() + b"\n")
        self._out.flush()

    def run(self, command, params):
        """Run a command in the CAD program and return its answer."""
        self.write({"command": command, "params": params})
        answer = self.read()
        if "error" in answer:
            raise RuntimeError(answer["error"])
        return answer["result"]


class SolidCraftSession:
    """What CBF needs of an open SolidCraft; see API-SOLIDCRAFT in CBF."""

    def __init__(self, pipe):
        self._pipe = pipe

    def call_command(self, id, params):
        return self._pipe.run(id, params)

    def body_topology(self, body):
        edges = self.call_command("model.edges", {"body": body})
        faces = self.call_command("model.faces", {"body": body})
        return {"body": body, "edges": edges["edges"], "faces": faces["faces"]}

    def measure(self):
        return self.call_command("inspect.measure", {})


class MitCadSession:
    """What CBF needs of an open MitCAD; see API-MITCAD in CBF."""

    def __init__(self, pipe):
        self._pipe = pipe

    def tool(self, name, **arguments):
        return self._pipe.run(name, arguments)


SESSIONS = {"solidcraft": SolidCraftSession, "mitcad": MitCadSession}
"""By the name of the backend in CBF."""


def reader(texts):
    """Return a function that reads a file, or takes its text from the editor.

    Two paths can mean the same file, so they are compared without links and short names.
    """
    texts = {Path(path).resolve(): text.encode() for path, text in texts.items()}

    def read(path):
        text = texts.get(path.resolve())
        return path.read_bytes() if text is None else text

    return read


def split_line(message, path):
    """Take the line number from the start of a message of CBF."""
    for start in (f"{path.name}, line ", f"{path}:"):
        number, colon, rest = message.removeprefix(start).partition(": ")
        if message.startswith(start) and colon and number.isdigit():
            return {"line": int(number), "text": rest}
    return {"line": None, "text": message}


def build(job, path, pipe):
    """Load and build the model, and return the measured solids."""
    from cbf.backends import BACKENDS
    from cbf.forge import Forge
    from cbf.forge.loader import load

    # CBF compares paths, to know which file has the import.
    model_path = [Path(folder).resolve() for folder in job["model_path"]]
    read = reader({**job["unsaved"], job["path"]: job["text"]})
    model = load(path, model_path, read)

    def report(message):
        pipe.write(
            {
                "done": {
                    "name": message.name,
                    "params": message.params,
                    "answer": message.answer,
                    "error": message.error,
                    "builds": message.builds,
                }
            }
        )

    program = job["program"]
    session = SESSIONS[program](pipe)
    backend = BACKENDS[program](session=session, on_message=report)
    with Forge(backend) as forge:
        forge.build(model)
        return [
            {"volume": solid.volume, "minimum": solid.minimum, "maximum": solid.maximum}
            for solid in forge.measure()
        ]


def list_model(job):
    """Return the files that a model uses, as CBF finds them."""
    from cbf.forge.listing import list_files

    path = Path(job["list"])
    model_path = [Path(folder).resolve() for folder in job["model_path"]]
    known = [(place, place.resolve()) for place in map(Path, job["folders"])]
    known.insert(0, (path.parent, path.parent.resolve()))

    def name(path):
        """CBF gives a path without links. Return the one that the editor uses."""
        for place, resolved in known:
            if path and path.is_relative_to(resolved):
                return str(place / path.relative_to(resolved))
        return path and str(path)

    return [
        {
            "path": name(file.path),
            "project": name(file.project),
            "imports": [
                {
                    "line": one.line,
                    "name": one.name,
                    "path": name(one.path),
                    "problem": one.problem,
                }
                for one in file.imports
            ],
            "problem": file.problem and split_line(file.problem, file.path),
        }
        for file in list_files(path, model_path, reader(job["unsaved"]))
    ]


def main():
    pipe = Pipe()
    # What the model prints must not end up between our own lines.
    sys.stdout = sys.stderr
    sys.meta_path.insert(0, CbfFiles())
    job = pipe.read()
    if "list" in job:
        pipe.write({"files": list_model(job)})
        return
    path = Path(job["path"])
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        try:
            answer = {"solids": build(job, path, pipe)}
        except BaseException as error:
            answer = {"problem": explain(error, path)}
    answer["warnings"] = [
        split_line(f"{warning.filename}:{warning.lineno}: {warning.message}", path)
        for warning in caught
    ]
    pipe.write(answer)


def explain(error, path):
    from cbf.errors import CbfError

    if isinstance(error, CbfError):
        return split_line(str(error), path)
    if isinstance(error, SystemExit):
        return {"line": None, "text": "The model stopped the program itself (exit)."}
    # Not a mistake that CBF knows, so show everything that can help to find it.
    return {"line": None, "text": "".join(traceback.format_exception(error)).strip()}


main()
