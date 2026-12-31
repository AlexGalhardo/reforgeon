import unittest

from helpers import load

cs = load("changelog_section")
nt = load("notes")

COMMITS = [
	("a" * 40, "feat(ps2): add a thing"),
	("b" * 40, "fix: repair another thing"),
	("c" * 40, "docs(bugs): record it"),
	("d" * 40, "release notes by hand"),
]
CHANGELOG = "# Changelog\n\n## [Unreleased]\n\n## [0.1.0] - 2026-01-01\n\n### Added\n\n- Old\n"


class SectionTest(unittest.TestCase):
	def test_groups_each_commit_and_passes_the_release_notes_check(self):
		text = cs.section("0.2.0", "2026-02-02", COMMITS)
		nt.check_section_shape(text.rstrip("\n"))
		added = text.index("### Added")
		changed = text.index("### Changed")
		fixed = text.index("### Fixed")
		self.assertLess(added, changed)
		self.assertLess(changed, fixed)
		self.assertIn("- **ps2:** Add a thing ([aaaaaaa](https://github.com/AlexGalhardo/reforgeon/commit/" + "a" * 40 + "))", text)
		self.assertIn("- Repair another thing ([bbbbbbb]", text)
		self.assertIn("- release notes by hand ([ddddddd]", text)

	def test_replaces_an_existing_section_or_adds_it_above_older_ones(self):
		new = cs.section("0.2.0", "2026-02-02", COMMITS[:1])
		added = cs.replace_section(CHANGELOG, "0.2.0", new)
		self.assertLess(added.index("## [Unreleased]"), added.index("## [0.2.0]"))
		self.assertLess(added.index("## [0.2.0]"), added.index("## [0.1.0]"))
		again = cs.replace_section(added, "0.2.0", cs.section("0.2.0", "2026-02-03", COMMITS[1:2]))
		self.assertEqual(again.count("## [0.2.0]"), 1)
		self.assertNotIn("Add a thing", again)
		self.assertIn("- Old", again)


if __name__ == "__main__":
	unittest.main()
