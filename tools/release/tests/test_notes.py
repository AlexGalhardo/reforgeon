import contextlib
import hashlib
import io
import json
import pathlib
import tempfile
import unittest
import zipfile

from exe_fixtures import make_pe
from helpers import REPO_ROOT, RELEASE_DIR, load

nt = load("notes")

LINK = "([abc1234](https://github.com/o/r/commit/abc1234abc1234abc1234abc1234abc1234abc1))"
CHANGELOG = f"""# Changelog

## [Unreleased]

## [1.2.3] - 2026-01-02

### Added

- **core:** Thing one {LINK}
- **cli:** Thing two {LINK}

### Fixed

- Thing three {LINK}

## [1.2.2] - 2026-01-01

### Added

- Old thing {LINK}
"""
SECTION = CHANGELOG[CHANGELOG.index("## [1.2.3]"):CHANGELOG.index("## [1.2.2]")].rstrip("\n")
ROOT = "reforgeon-1.2.3"
PE = b"MZ" + b"\x90\x00" * 20


class NotesCase(unittest.TestCase):
	def setUp(self):
		self.tmp = tempfile.TemporaryDirectory()
		self.dir = pathlib.Path(self.tmp.name)
		self.dist = self.dir / "dist"
		self.dist.mkdir()
		self.make_zip()
		(self.dist / "SBOM.cdx.json").write_text("{}\n", encoding="utf-8")

	def tearDown(self):
		self.tmp.cleanup()

	def make_zip(self, name="reforgeon-1.2.3-windows-x64-portable.zip"):
		with zipfile.ZipFile(self.dist / name, "w", zipfile.ZIP_DEFLATED) as zf:
			zf.writestr(ROOT + "/", b"")
			for n, data in (("reforgeon.exe", make_pe(gui=False)), ("LICENSE.md", b"text\n"), ("MANIFEST.json", b"{}")):
				zf.writestr(f"{ROOT}/{n}", data)

	def notes(self, **kw):
		args = dict(version="1.2.3", changelog_text=CHANGELOG, dist=self.dist, records=self.dir / "records")
		args.update(kw)
		return nt.build_notes(**args)


class Changelog(NotesCase):
	def test_section_is_copied_verbatim_and_only_that_section(self):
		out = self.notes()
		self.assertTrue(out.startswith(SECTION + "\n"))
		self.assertNotIn("Old thing", out)
		self.assertNotIn("[Unreleased]", out)
		self.assertEqual(out.count("Thing one"), 1)

	def test_missing_section(self):
		with self.assertRaises(nt.NotesError) as cm:
			self.notes(version="9.9.9")
		self.assertIn("9.9.9", str(cm.exception))

	def test_prose_in_the_section_is_refused(self):
		bad = CHANGELOG.replace("### Fixed\n", "### Fixed\n\nThis release is amazing and fast.\n")
		with self.assertRaises(nt.NotesError) as cm:
			self.notes(changelog_text=bad)
		self.assertIn("not a linked-commit bullet", str(cm.exception))

	def test_bullet_without_commit_link_is_refused(self):
		with self.assertRaises(nt.NotesError):
			self.notes(changelog_text=CHANGELOG.replace(f"- Thing three {LINK}", "- Thing three"))

	def test_section_without_bullets(self):
		with self.assertRaises(nt.NotesError):
			self.notes(changelog_text="## [1.2.3] - 2026-01-02\n\n### Added\n\n## [1.2.2] - 2026-01-01\n")

	def test_bad_version(self):
		with self.assertRaises(nt.NotesError):
			self.notes(version="1.2")

	def test_real_changelog_section_is_accepted(self):
		text = (REPO_ROOT / "CHANGELOG.md").read_text(encoding="utf-8")
		section = nt.changelog_section(text, "0.4.0")
		nt.check_section_shape(section)
		self.assertTrue(section.startswith("## [0.4.0] - "))


class Tables(NotesCase):
	def test_every_artefact_is_unsigned_by_default(self):
		out = self.notes()
		rows = [ln for ln in out.splitlines() if ln.startswith("| `")]
		self.assertEqual(len(rows), 2)
		for row in rows:
			self.assertTrue(row.endswith("| unsigned |"), row)
		self.assertIn("SmartScreen", out)

	def test_sizes_and_hashes_are_of_the_files(self):
		out = self.notes()
		z = self.dist / "reforgeon-1.2.3-windows-x64-portable.zip"
		self.assertIn(f"| `{z.name}` | {z.stat().st_size} | `{hashlib.sha256(z.read_bytes()).hexdigest()}` | unsigned |", out)

	def test_signing_words(self):
		self.assertEqual(nt.signing_word("a", None), "unsigned")
		self.assertEqual(nt.signing_word("a", {"a": {"verified": True, "scheme": "authenticode"}}), "signed (authenticode)")
		self.assertEqual(nt.signing_word("a", {"a": {"verified": False, "scheme": "authenticode"}}), "unsigned")
		self.assertEqual(nt.signing_word("a", {"a": {"verified": True}}), "unsigned")
		self.assertEqual(nt.signing_word("a", {"a": "checksummed only"}), "checksummed only")
		self.assertEqual(nt.signing_word("a", {"a": "signed"}), "unsigned")
		out = self.notes(signing={"SBOM.cdx.json": "checksummed only"})
		self.assertIn("| checksummed only |", out)

	def test_platform_table_untested_and_with_record(self):
		out = self.notes()
		self.assertIn("| windows-x64 (portable) | untested |", out)
		self.assertIn("| linux-x64 | untested |", out)
		self.assertIn("| macos | untested |", out)
		records = self.dir / "records"
		records.mkdir()
		(records / "1.2.3-windows-x64-portable.md").write_text("record", encoding="utf-8")
		out = self.notes()
		self.assertIn("[test record](https://github.com/AlexGalhardo/reforgeon/blob/v1.2.3/docs/release/test-records/1.2.3-windows-x64-portable.md)", out)
		self.assertIn("| linux-x64 | untested |", out)

	def test_provenance_defaults_to_none(self):
		self.assertIn("| none |", self.notes())
		out = self.notes(provenance="verified")
		self.assertIn("| verified with `gh attestation verify` (build provenance, not a signature) |", out)
		self.assertNotIn("| none |", out)
		for bad in ("signed", "VERIFIED", ""):
			with self.assertRaises(nt.NotesError):
				self.notes(provenance=bad)
		for row in [ln for ln in out.splitlines() if ln.startswith("| `")]:
			self.assertTrue(row.endswith("| unsigned |"), row)

	def test_content_check_line_and_no_game_data_statement(self):
		out = self.notes()
		allow = hashlib.sha256((RELEASE_DIR / "allowlist.toml").read_bytes()).hexdigest()
		self.assertIn(f"Passed. Allow-list SHA-256 `{allow}`. {nt.NO_GAME_DATA}", out)

	def test_forbidden_content_stops_the_notes(self):
		with zipfile.ZipFile(self.dist / "reforgeon-1.2.3-windows-x64-portable.zip", "a") as zf:
			zf.writestr(f"{ROOT}/game.iso", b"x")
		with self.assertRaises(nt.NotesError) as cm:
			self.notes()
		self.assertIn("content check failed", str(cm.exception))

	def test_zip_count(self):
		(self.dist / "reforgeon-1.2.3-windows-x64-portable.zip").unlink()
		with self.assertRaises(nt.NotesError):
			self.notes()
		self.make_zip()
		self.make_zip("reforgeon-1.2.4-windows-x64-portable.zip")
		with self.assertRaises(nt.NotesError):
			self.notes()

	def test_nothing_but_the_section_and_fixed_text(self):
		allowed_prefixes = ("## ", "| ", "### ", "- ")
		fixed = {"", nt.UNSIGNED_NOTE}
		out = self.notes()
		after = out[len(SECTION):].splitlines()
		for line in after:
			if line in fixed or line.startswith(allowed_prefixes) or line.startswith("Passed. Allow-list"):
				continue
			self.fail(f"unexpected prose: {line!r}")
		headings = [ln for ln in after if ln.startswith("## ")]
		self.assertEqual(headings, ["## Artefacts", "## Provenance", "## Platforms", "## Content check"])


class Cli(NotesCase):
	def test_cli(self):
		(self.dir / "CHANGELOG.md").write_text(CHANGELOG, encoding="utf-8")
		out = self.dir / "o" / "RELEASE_NOTES.md"
		args = ["--version", "1.2.3", "--dist", str(self.dist), "--changelog", str(self.dir / "CHANGELOG.md"), "--records", str(self.dir / "r"), "--out", str(out)]
		with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
			self.assertEqual(nt.main(args), 0)
			self.assertTrue(out.read_text(encoding="utf-8").startswith("## [1.2.3] - 2026-01-02"))
			self.assertNotIn(b"\r", out.read_bytes())
			self.assertEqual(nt.main(args[:1] + ["9.9.9"] + args[2:]), 1)
			self.assertEqual(nt.main([]), 2)


if __name__ == "__main__":
	unittest.main()
