"""Test how a new version gets its number and its text.

---
architecture: [ARCH-RELEASE-01]
"""

import tempfile
import unittest
from pathlib import Path
from zipfile import ZipFile

from release import counted, newest, raised, with_version, zipped

CHANGELOG = """# Changelog

## Unreleased

- A new button.

## 0.9.1 - 2026-12-30

- An old button.
"""


class Release(unittest.TestCase):
    def test_the_next_number(self):
        """People would get a number that says too much or too little about the change."""
        self.assertEqual(raised("0.9.1", "feature"), "0.10.0")
        self.assertEqual(raised("0.9.1", "fix"), "0.9.2")

    def test_the_text_of_a_new_version(self):
        """The release page would miss what is new, or repeat what is old."""
        changelog = with_version(CHANGELOG, "0.10.0", "2027-01-05", "0.2.0")
        version, text = newest(changelog)
        self.assertEqual(version, "0.10.0")
        self.assertEqual(text, "With CBF 0.2.0 inside.\n\n- A new button.")
        self.assertIn("## Unreleased\n\n## 0.10.0 - 2027-01-05\n", changelog)

    def test_the_cbf_inside(self):
        """The release page and the window would name another CBF."""
        self.assertEqual(counted("v0.2.0-0-gfd2ea0c"), "0.2.0")
        self.assertEqual(counted("v0.2.0-2-gfd54289"), "0.3.0.dev2 (fd54289)")

    def test_nothing_to_release(self):
        """A merge without a version must not make a release."""
        self.assertIsNone(newest("## Unreleased\n\n- A new button.\n"))

    def test_a_title_in_another_way(self):
        """A release would silently not come."""
        with self.assertRaises(ValueError):
            newest("## Unreleased\n\n## Version 0.10\n")

    def test_the_download(self):
        """People would unpack something else than the program."""
        with tempfile.TemporaryDirectory() as name:
            program = Path(name, "cbf-editor.exe")
            program.write_bytes(b"program" * 1000)
            path = zipped(program, Path(name))
            self.assertEqual(path.name, "cbf-editor-windows.zip")
            with ZipFile(path) as file:
                self.assertEqual(file.namelist(), ["cbf-editor.exe"])
                self.assertEqual(file.read("cbf-editor.exe"), program.read_bytes())
            self.assertLess(path.stat().st_size, program.stat().st_size)


if __name__ == "__main__":
    unittest.main()
