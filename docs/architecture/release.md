---
id: ARCH-RELEASE-01
title: A new version in the changelog is a release
status: accepted
proven_by: [tools/test_release.py, .github/workflows/prepare.yml, .github/workflows/windows.yml]
---

# A new version in the changelog is a release

**Problem.** Taking a newer CBF and raising the version were steps by hand in four places, and the program
was only in a build on GitHub, which removes it after some time. Nobody could see which version was meant to
be used.

**Choice.** A release is a pull request, [as in CBF](https://github.com/brainboxemb/lib.py.cad.cbf/blob/main/tools/docs/release.md).
[CONTRIBUTING](../../CONTRIBUTING.md#make-a-new-version) has the steps.

- **The button *New version* prepares it.** It moves `vendor/cbf`, raises the version in `Cargo.toml` and
  `Cargo.lock`, and gives *Unreleased* in the changelog that number. It never takes an older CBF.
- **You open the pull request yourself**, with the link that it shows. GitHub does not start the checks for a
  pull request that a workflow opens.
- **The merge releases it.** `Windows` builds and tests the program. When the newest version in the
  changelog has no tag, it makes the tag and a release with exactly that program. After any other merge it
  does nothing.

**When it fails.**

- The pull request is red: the newer CBF needs a change here. Repair it on the same branch.
- The build after the merge is red: there is no release. Run it again, or merge a repair in the program; the
  release then follows by itself.
- You prepared a version and do not want it: close the pull request, and remove its branch before you press the
  button again.

**Limit.** A build between two releases shows the version of the last release. The commit of CBF beside it
is right.
