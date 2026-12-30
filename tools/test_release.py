"""Test how a new version gets its number and its text.

---
architecture: [ARCH-RELEASE-01]
"""

import unittest

from release import newest, raised, with_version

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

    def test_nothing_to_release(self):
        """A merge without a version must not make a release."""
        self.assertIsNone(newest("## Unreleased\n\n- A new button.\n"))

    def test_a_title_in_another_way(self):
        """A release would silently not come."""
        with self.assertRaises(ValueError):
            newest("## Unreleased\n\n## Version 0.10\n")


if __name__ == "__main__":
    unittest.main()
