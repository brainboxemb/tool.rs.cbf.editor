"""Prepare a new version of CBF Editor, and release it.

python tools/release.py prepare feature               0.1.0 becomes 0.2.0, with the newest release of CBF
python tools/release.py prepare fix --cbf keep        0.1.0 becomes 0.1.1, with the same CBF
python tools/release.py check                         is the version the same everywhere?
python tools/release.py publish cbf-editor.exe        only for GitHub: make the tag and the release

---
architecture: [ARCH-RELEASE-01]
"""

import argparse
import re
import subprocess
import sys
import tempfile
from datetime import date
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile

ROOT = Path(__file__).resolve().parent.parent
CBF = ROOT / "vendor/cbf"
VERSION = re.compile(r"(\d+\.\d+\.\d+) - \d{4}-\d{2}-\d{2}")
CARGO_TOML = re.compile(r'(?m)(?<=^version = ")[^"]+')
CARGO_LOCK = re.compile(r'(?<=\nname = "cbf-editor"\nversion = ")[^"]+')


def run(*command: str, folder: Path = ROOT, text: str | None = None) -> str:
    done = subprocess.run(
        command, cwd=folder, input=text, capture_output=True, encoding="utf-8"
    )
    if done.returncode:
        raise ValueError(f"{' '.join(command[:3])}: {done.stderr.strip()}")
    return done.stdout.strip()


def read(name: str) -> str:
    return (ROOT / name).read_text("utf-8")


def write(name: str, text: str) -> None:
    (ROOT / name).write_text(text, "utf-8", newline="\n")


def raised(version: str, kind: str) -> str:
    """The version after this one: a feature raises the middle number, a fix the last."""
    major, minor, patch = map(int, version.split("."))
    if kind == "feature":
        return f"{major}.{minor + 1}.0"
    return f"{major}.{minor}.{patch + 1}"


def counted(described: str) -> str:
    """Turn v0.1.0-3-g1a2b3c4 into 0.2.0.dev3 (1a2b3c4), as the window shows it."""
    release, merges, commit = described.removeprefix("v").rsplit("-", 2)
    if merges == "0":
        return release
    return f"{raised(release, 'feature')}.dev{merges} ({commit.removeprefix('g')})"


def newest(changelog: str) -> tuple[str, str] | None:
    """The number and the text of the first version below Unreleased, if there is one."""
    parts = re.split(r"(?m)^## (.+)\n", changelog)
    titles, texts = parts[1::2], parts[2::2]
    if not titles or titles[0] != "Unreleased":
        raise ValueError("CHANGELOG.md: the first ## must be Unreleased")
    if len(titles) == 1:
        return None
    if not (found := VERSION.fullmatch(titles[1])):
        raise ValueError(f"CHANGELOG.md: write '{titles[1]}' as '0.1.0 - 2026-12-30'")
    return found[1], texts[1].strip()


def with_version(changelog: str, version: str, day: str, cbf: str) -> str:
    """Give what is under Unreleased a number and a date, and say which CBF is inside."""
    newest(changelog)  # refuses a changelog that is written in another way
    title = f"## Unreleased\n\n## {version} - {day}\n\nWith CBF {cbf} inside.\n"
    return changelog.replace("## Unreleased\n", title, 1)


def take_cbf(choice: str) -> None:
    """Check out another CBF in vendor/cbf, but never an older one."""
    if choice == "keep":
        return
    main = "+refs/heads/main:refs/remotes/origin/main"
    run("git", "fetch", "--quiet", "--tags", "origin", main, folder=CBF)
    target = "origin/main"
    if choice == "release":
        order = ("--sort=-version:refname", "--merged=origin/main")
        tags = run("git", "tag", "--list", "v[0-9]*", *order, folder=CBF).split()
        if not tags:
            raise ValueError("CBF has no release")
        target = tags[0]
    common = run("git", "merge-base", "HEAD", target, folder=CBF)
    commit = run("git", "rev-parse", f"{target}^{{commit}}", folder=CBF)
    if common == commit != run("git", "rev-parse", "HEAD", folder=CBF):
        raise ValueError(f"The CBF inside is newer than {target}; choose main or keep")
    run("git", "checkout", "--quiet", "--detach", target, folder=CBF)


def prepare(kind: str, cbf: str) -> None:
    if run("git", "status", "--porcelain"):
        raise ValueError("There are changes that are not committed")
    cargo, lock = read("Cargo.toml"), read("Cargo.lock")
    version = raised(CARGO_TOML.search(cargo)[0], kind)
    take_cbf(cbf)
    described = ("git", "describe", "--tags", "--long", "--abbrev=7", "--match=v[0-9]*")
    inside = counted(run(*described, folder=CBF))
    day = date.today().isoformat()
    write("CHANGELOG.md", with_version(read("CHANGELOG.md"), version, day, inside))
    write("Cargo.toml", CARGO_TOML.sub(version, cargo, count=1))
    write("Cargo.lock", CARGO_LOCK.sub(version, lock, count=1))
    check()
    print(version)


def check() -> tuple[str, str] | None:
    """Refuse a number in the changelog that the program does not have."""
    found = newest(read("CHANGELOG.md"))
    program = CARGO_TOML.search(read("Cargo.toml"))[0]
    if CARGO_LOCK.search(read("Cargo.lock"))[0] != program:
        raise ValueError("Cargo.toml and Cargo.lock have another version")
    if found and found[0] != program:
        raise ValueError(f"CHANGELOG.md says {found[0]}, and Cargo.toml {program}")
    return found


def zipped(program: Path, folder: Path) -> Path:
    """Put the program in a zip, which is less than half as large."""
    path = folder / f"{program.stem}-windows.zip"
    with ZipFile(path, "w", ZIP_DEFLATED, compresslevel=9) as file:
        file.write(program, program.name)
    return path


def publish(program: Path) -> None:
    found = check()
    if not found:
        print("The changelog has no version yet.")
        return
    version, notes = found
    tag = f"v{version}"
    if run("git", "ls-remote", "--tags", "origin", f"refs/tags/{tag}"):
        print(f"{tag} is released already.")
        return
    commit = run("git", "rev-parse", "HEAD")
    title = f"--title=CBF Editor {version}"
    with tempfile.TemporaryDirectory() as folder:
        # The file is part of this command, so a release without the program never appears.
        create = ("gh", "release", "create", tag, str(zipped(program, Path(folder))))
        print(run(*create, f"--target={commit}", title, "--notes-file=-", text=notes))


def main() -> int:
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    commands = parser.add_subparsers(dest="command", required=True)
    preparing = commands.add_parser("prepare")
    preparing.add_argument("kind", choices=["feature", "fix"])
    preparing.add_argument(
        "--cbf", choices=["release", "main", "keep"], default="release"
    )
    commands.add_parser("check")
    commands.add_parser("publish").add_argument("program", type=Path)
    options = parser.parse_args()
    try:
        if options.command == "prepare":
            prepare(options.kind, options.cbf)
        elif options.command == "check":
            check()
        else:
            publish(options.program)
    except ValueError as error:
        print(error, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
