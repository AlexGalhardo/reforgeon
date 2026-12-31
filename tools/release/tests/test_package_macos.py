import contextlib
import io
import json
import pathlib
import shutil
import stat
import sys
import tempfile
import unittest
import zipfile

from helpers import REPO_ROOT, load
from macos_fixtures import ARM64, X86_64, make_macho

pm = load("package_macos")
ccm = load("check_content_macos")

VERSION = pm.workspace_version()
COMMIT = "0123456789abcdef0123456789abcdef01234567"
EPOCH = "1795887025"
ROOT = f"reforgeon-{VERSION}"
APP = "REFORGEON.app"
ICON = REPO_ROOT / "docs" / "assets" / "brand" / "icon-512.png"
EXPECTED = sorted([
	f"{ROOT}/",
	f"{ROOT}/{APP}/",
	f"{ROOT}/{APP}/Contents/",
	f"{ROOT}/{APP}/Contents/MacOS/",
	f"{ROOT}/{APP}/Contents/MacOS/reforgeon-app",
	f"{ROOT}/{APP}/Contents/Resources/",
	f"{ROOT}/{APP}/Contents/Resources/AppIcon.icns",
	f"{ROOT}/{APP}/Contents/Resources/LICENSE-AGPL-3.0",
	f"{ROOT}/{APP}/Contents/Info.plist",
	f"{ROOT}/reforgeon",
	f"{ROOT}/README-MACOS.txt",
	f"{ROOT}/LICENSE.md",
	f"{ROOT}/LICENSE-MIT",
	f"{ROOT}/LICENSE-APACHE",
	f"{ROOT}/LICENSE-AGPL-3.0",
	f"{ROOT}/THIRD_PARTY_NOTICES.md",
	f"{ROOT}/THIRD_PARTY_LICENSES.txt",
	f"{ROOT}/SBOM.cdx.json",
	f"{ROOT}/MANIFEST.json",
])


class Base(unittest.TestCase):
	def setUp(self):
		self.tmp = tempfile.TemporaryDirectory()
		self.base = pathlib.Path(self.tmp.name)
		self.target = self.base / "release"
		self.target.mkdir()
		self.write_binaries()
		self.sbom = self.base / "SBOM.cdx.json"
		self.sbom.write_text(json.dumps({"bomFormat": "CycloneDX", "specVersion": "1.5"}), encoding="utf-8")
		self.licenses = self.base / "THIRD_PARTY_LICENSES.txt"
		self.licenses.write_text("licence texts", encoding="utf-8")
		self.out = self.base / "dist"

	def tearDown(self):
		self.tmp.cleanup()

	def write_binaries(self, cli=None, app=None):
		(self.target / "reforgeon").write_bytes(cli if cli is not None else make_macho())
		(self.target / "reforgeon-app").write_bytes(app if app is not None else make_macho(size=8192))

	def build(self, **kw):
		args = dict(
			version=VERSION, target_dir=self.target, out=self.out, sbom=self.sbom, licenses=self.licenses,
			commit=COMMIT, epoch=EPOCH, rustc="rustc 1.100.1", icon_png=ICON,
		)
		args.update(kw)
		return pm.package(**args)


class PackageCase(Base):
	def test_the_archive_has_the_exact_entries_names_and_modes(self):
		path = self.build()
		self.assertEqual(path.name, f"reforgeon-{VERSION}-macos-arm64-portable.zip")
		with zipfile.ZipFile(path) as zf:
			self.assertEqual(sorted(zf.namelist()), EXPECTED)
			for info in zf.infolist():
				mode = (info.external_attr >> 16) & 0xFFFF
				self.assertEqual(info.create_system, 3)
				if info.is_dir():
					self.assertEqual(stat.S_IMODE(mode), 0o755, info.filename)
				elif info.filename.endswith(("/reforgeon", "/reforgeon-app")):
					self.assertEqual(stat.S_IMODE(mode), 0o755, info.filename)
				else:
					self.assertEqual(stat.S_IMODE(mode), 0o644, info.filename)
				self.assertFalse(stat.S_ISLNK(mode))

	def test_two_builds_are_byte_identical(self):
		first = self.build().read_bytes()
		second = self.build(out=self.base / "again").read_bytes()
		self.assertEqual(first, second)

	def test_the_manifest_names_every_file_with_hash_mode_and_the_ad_hoc_claim(self):
		with zipfile.ZipFile(self.build()) as zf:
			doc = json.loads(zf.read(f"{ROOT}/MANIFEST.json"))
		self.assertEqual(doc["target"], "arm64-apple-darwin")
		self.assertEqual(doc["minimum_macos"], "11.0")
		self.assertEqual(doc["signing"], "ad hoc, not notarised")
		self.assertFalse(doc["build"]["bundle_sealed"])
		paths = [f["path"] for f in doc["files"]]
		self.assertEqual(paths, sorted(paths))
		self.assertEqual(len(paths), len(EXPECTED) - 6)
		self.assertNotIn("MANIFEST.json", paths)

	def test_info_plist_icon_and_readme_come_out_right(self):
		import plistlib
		with zipfile.ZipFile(self.build()) as zf:
			plist = plistlib.loads(zf.read(f"{ROOT}/{APP}/Contents/Info.plist"))
			icns = zf.read(f"{ROOT}/{APP}/Contents/Resources/AppIcon.icns")
			readme = zf.read(f"{ROOT}/README-MACOS.txt").decode("utf-8")
		self.assertEqual(plist["CFBundleIdentifier"], "io.github.alexgalhardo.reforgeon")
		self.assertEqual(plist["CFBundleShortVersionString"], VERSION)
		self.assertEqual(plist["LSMinimumSystemVersion"], "11.0")
		self.assertIs(plist["NSHighResolutionCapable"], True)
		self.assertEqual(ccm.icns_problems(icns), [])
		self.assertTrue(icns.endswith(ICON.read_bytes()))
		for word in ("EXPERIMENTAL, UNTESTED ON REAL HARDWARE", "NOT notarised", "Open Anyway", "11.0", f"v{VERSION}", COMMIT):
			self.assertIn(word, readme)
		self.assertNotIn("master-disable", readme)
		self.assertNotIn("supported release", readme.replace("not a supported release", ""))

	def test_refusals(self):
		cases = {
			"wrong cpu": dict(cli=make_macho(cpu=X86_64)),
			"unsigned": dict(app=make_macho(signature=None)),
			"old minimum": dict(app=make_macho(minos=(10, 15, 0))),
			"elf as a binary": dict(cli=b"\x7fELF" + b"\x00" * 100),
			"pe as a binary": dict(app=b"MZ" + b"\x00" * 100),
			"identity signature": dict(app=make_macho(signature="identity")),
			"certificate": dict(app=make_macho(signature="certificate")),
			"library": dict(app=make_macho(filetype=6)),
		}
		for label, binaries in cases.items():
			self.write_binaries(**binaries)
			with self.assertRaises(pm.PackageError, msg=label):
				self.build()
			self.assertEqual(list(self.out.glob("*.zip")) if self.out.exists() else [], [], label)

	def test_other_refusals(self):
		with self.assertRaises(pm.PackageError):
			self.build(version="9.9.9")
		with self.assertRaises(pm.PackageError):
			self.build(version="1.2")
		with self.assertRaises(pm.PackageError):
			self.build(sbom=self.base / "missing.json")
		with self.assertRaises(pm.PackageError):
			self.build(licenses=self.base / "missing.txt")
		with self.assertRaises(pm.PackageError):
			self.build(arch="ppc")
		(self.target / "reforgeon").unlink()
		with self.assertRaises(pm.PackageError):
			self.build()

	def test_a_wrong_icon_is_refused(self):
		small = self.base / "small.png"
		small.write_bytes(ICON.read_bytes()[:8] + b"\x00\x00\x00\x0dIHDR" + b"\x00\x00\x01\x00\x00\x00\x01\x00" + b"\x00" * 20)
		with self.assertRaises(pm.PackageError):
			self.build(icon_png=small)
		junk = self.base / "junk.png"
		junk.write_bytes(b"not a png at all, just text" * 4)
		with self.assertRaises(pm.PackageError):
			self.build(icon_png=junk)

	def test_an_intel_build_needs_signing_and_signing_needs_macos(self):
		self.write_binaries(cli=make_macho(cpu=X86_64, signature=None), app=make_macho(cpu=X86_64, signature=None))
		with self.assertRaises(pm.PackageError) as ctx:
			self.build(arch="x86_64")
		self.assertIn("--adhoc-sign", str(ctx.exception))
		if sys.platform != "darwin":
			with self.assertRaises(pm.PackageError) as ctx:
				self.build(arch="x86_64", sign=True)
			self.assertIn("needs macOS", str(ctx.exception))

	def test_an_intel_binary_is_refused_for_arm64_and_the_reverse(self):
		self.write_binaries(cli=make_macho(cpu=X86_64), app=make_macho(cpu=X86_64))
		with self.assertRaises(pm.PackageError):
			self.build()

	def test_the_icns_writer(self):
		icns = pm.make_icns(ICON.read_bytes())
		self.assertEqual(icns[:4], b"icns")
		self.assertEqual(int.from_bytes(icns[4:8], "big"), len(icns))
		self.assertEqual(icns[8:12], b"ic09")

	def test_the_version_comes_from_the_workspace(self):
		self.assertRegex(VERSION, r"^[0-9]+\.[0-9]+\.[0-9]+$")
		text = (REPO_ROOT / "Cargo.toml").read_text(encoding="utf-8")
		self.assertIn(f'version = "{VERSION}"', text)


class CliCase(Base):
	def run_main(self, args):
		out, err = io.StringIO(), io.StringIO()
		with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
			code = pm.main(args)
		return code, out.getvalue(), err.getvalue()

	def base_args(self):
		return [
			"--version", VERSION, "--target-dir", str(self.target), "--out", str(self.out),
			"--sbom", str(self.sbom), "--licenses", str(self.licenses), "--commit", COMMIT,
		]

	def test_success_and_failure_exit_codes(self):
		import os
		os.environ["SOURCE_DATE_EPOCH"] = EPOCH
		try:
			code, out, err = self.run_main(self.base_args())
			self.assertEqual((code, err), (0, ""))
			self.assertIn(f"reforgeon-{VERSION}-macos-arm64-portable.zip", out)
			# synthetic binaries: codesign refuses them on macOS, and elsewhere there is no codesign
			self.assertEqual(self.run_main(self.base_args() + ["--adhoc-sign"])[0], 1)
			shutil.rmtree(self.out)
			self.write_binaries(cli=make_macho(cpu=X86_64))
			code, _, err = self.run_main(self.base_args())
			self.assertEqual(code, 1)
			self.assertIn("package_macos:", err)
			self.assertEqual(self.run_main([])[0], 2)
			self.assertEqual(self.run_main(self.base_args() + ["--arch", "ppc"])[0], 2)
			self.assertEqual(self.run_main(self.base_args()[:-1] + ["not-a-commit"])[0], 1)
		finally:
			os.environ.pop("SOURCE_DATE_EPOCH", None)


class BundleIdentifier(unittest.TestCase):
	def test_package_constant_and_allow_list_hold_the_same_proposed_value(self):
		import tomllib
		allow = tomllib.loads((REPO_ROOT / "tools" / "release" / "allowlist_macos.toml").read_text(encoding="utf-8"))
		self.assertEqual(pm.BUNDLE_ID, allow["macos"]["bundle_id"])
		self.assertEqual(pm.BUNDLE_ID, "io.github.alexgalhardo.reforgeon")


if __name__ == "__main__":
	unittest.main()
