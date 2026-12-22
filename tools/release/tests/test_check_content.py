import contextlib
import copy
import io
import os
import pathlib
import stat
import tempfile
import subprocess
import unittest
import zipfile
from unittest import mock

from exe_fixtures import make_pe
from helpers import RELEASE_DIR, git, load

cc = load("check_content")
ALLOW = cc.load_allowlist(RELEASE_DIR / "allowlist.toml")
ROOT = "reforgeon-1.2.3"
PE = b"MZ" + b"\x90\x00" * 20
TEXT = b"plain text\n"

GOOD = {
	"reforgeon.exe": make_pe(gui=False),
	"reforgeon-app.exe": make_pe(gui=True),
	"reforgeon-player.exe": make_pe(gui=True),
	"README-PORTABLE.txt": TEXT,
	"LICENSE.md": TEXT,
	"LICENSE-MIT": TEXT,
	"LICENSE-APACHE": TEXT,
	"LICENSE-AGPL-3.0": TEXT,
	"THIRD_PARTY_NOTICES.md": TEXT,
	"THIRD_PARTY_LICENSES.txt": TEXT,
	"SBOM.cdx.json": b"{}",
	"MANIFEST.json": b"{}",
}


def build_zip(members, extra=(), root=ROOT, dirs=True):
	"""Zip bytes. members: dict name -> bytes under root; extra: (full_name, bytes) or ZipInfo pairs."""
	buf = io.BytesIO()
	with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as zf:
		if dirs:
			zf.writestr(zipfile.ZipInfo(root + "/"), b"")
		for name, data in members.items():
			zf.writestr(f"{root}/{name}", data)
		for name, data in extra:
			zf.writestr(name, data)
	return buf.getvalue()


class ContentCase(unittest.TestCase):
	def setUp(self):
		self.tmp = tempfile.TemporaryDirectory()
		self.dir = pathlib.Path(self.tmp.name)

	def tearDown(self):
		self.tmp.cleanup()

	def run_zip(self, data, allow=ALLOW):
		path = self.dir / "a.zip"
		path.write_bytes(data)
		return cc.check_target(path, allow, "portable")

	def good_plus(self, **extra):
		members = dict(GOOD)
		members.update(extra)
		return members

	def assertFails(self, findings, *needles):
		self.assertTrue(findings, "expected findings")
		text = "\n".join(findings)
		for n in needles:
			self.assertIn(n, text)


class ValidArtefact(ContentCase):
	def test_valid_passes(self):
		self.assertEqual(self.run_zip(build_zip(GOOD)), [])

	def test_cli_only_subset_passes(self):
		members = {k: v for k, v in GOOD.items() if k != "reforgeon-app.exe"}
		self.assertEqual(self.run_zip(build_zip(members)), [])

	def test_main_exit_codes(self):
		path = self.dir / "a.zip"
		path.write_bytes(build_zip(GOOD))
		with contextlib.redirect_stdout(io.StringIO()):
			self.assertEqual(cc.main([str(path)]), 0)
		path.write_bytes(build_zip(self.good_plus(**{"game.iso": TEXT})))
		with contextlib.redirect_stderr(io.StringIO()):
			self.assertEqual(cc.main([str(path)]), 1)
			self.assertEqual(cc.main([]), 2)

	def test_unreadable_zip_fails(self):
		self.assertFails(self.run_zip(b"not a zip"), "not a readable zip")

	def test_missing_target_fails(self):
		self.assertFails(cc.check_target(self.dir / "none.zip", ALLOW, "portable"), "not found")


class Forbidden(ContentCase):
	def test_iso(self):
		self.assertFails(self.run_zip(build_zip(self.good_plus(**{"game.iso": TEXT}))), "game.iso", "forbidden extension .iso")

	def test_chd_extension(self):
		self.assertFails(self.run_zip(build_zip(self.good_plus(**{"disc.chd": TEXT}))), "disc.chd")

	def test_bios_name(self):
		self.assertFails(self.run_zip(build_zip(self.good_plus(**{"SCPH-70012.txt": TEXT}))), "scph")
		self.assertFails(self.run_zip(build_zip(self.good_plus(**{"my_BIOS_notes.txt": TEXT}))), "bios")

	def test_elf_header_in_renamed_file(self):
		members = self.good_plus(**{"LICENSE-MIT": b"\x7fELF" + b"\0" * 12})
		self.assertFails(self.run_zip(build_zip(members)), "LICENSE-MIT", "ELF")

	def test_elf_header_in_listed_executable(self):
		members = self.good_plus(**{"reforgeon.exe": b"\x7fELF" + b"\0" * 12})
		self.assertFails(self.run_zip(build_zip(members)), "reforgeon.exe")

	def test_chd_tag(self):
		members = self.good_plus(**{"README-PORTABLE.txt": b"MComprHD" + b"\0" * 8})
		self.assertFails(self.run_zip(build_zip(members)), "CHD header")

	def test_nested_zip_by_name_and_content(self):
		self.assertFails(self.run_zip(build_zip(self.good_plus(**{"inner.zip": TEXT}))), "inner.zip")
		members = self.good_plus(**{"MANIFEST.json": b"PK\x03\x04" + b"\0" * 12})
		self.assertFails(self.run_zip(build_zip(members)), "nested zip")

	def test_nested_other_archive_magics(self):
		for magic in (b"7z\xbc\xaf\x27\x1c", b"\x1f\x8b\x08", b"Rar!\x1a\x07", b"\xfd7zXZ\x00", b"\x28\xb5\x2f\xfd"):
			members = self.good_plus(**{"MANIFEST.json": magic + b"\0" * 8})
			self.assertTrue(self.run_zip(build_zip(members)), magic)

	def test_toolchain_pieces_by_name(self):
		for name in ("MinGit-2.zip", "busybox.exe", "llvm-mingw.txt", "cmake.exe", "ninja.exe", "python.exe", "reforge-base.json"):
			self.assertTrue(self.run_zip(build_zip(self.good_plus(**{name: TEXT}))), name)

	def test_pe_content_outside_listed_executables(self):
		members = self.good_plus(**{"LICENSE-MIT": PE})
		self.assertFails(self.run_zip(build_zip(members)), "PE content")

	def test_listed_executable_not_pe(self):
		members = self.good_plus(**{"reforgeon.exe": TEXT})
		self.assertFails(self.run_zip(build_zip(members)), "not a PE file")

	def test_the_launcher_must_be_a_graphical_program_and_the_command_line_a_console_one(self):
		# EPIC-040 TASK-843: a launcher built for the console would open a terminal on a double click.
		self.assertFails(self.run_zip(build_zip(self.good_plus(**{"reforgeon-app.exe": make_pe(gui=False)}))),
			"reforgeon-app.exe", "subsystem is console, expected gui")
		self.assertFails(self.run_zip(build_zip(self.good_plus(**{"reforgeon.exe": make_pe(gui=True)}))),
			"reforgeon.exe", "subsystem is gui, expected console")

	def test_a_listed_executable_with_a_broken_pe_header_is_a_finding(self):
		for name, data in (("short", b"MZ" + b"\x90\x00" * 20), ("arm64 in the x64 archive", make_pe(machine=0xAA64))):
			with self.subTest(name):
				self.assertFails(self.run_zip(build_zip(self.good_plus(**{"reforgeon.exe": data}))), "reforgeon.exe")

	def test_extension_case_insensitive(self):
		self.assertFails(self.run_zip(build_zip(self.good_plus(**{"GAME.ISO": TEXT}))), "GAME.ISO")

	def test_double_extension(self):
		self.assertTrue(self.run_zip(build_zip(self.good_plus(**{"x.iso.txt": TEXT}))))

	def test_not_on_the_list(self):
		self.assertFails(self.run_zip(build_zip(self.good_plus(**{"extra.txt": TEXT}))), "extra.txt", "not on the allow-list")

	def test_subdirectory_file(self):
		self.assertFails(self.run_zip(build_zip(self.good_plus(**{"sub/LICENSE.md": TEXT}))), "not on the allow-list")

	def test_wrong_root(self):
		self.assertFails(self.run_zip(build_zip(GOOD, root="other")), "top-level directory")

	def test_two_roots(self):
		data = build_zip(GOOD, extra=[("reforgeon-9.9.9/LICENSE.md", TEXT)])
		self.assertFails(self.run_zip(data), "more than one top-level")

	def test_files_at_zip_root(self):
		self.assertFails(self.run_zip(build_zip({}, extra=[("reforgeon.exe", PE)])), "top-level directory")


class NamesAndStructure(ContentCase):
	def test_path_traversal(self):
		self.assertFails(self.run_zip(build_zip(GOOD, extra=[(f"{ROOT}/../evil.txt", TEXT)])), "traversal")

	def test_absolute_path(self):
		self.assertFails(self.run_zip(build_zip(GOOD, extra=[("/etc/x", TEXT)])), "absolute")

	def test_drive_letter(self):
		self.assertFails(self.run_zip(build_zip(GOOD, extra=[("C:evil.txt", TEXT)])), "absolute")

	def test_backslash_in_original_name(self):
		data = build_zip(GOOD, extra=[(f"{ROOT}/a_b.txt", TEXT)]).replace(b"a_b.txt", b"a\\b.txt")
		self.assertFails(self.run_zip(data), "backslash")

	def test_colon_stream(self):
		self.assertFails(self.run_zip(build_zip(self.good_plus(**{"reforgeon.exe:evil": TEXT}))), "colon")

	def test_reserved_device_names(self):
		for name in ("NUL", "con.txt", "COM1", "lpt9.log", "AUX"):
			self.assertFails(self.run_zip(build_zip(self.good_plus(**{name: TEXT}))), "reserved device")

	def test_trailing_dot_or_space(self):
		self.assertFails(self.run_zip(build_zip(self.good_plus(**{"LICENSE.md.": TEXT}))), "dot or a space")
		self.assertFails(self.run_zip(build_zip(self.good_plus(**{"LICENSE.md ": TEXT}))), "dot or a space")

	def test_control_character(self):
		self.assertFails(self.run_zip(build_zip(self.good_plus(**{"a\x01b": TEXT}))), "control character")

	def test_case_only_duplicate(self):
		data = build_zip(GOOD, extra=[(f"{ROOT}/license.md", TEXT)])
		self.assertFails(self.run_zip(data), "duplicate")

	def test_unicode_normalisation_duplicate(self):
		data = build_zip({}, extra=[(f"{ROOT}/é.txt", TEXT), (f"{ROOT}/é.txt", TEXT)])
		self.assertFails(self.run_zip(data), "duplicate")

	def test_exact_duplicate(self):
		with warnings_ignored():
			data = build_zip(GOOD, extra=[(f"{ROOT}/LICENSE.md", TEXT)])
		self.assertFails(self.run_zip(data), "duplicate")

	def test_symlink_entry(self):
		buf = io.BytesIO()
		with zipfile.ZipFile(buf, "w") as zf:
			zf.writestr(zipfile.ZipInfo(ROOT + "/"), b"")
			info = zipfile.ZipInfo(f"{ROOT}/LICENSE.md")
			info.create_system = 3
			info.external_attr = (stat.S_IFLNK | 0o777) << 16
			zf.writestr(info, "/etc/passwd")
		self.assertFails(self.run_zip(buf.getvalue()), "symbolic link")

	def test_encrypted_flag(self):
		data = bytearray(build_zip({"LICENSE.md": TEXT}))
		# Set general-purpose bit 0 in the central directory entry.
		idx = data.index(b"PK\x01\x02" + b"", 0)
		while idx != -1:
			flags = idx + 8
			data[flags] |= 1
			idx = data.find(b"PK\x01\x02", idx + 4)
		findings = self.run_zip(bytes(data))
		self.assertFails(findings, "encrypted")

	def test_entry_count_cap(self):
		allow = copy.deepcopy(ALLOW)
		allow["limits"]["max_entries"] = 3
		self.assertFails(self.run_zip(build_zip(GOOD), allow), "entries exceed")

	def test_total_size_cap(self):
		allow = copy.deepcopy(ALLOW)
		allow["limits"]["max_total_bytes"] = 10
		self.assertFails(self.run_zip(build_zip(GOOD), allow), "uncompressed bytes exceed")

	def test_per_file_size_cap(self):
		allow = copy.deepcopy(ALLOW)
		allow["limits"]["max_file_bytes"] = 10
		self.assertFails(self.run_zip(build_zip(GOOD), allow), "exceed the per-file cap")

	def test_ratio_cap(self):
		members = self.good_plus(**{"MANIFEST.json": b"\0" * (4 * 1024 * 1024)})
		self.assertFails(self.run_zip(build_zip(members)), "compression ratio")

	def test_ratio_not_applied_to_small_files(self):
		members = self.good_plus(**{"MANIFEST.json": b"\0" * 100_000})
		self.assertEqual(self.run_zip(build_zip(members)), [])

	def test_synthetic_entry_with_zero_compressed_size(self):
		e = cc.Entry(f"{ROOT}/LICENSE.md", size=5_000_000, csize=0, head=lambda: TEXT)
		self.assertFails(cc.check_entries([e], ALLOW), "compression ratio")

	def test_head_read_failure_fails_closed(self):
		def boom():
			raise OSError("denied")

		e = cc.Entry(f"{ROOT}/LICENSE.md", size=5, csize=5, head=boom)
		self.assertFails(cc.check_entries([e], ALLOW), "cannot read the entry head")


@contextlib.contextmanager
def warnings_ignored():
	import warnings

	with warnings.catch_warnings():
		warnings.simplefilter("ignore")
		yield


class NeverExtracts(ContentCase):
	def test_zip_is_not_extracted(self):
		path = self.dir / "a.zip"
		path.write_bytes(build_zip(self.good_plus(**{"game.iso": TEXT})))
		before = sorted(os.listdir(self.dir))
		boom = mock.Mock(side_effect=AssertionError("extract called"))
		with mock.patch.object(zipfile.ZipFile, "extract", boom), mock.patch.object(zipfile.ZipFile, "extractall", boom):
			self.assertTrue(cc.check_target(path, ALLOW, "portable"))
		self.assertEqual(sorted(os.listdir(self.dir)), before)
		boom.assert_not_called()

	def test_only_head_bytes_are_read(self):
		reads = []

		orig_open = zipfile.ZipFile.open

		def spy_open(self, *a, **k):
			fh = orig_open(self, *a, **k)
			orig_read = fh.read

			def read(n=-1):
				reads.append(n)
				return orig_read(n)

			fh.read = read
			return fh

		path = self.dir / "a.zip"
		path.write_bytes(build_zip(GOOD))
		with mock.patch.object(zipfile.ZipFile, "open", spy_open):
			self.assertEqual(cc.check_target(path, ALLOW, "portable"), [])
		self.assertTrue(reads)
		self.assertTrue(all(n in (cc.HEAD_BYTES, cc.CHUNK) for n in reads), reads)

	def test_lying_directory_size_is_caught_without_writing(self):
		buf = io.BytesIO()
		with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as zf:
			zf.writestr(zipfile.ZipInfo(ROOT + "/"), b"")
			for name, data in GOOD.items():
				zf.writestr(f"{ROOT}/{name}", data if name != "LICENSE-MIT" else b"a" * 3_000_000)
			for info in zf.filelist:
				if info.filename.endswith("LICENSE-MIT"):
					info.file_size = 100
					info.compress_size = max(info.compress_size, 1)
		allow = copy.deepcopy(ALLOW)
		allow["limits"]["max_file_bytes"] = 1_000_000
		before = sorted(os.listdir(self.dir))
		findings = self.run_zip(buf.getvalue(), allow)
		self.assertFails(findings, "LICENSE-MIT", "declared size 100")
		self.assertEqual(sorted(os.listdir(self.dir)), before + ["a.zip"])

	def test_honest_zip_is_measured_equal(self):
		self.assertEqual(self.run_zip(build_zip(GOOD)), [])

	def test_directory_mode_is_read_only(self):
		stage = self.dir / "stage" / ROOT
		stage.mkdir(parents=True)
		for name, data in GOOD.items():
			(stage / name).write_bytes(data)
		snap = {p: (p.stat().st_mtime_ns, p.stat().st_size) for p in stage.rglob("*")}
		self.assertEqual(cc.check_target(stage.parent, ALLOW, "portable"), [])
		self.assertEqual({p: (p.stat().st_mtime_ns, p.stat().st_size) for p in stage.rglob("*")}, snap)
		self.assertEqual(sorted(os.listdir(stage.parent)), [ROOT])

	def test_directory_mode_finds_forbidden(self):
		stage = self.dir / "stage" / ROOT
		stage.mkdir(parents=True)
		for name, data in GOOD.items():
			(stage / name).write_bytes(data)
		(stage / "disc.iso").write_bytes(TEXT)
		(stage / "LICENSE-MIT").write_bytes(b"\x7fELF" + b"\0" * 12)
		findings = cc.check_target(stage.parent, ALLOW, "portable")
		self.assertFails(findings, "disc.iso", "ELF")

	def test_directory_symlink_fails(self):
		stage = self.dir / "stage" / ROOT
		stage.mkdir(parents=True)
		for name, data in GOOD.items():
			(stage / name).write_bytes(data)
		target = self.dir / "target"
		target.mkdir()
		link = stage / "link"
		try:
			os.symlink(target, link, target_is_directory=True)
		except OSError:
			# Without the symlink privilege on Windows, a junction needs none.
			subprocess.run(["cmd", "/c", "mklink", "/J", str(link), str(target)], check=True, capture_output=True)
		self.assertFails(cc.check_target(stage.parent, ALLOW, "portable"), "symbolic link")


class TreeMode(ContentCase):
	def make_repo(self, files):
		repo = self.dir / "repo"
		repo.mkdir()
		git(repo, "init", "-q", "-b", "main")
		for name, data in files.items():
			p = repo / name
			p.parent.mkdir(parents=True, exist_ok=True)
			p.write_bytes(data)
		git(repo, "add", "-A")
		return repo

	def test_clean_tree(self):
		repo = self.make_repo({"a.txt": TEXT, "docs/b.md": TEXT, "python-notes.md": TEXT})
		self.assertEqual(cc.check_target(repo, ALLOW, "tree"), [])

	def test_forbidden_names_in_tree(self):
		repo = self.make_repo({"a.txt": TEXT, "x/Game.ISO": TEXT, "y/scph10000.txt": TEXT, "z/m.pnach": TEXT})
		findings = cc.check_target(repo, ALLOW, "tree")
		self.assertFails(findings, "Game.ISO", "scph10000", "m.pnach")

	def test_untracked_files_are_not_scanned_and_nothing_opened(self):
		repo = self.make_repo({"a.txt": TEXT})
		(repo / "untracked.iso").write_bytes(TEXT)
		with mock.patch("builtins.open", side_effect=AssertionError("file opened")):
			self.assertEqual(cc.check_tree(repo, ALLOW, names=["a.txt"]), [])

	def test_exempt_path(self):
		allow = copy.deepcopy(ALLOW)
		allow["tree"]["allow_paths"] = ["docs/bios-policy.md"]
		self.assertEqual(cc.check_tree(self.dir, allow, names=["docs/bios-policy.md"]), [])
		self.assertTrue(cc.check_tree(self.dir, ALLOW, names=["docs/bios-policy.md"]))

	def test_not_a_git_repo(self):
		self.assertTrue(cc.check_tree(self.dir, ALLOW))

	def test_real_tree_is_clean(self):
		from helpers import REPO_ROOT

		self.assertEqual(cc.check_target(REPO_ROOT, ALLOW, "tree"), [])


if __name__ == "__main__":
	unittest.main()
