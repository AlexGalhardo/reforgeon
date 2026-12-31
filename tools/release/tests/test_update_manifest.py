import contextlib
import hashlib
import io
import json
import os
import pathlib
import shutil
import tempfile
import unittest
import zipfile

from exe_fixtures import make_pe
from helpers import REPO_ROOT, load

gm = load("gen_update_manifest")
pw = load("package_windows")

VERSION = "1.2.3"
TAG = "v1.2.3"
COMMIT = "0123456789abcdef0123456789abcdef01234567"
EPOCH = "1795887025"
PE = b"MZ" + b"\x90\x00" * 64
ROOT = f"reforgeon-{VERSION}"
ZIP_NAME = f"reforgeon-{VERSION}-windows-x64-portable.zip"


def sha(data):
	return hashlib.sha256(data).hexdigest()


def write_zip(path, layout, root=ROOT):
	"""layout: name -> bytes. Plain deterministic zip."""
	with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as zf:
		zf.writestr(zipfile.ZipInfo(root + "/", (2026, 11, 28, 0, 0, 0)), b"")
		for name in sorted(layout):
			zf.writestr(zipfile.ZipInfo(f"{root}/{name}", (2026, 11, 28, 0, 0, 0)), layout[name])


def write_sums(directory, names):
	lines = "".join(f"{sha((directory / n).read_bytes())}  {n}\n" for n in sorted(names))
	(directory / "SHA256SUMS").write_text(lines, encoding="utf-8", newline="")


class Base(unittest.TestCase):
	@classmethod
	def setUpClass(cls):
		cls.base = tempfile.TemporaryDirectory()
		base = pathlib.Path(cls.base.name)
		target = base / "target"
		target.mkdir()
		(target / "reforgeon.exe").write_bytes(make_pe(gui=False))
		(target / "reforgeon-app.exe").write_bytes(make_pe(gui=True))
		(target / "reforgeon-player.exe").write_bytes(make_pe(gui=True))
		(base / "SBOM.cdx.json").write_text("{}\n", encoding="utf-8")
		(base / "THIRD_PARTY_LICENSES.txt").write_text("licences\n", encoding="utf-8")
		out = base / "built"
		zip_path = pw.package(VERSION, target, out, base / "SBOM.cdx.json", base / "THIRD_PARTY_LICENSES.txt", COMMIT, EPOCH, "rustc test", "", REPO_ROOT)
		with zipfile.ZipFile(zip_path) as zf:
			cls.layout = {i.filename.split("/", 1)[1]: zf.read(i) for i in zf.infolist() if not i.is_dir()}

	@classmethod
	def tearDownClass(cls):
		cls.base.cleanup()

	def setUp(self):
		self.tmp = tempfile.TemporaryDirectory()
		self.dir = pathlib.Path(self.tmp.name)
		self.zip = self.dir / ZIP_NAME
		write_zip(self.zip, self.layout)
		(self.dir / "SBOM.cdx.json").write_text("{}\n", encoding="utf-8")
		(self.dir / "RELEASE_NOTES.md").write_text("notes\n", encoding="utf-8")
		self.resum()

	def tearDown(self):
		self.tmp.cleanup()

	def resum(self):
		write_sums(self.dir, [ZIP_NAME, "SBOM.cdx.json", "RELEASE_NOTES.md"])

	def build(self, **kw):
		args = dict(zip_path=self.zip, sums_path=self.dir / "SHA256SUMS", tag=TAG, minimum_version="1.0.0", platform="windows-x64", epoch=EPOCH)
		args.update(kw)
		return gm.build_manifest(**args)

	def fails(self, needle, **kw):
		with self.assertRaises(gm.ManifestError) as cm:
			self.build(**kw)
		self.assertIn(needle, str(cm.exception))

	def rewrite(self, layout, resum=True):
		write_zip(self.zip, layout)
		if resum:
			self.resum()


class Good(Base):
	def test_fields(self):
		m = self.build()
		self.assertEqual((m["schema_version"], m["product"], m["platform"], m["version"], m["minimum_version"]), (1, "reforgeon", "windows-x64", VERSION, "1.0.0"))
		self.assertEqual(m["released_at"], "2026-11-28T17:30:25Z")
		self.assertEqual(m["artefact"], {
			"name": ZIP_NAME,
			"url": f"https://github.com/AlexGalhardo/reforgeon/releases/download/{TAG}/{ZIP_NAME}",
			"size": self.zip.stat().st_size,
			"sha256": sha(self.zip.read_bytes()),
		})
		self.assertNotIn("revoked_key_ids", m)
		self.assertEqual(gm.validate_shape(m), [])

	def test_files_are_measured_from_the_zip(self):
		m = self.build()
		names = [f["name"] for f in m["files"]]
		self.assertEqual(names, sorted(names))
		self.assertEqual(len(names), 12)
		self.assertIn("MANIFEST.json", names)
		self.assertIn("THIRD_PARTY_LICENSES.txt", names)
		for f in m["files"]:
			data = self.layout[f["name"]]
			self.assertEqual((f["size"], f["sha256"]), (len(data), sha(data)))

	def test_byte_stable(self):
		a = gm.serialise(self.build())
		write_zip(self.zip, self.layout)
		b = gm.serialise(self.build())
		self.assertEqual(a, b)
		self.assertTrue(a.endswith("}\n"))
		self.assertNotIn("\r", a)
		self.assertLessEqual(len(a.encode()), gm.MAX_MANIFEST_BYTES)

	def test_revoked_ids_are_sorted_and_unique(self):
		m = self.build(revoked_ids=["BBBBBBBBBBBBBBBB", "AAAAAAAAAAAAAAAA", "BBBBBBBBBBBBBBBB"])
		self.assertEqual(m["revoked_key_ids"], ["AAAAAAAAAAAAAAAA", "BBBBBBBBBBBBBBBB"])

	def test_minimum_equal_to_version_is_fine(self):
		self.assertEqual(self.build(minimum_version=VERSION)["minimum_version"], VERSION)


class Refusals(Base):
	def test_tag_shapes(self):
		for tag in ("1.2.3", "v1.2", "v01.2.3", "v1.2.3-rc.1", "v10000.0.0", "v1.2.3\n", "v1.2.3 "):
			self.fails("is not vX.Y.Z", tag=tag)

	def test_tag_disagrees_with_the_archive(self):
		self.fails("is not reforgeon-1.2.4-windows-x64-portable.zip", tag="v1.2.4")

	def test_minimum_version(self):
		self.fails("above the release version", minimum_version="1.2.4")
		for bad in ("1.2", "01.0.0", "1.0.0-rc", "x", ""):
			self.fails("is not X.Y.Z", minimum_version=bad)

	def test_platform_and_epoch_and_revoked(self):
		self.fails("lower-case identifier", platform="Windows X64")
		self.fails("lower-case identifier", platform="a/b")
		self.fails("epoch", epoch="soon")
		self.fails("16 upper-case hex", revoked_ids=["abc"])
		self.fails("16 upper-case hex", revoked_ids=["aaaaaaaaaaaaaaaa"])

	def test_wrong_archive_name(self):
		wrong = self.dir / "reforgeon-1.2.3-windows-x64.zip"
		shutil.copyfile(self.zip, wrong)
		self.fails("is not reforgeon-1.2.3-windows-x64-portable.zip", zip_path=wrong)

	def test_changed_hash(self):
		data = bytearray(self.zip.read_bytes())
		data[40] ^= 0xFF
		self.zip.write_bytes(bytes(data))
		self.fails("does not match its checksum")

	def test_missing_sum_entries(self):
		write_sums(self.dir, ["SBOM.cdx.json"])
		self.fails("is not listed")
		(self.dir / "SHA256SUMS").unlink()
		self.fails("cannot read SHA256SUMS")

	def test_listed_file_missing_or_wrong(self):
		(self.dir / "RELEASE_NOTES.md").unlink()
		self.fails("is listed in SHA256SUMS but is missing")
		(self.dir / "RELEASE_NOTES.md").write_text("changed\n", encoding="utf-8")
		self.fails("does not match its checksum")

	def test_malformed_sums(self):
		digest = sha(self.zip.read_bytes())
		cases = [
			f"{digest} {ZIP_NAME}\n",
			f"{digest}  {ZIP_NAME}",
			f"{digest}  {ZIP_NAME}\r\n",
			f"{digest}  sub/{ZIP_NAME}\n",
			f"{digest}  {ZIP_NAME}\n{digest}  {ZIP_NAME}\n",
			"",
		]
		for text in cases:
			(self.dir / "SHA256SUMS").write_bytes(text.encode())
			with self.assertRaises(gm.ManifestError, msg=repr(text)):
				self.build()

	def test_oversize_artefact(self):
		orig = gm.MAX_ARTEFACT_BYTES
		gm.MAX_ARTEFACT_BYTES = 1000
		try:
			self.fails("zero or above")
		finally:
			gm.MAX_ARTEFACT_BYTES = orig

	def test_missing_file_in_the_layout(self):
		layout = {k: v for k, v in self.layout.items() if k != "reforgeon-app.exe"}
		self.rewrite(layout)
		self.fails("differ from the layout")

	def test_forbidden_file_stops_before_anything_else(self):
		layout = dict(self.layout, **{"game.iso": b"x"})
		self.rewrite(layout)
		self.fails("content check failed")

	def test_not_a_zip(self):
		self.zip.write_bytes(b"not a zip")
		self.resum()
		self.fails("content check failed")

	def test_inner_manifest_mismatch(self):
		inner = json.loads(self.layout["MANIFEST.json"])
		inner["files"][0]["sha256"] = "0" * 64
		self.rewrite(dict(self.layout, **{"MANIFEST.json": json.dumps(inner).encode()}))
		self.fails("does not match the measured file")

	def test_inner_manifest_version_and_shape(self):
		inner = json.loads(self.layout["MANIFEST.json"])
		inner2 = dict(inner, version="9.9.9")
		self.rewrite(dict(self.layout, **{"MANIFEST.json": json.dumps(inner2).encode()}))
		self.fails("says version '9.9.9'")
		inner3 = dict(inner, files=inner["files"][:-1])
		self.rewrite(dict(self.layout, **{"MANIFEST.json": json.dumps(inner3).encode()}))
		self.fails("file list differs")
		inner4 = dict(inner, files=[dict(f, extra=1) for f in inner["files"]])
		self.rewrite(dict(self.layout, **{"MANIFEST.json": json.dumps(inner4).encode()}))
		self.fails("unexpected fields")
		self.rewrite(dict(self.layout, **{"MANIFEST.json": b"not json"}))
		self.fails("not valid JSON")

	def test_inner_manifest_not_the_trust_source(self):
		# a tampered executable with a matching inner manifest is still measured as it is
		layout = dict(self.layout, **{"reforgeon.exe": make_pe(gui=False) + b"tampered"})
		inner = json.loads(self.layout["MANIFEST.json"])
		for f in inner["files"]:
			if f["path"] == "reforgeon.exe":
				f["size"], f["sha256"] = len(layout["reforgeon.exe"]), sha(layout["reforgeon.exe"])
		layout["MANIFEST.json"] = json.dumps(inner).encode()
		self.rewrite(layout)
		m = self.build()
		entry = next(f for f in m["files"] if f["name"] == "reforgeon.exe")
		self.assertEqual(entry["sha256"], sha(layout["reforgeon.exe"]))

	def test_empty_executable(self):
		self.rewrite(dict(self.layout, **{"reforgeon.exe": b""}))
		self.fails("not a PE file")

	def test_wrong_root_directory(self):
		write_zip(self.zip, self.layout, root="reforgeon-9.9.9")
		self.resum()
		self.fails("unexpected directory entry")

	def test_serialise_cap(self):
		m = self.build()
		m["files"] = m["files"] * 100
		with self.assertRaises(gm.ManifestError):
			gm.serialise(m)

	def test_shape_validator_catches_problems(self):
		m = self.build()
		self.assertTrue(gm.validate_shape(dict(m, extra=1)))
		self.assertTrue(gm.validate_shape(dict(m, product="x")))
		self.assertTrue(gm.validate_shape(dict(m, released_at="soon")))
		self.assertTrue(gm.validate_shape(dict(m, artefact=dict(m["artefact"], sha256="x"))))


class Comments(unittest.TestCase):
	def test_distinct_comments(self):
		self.assertEqual(gm.manifest_trusted_comment("windows-x64", "1.2.3"), "reforgeon update windows-x64 1.2.3")
		self.assertEqual(gm.sums_trusted_comment("1.2.3"), "reforgeon sha256sums 1.2.3")
		self.assertNotEqual(gm.manifest_trusted_comment("windows-x64", "1.2.3"), gm.sums_trusted_comment("1.2.3"))

	def test_cli_comment(self):
		out = io.StringIO()
		with contextlib.redirect_stdout(out):
			self.assertEqual(gm.main(["comment", "manifest", "--version", "1.2.3"]), 0)
			self.assertEqual(gm.main(["comment", "sums", "--version", "1.2.3"]), 0)
		self.assertEqual(out.getvalue().splitlines(), ["reforgeon update windows-x64 1.2.3", "reforgeon sha256sums 1.2.3"])
		with contextlib.redirect_stderr(io.StringIO()):
			self.assertEqual(gm.main(["comment", "manifest", "--version", "1.2"]), 1)
			self.assertEqual(gm.main(["comment", "bogus", "--version", "1.2.3"]), 2)


class Cli(Base):
	def test_cli_writes_the_same_bytes_twice_and_fails_closed(self):
		out1, out2 = self.dir / "o" / "a.json", self.dir / "b.json"
		args = ["manifest", "--zip", str(self.zip), "--sums", str(self.dir / "SHA256SUMS"), "--tag", TAG, "--minimum-version", "1.0.0", "--released-at-epoch", EPOCH]
		with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
			self.assertEqual(gm.main(args + ["--out", str(out1)]), 0)
			self.assertEqual(gm.main(args + ["--out", str(out2)]), 0)
			self.assertEqual(out1.read_bytes(), out2.read_bytes())
			(self.dir / "SHA256SUMS").write_text("", encoding="utf-8")
			bad = self.dir / "c.json"
			self.assertEqual(gm.main(args + ["--out", str(bad)]), 1)
			self.assertFalse(bad.exists())
			self.assertEqual(gm.main([]), 2)
		parsed = json.loads(out1.read_text(encoding="utf-8"))
		self.assertEqual(parsed["version"], VERSION)
		self.assertEqual(gm.validate_shape(parsed), [])

	def test_example_manifest_file_parses_with_the_validator(self):
		example = pathlib.Path(__file__).resolve().parent / "update_manifest_example.json"
		manifest = json.loads(example.read_text(encoding="utf-8"))
		self.assertEqual(gm.validate_shape(manifest), [])
		self.assertEqual(len(manifest["files"]), 12)
		self.assertEqual(sorted(f["name"] for f in manifest["files"]), sorted(gm.expected_files(gm.HERE / "allowlist.toml")))
		self.assertEqual(gm.serialise(manifest), example.read_text(encoding="utf-8"))


if __name__ == "__main__":
	unittest.main()
