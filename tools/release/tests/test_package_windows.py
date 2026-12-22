import contextlib
import hashlib
import io
import json
import os
import pathlib
import shutil
import stat
import subprocess
import sys
import tempfile
import unittest
import zipfile

from exe_fixtures import make_pe
from helpers import RELEASE_DIR, REPO_ROOT, load

pw = load("package_windows")

VERSION = "1.2.3"
COMMIT = "0123456789abcdef0123456789abcdef01234567"
EPOCH = "1795887025"
PE = b"MZ" + b"\x90\x00" * 64
ROOT = f"reforgeon-{VERSION}"
FULL = sorted(
	["reforgeon.exe", "reforgeon-app.exe", "reforgeon-player.exe", "README-PORTABLE.txt", "LICENSE.md", "LICENSE-MIT", "LICENSE-APACHE",
	 "LICENSE-AGPL-3.0", "THIRD_PARTY_NOTICES.md", "THIRD_PARTY_LICENSES.txt", "SBOM.cdx.json", "MANIFEST.json"]
)


class PackageCase(unittest.TestCase):
	@classmethod
	def setUpClass(cls):
		cls.base = tempfile.TemporaryDirectory()
		base = pathlib.Path(cls.base.name)
		cls.sbom = base / "SBOM.cdx.json"
		env = dict(os.environ, SOURCE_DATE_EPOCH=EPOCH)
		res = subprocess.run(
			[sys.executable, "-I", str(RELEASE_DIR / "gen_sbom.py"), "--out", str(cls.sbom), "--commit", COMMIT],
			capture_output=True, text=True, env=env, check=False,
		)
		assert res.returncode == 0, res.stderr
		cls.licenses = base / "THIRD_PARTY_LICENSES.txt"
		cls.licenses.write_text("licence texts", encoding="utf-8")

	@classmethod
	def tearDownClass(cls):
		cls.base.cleanup()

	def setUp(self):
		self.tmp = tempfile.TemporaryDirectory()
		self.dir = pathlib.Path(self.tmp.name)
		self.target = self.dir / "target"
		self.target.mkdir()
		(self.target / "reforgeon.exe").write_bytes(make_pe(gui=False))
		(self.target / "reforgeon-app.exe").write_bytes(make_pe(gui=True))
		(self.target / "reforgeon-player.exe").write_bytes(make_pe(gui=True))
		self.out = self.dir / "dist"

	def tearDown(self):
		self.tmp.cleanup()

	def build(self, **kw):
		args = dict(version=VERSION, target_dir=self.target, out=self.out, sbom=self.sbom, licenses=self.licenses, commit=COMMIT, epoch=EPOCH,
					rustc="rustc 0.0.0 (test)", rustflags="", repo=REPO_ROOT)
		args.update(kw)
		return pw.package(**args)

	def names(self, zip_path):
		with zipfile.ZipFile(zip_path) as zf:
			return [i.filename for i in zf.infolist()]


class Layout(PackageCase):
	def test_layout_equals_the_documented_one(self):
		z = self.build()
		self.assertEqual(z.name, f"reforgeon-{VERSION}-windows-x64-portable.zip")
		self.assertEqual(self.names(z), [ROOT + "/"] + [f"{ROOT}/{n}" for n in FULL])

	def test_cli_only_when_no_gui(self):
		(self.target / "reforgeon-app.exe").unlink()
		z = self.build()
		names = [n.split("/", 1)[1] for n in self.names(z)[1:]]
		self.assertNotIn("reforgeon-app.exe", names)
		with zipfile.ZipFile(z) as zf:
			readme = zf.read(f"{ROOT}/README-PORTABLE.txt").decode()
			manifest = json.loads(zf.read(f"{ROOT}/MANIFEST.json"))
		self.assertIn("command line only", readme)
		self.assertFalse(manifest["build"]["gui_included"])

	def test_manifest_lists_every_file_but_itself(self):
		z = self.build()
		with zipfile.ZipFile(z) as zf:
			manifest = json.loads(zf.read(f"{ROOT}/MANIFEST.json"))
			self.assertEqual((manifest["schema_version"], manifest["version"], manifest["commit"]), (1, VERSION, COMMIT))
			listed = {f["path"] for f in manifest["files"]}
			self.assertEqual(listed, set(FULL) - {"MANIFEST.json"})
			for f in manifest["files"]:
				data = zf.read(f"{ROOT}/{f['path']}")
				self.assertEqual(f["size"], len(data))
				self.assertEqual(f["sha256"], hashlib.sha256(data).hexdigest())
			self.assertEqual(manifest["build"]["rustc"], "rustc 0.0.0 (test)")

	def test_readme_content(self):
		z = self.build()
		with zipfile.ZipFile(z) as zf:
			readme = zf.read(f"{ROOT}/README-PORTABLE.txt").decode()
		for needle in (
			"no administrator rights", "%LOCALAPPDATA%\\reforgeon", "--data-dir", "REFORGEON_DATA_DIR", "unsigned", "SmartScreen",
			f"tag v{VERSION}", COMMIT, "reforgeon-player.exe", "nothing else has to be installed",
		):
			self.assertIn(needle.lower(), readme.lower().replace("\n  ", " "), needle)
		res = subprocess.run(
			[sys.executable, "-I", str(RELEASE_DIR / "check_statements.py"), "--readme", str(REPO_ROOT / "README.md"), "--portable", str(self.dir / "r.txt")],
			capture_output=True, text=True, check=False,
		)
		self.assertEqual(res.returncode, 1)
		(self.dir / "r.txt").write_text(readme, encoding="utf-8")
		res = subprocess.run(
			[sys.executable, "-I", str(RELEASE_DIR / "check_statements.py"), "--readme", str(REPO_ROOT / "README.md"), "--portable", str(self.dir / "r.txt")],
			capture_output=True, text=True, check=False,
		)
		self.assertEqual(res.returncode, 0, res.stderr)

	def test_licence_files_are_copies_of_the_repository_files(self):
		z = self.build()
		with zipfile.ZipFile(z) as zf:
			for name in pw.LICENCE_FILES:
				self.assertEqual(zf.read(f"{ROOT}/{name}"), (REPO_ROOT / name).read_bytes(), name)

	def test_zip_entries_have_fixed_attributes(self):
		z = self.build()
		with zipfile.ZipFile(z) as zf:
			infos = zf.infolist()
			self.assertEqual(len({i.date_time for i in infos}), 1)
			self.assertEqual(infos[0].date_time[:3], (2026, 11, 28))
			for i in infos[1:]:
				self.assertEqual(stat.S_IMODE(i.external_attr >> 16), 0o644)
				self.assertEqual(i.compress_type, zipfile.ZIP_DEFLATED)
				self.assertEqual(i.extra, b"")
			self.assertEqual([i.filename for i in infos[1:]], sorted(i.filename for i in infos[1:]))

	def test_same_inputs_give_the_same_zip(self):
		first = self.build()
		h1 = hashlib.sha256(first.read_bytes()).hexdigest()
		os.utime(self.target / "reforgeon.exe", (1, 1))
		shutil.rmtree(self.out)
		second = self.build()
		self.assertEqual(h1, hashlib.sha256(second.read_bytes()).hexdigest())
		os.environ.pop("SOURCE_DATE_EPOCH", None)
		third = self.build(epoch="1795887026")
		self.assertNotEqual(h1, hashlib.sha256(third.read_bytes()).hexdigest())

	def test_early_epoch_is_clamped(self):
		z = self.build(epoch="0")
		with zipfile.ZipFile(z) as zf:
			self.assertEqual(zf.infolist()[0].date_time[0], 1980)

	def test_existing_zip_is_replaced(self):
		self.build()
		again = self.build()
		self.assertTrue(again.is_file())
		self.assertEqual(sorted(p.name for p in self.out.iterdir()), [again.name])

	def test_no_staging_left_behind(self):
		self.build()
		self.assertEqual([p.name for p in self.out.iterdir()], [f"reforgeon-{VERSION}-windows-x64-portable.zip"])


class Failures(PackageCase):
	def test_bad_version(self):
		for v in ("1.2", "v1.2.3", "1.2.3-rc1", "1.2.3\n"):
			with self.assertRaises(pw.PackageError, msg=v):
				self.build(version=v)

	def test_missing_cli(self):
		(self.target / "reforgeon.exe").unlink()
		with self.assertRaises(pw.PackageError):
			self.build()
		self.assertFalse(list(self.out.glob("*.zip")))

	def test_missing_sbom(self):
		with self.assertRaises(pw.PackageError) as cm:
			self.build(sbom=self.dir / "nope.json")
		self.assertIn("gen_sbom.py", str(cm.exception))

	def test_fake_exe_that_is_not_pe_fails_the_content_check(self):
		(self.target / "reforgeon.exe").write_bytes(b"#!/bin/sh\n")
		with self.assertRaises(pw.PackageError) as cm:
			self.build()
		self.assertIn("not a PE file", str(cm.exception))
		self.assertFalse(list(self.out.glob("*.zip")))

	def test_forbidden_content_in_a_licence_file_fails(self):
		repo = self.dir / "repo"
		repo.mkdir()
		for name in pw.LICENCE_FILES:
			(repo / name).write_text("text\n", encoding="utf-8")
		(repo / "LICENSE-MIT").write_bytes(b"\x7fELF" + b"\0" * 16)
		with self.assertRaises(pw.PackageError) as cm:
			self.build(repo=repo)
		self.assertIn("ELF", str(cm.exception))
		self.assertFalse(list(self.out.glob("*.zip")))

	def test_missing_licence_file(self):
		repo = self.dir / "repo"
		repo.mkdir()
		with self.assertRaises(pw.PackageError):
			self.build(repo=repo)


	def test_missing_licenses(self):
		with self.assertRaises(pw.PackageError) as cm:
			self.build(licenses=self.dir / "nope.txt")
		self.assertIn("gen_licenses.py", str(cm.exception))


class Helpers(unittest.TestCase):
	def test_rustflags_never_record_a_checkout_path(self):
		out = pw.sanitise_flags("-C opt-level=3 --remap-path-prefix=D:\\a\\repo\\repo=. --remap-path-prefix /home/u/x=.")
		self.assertNotIn("repo", out)
		self.assertNotIn("/home", out)
		self.assertIn("--remap-path-prefix=<checkout>=.", out)
		self.assertEqual(pw.sanitise_flags(""), "")

	def test_cli_usage_and_bad_input(self):
		with contextlib.redirect_stderr(io.StringIO()), contextlib.redirect_stdout(io.StringIO()):
			self.assertEqual(pw.main([]), 2)
			self.assertEqual(pw.main(["--version", "x", "--target-dir", "t", "--out", "o", "--commit", "abc"]), 1)


if __name__ == "__main__":
	unittest.main()
