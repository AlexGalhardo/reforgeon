import contextlib
import gzip
import io
import json
import pathlib
import stat
import tarfile
import tempfile
import unittest
import zipfile

from exe_fixtures import make_elf, make_pe
from helpers import load

pp = load("package_portable")
cp = load("check_content_portable")
cc = load("check_content")

VERSION = pp.workspace_version()
COMMIT = "0123456789abcdef0123456789abcdef01234567"
EPOCH = "1795887025"
ROOT = f"reforgeon-{VERSION}"
COMMON = ["LICENSE.md", "LICENSE-MIT", "LICENSE-APACHE", "LICENSE-AGPL-3.0", "THIRD_PARTY_NOTICES.md",
		  "THIRD_PARTY_LICENSES.txt", "SBOM.cdx.json", "MANIFEST.json"]
TARGETS = pp.load_targets()["targets"]


def programs(name):
	t = TARGETS[name]
	cpu_code = {"x64": (0x8664, 62), "arm64": (0xAA64, 183)}[t["cpu"]]
	if t["exe_kind"] == "pe":
		return {exe: make_pe(machine=cpu_code[0], gui=exe == "reforgeon-app.exe") for exe in t["executables"]}
	return {exe: make_elf(machine=cpu_code[1]) for exe in t["executables"]}


class Base(unittest.TestCase):
	def setUp(self):
		self.tmp = tempfile.TemporaryDirectory()
		self.base = pathlib.Path(self.tmp.name)
		self.target_dir = self.base / "release"
		self.target_dir.mkdir()
		self.sbom = self.base / "SBOM.cdx.json"
		self.sbom.write_text(json.dumps({"bomFormat": "CycloneDX"}), encoding="utf-8")
		self.licenses = self.base / "THIRD_PARTY_LICENSES.txt"
		self.licenses.write_text("texts", encoding="utf-8")

	def tearDown(self):
		self.tmp.cleanup()

	def write_programs(self, name, **override):
		for exe, data in {**programs(name), **override}.items():
			(self.target_dir / exe).write_bytes(data)

	def build(self, name, out=None, **kw):
		return pp.package(
			name, kw.pop("version", VERSION), self.target_dir, out or self.base / "dist", self.sbom, self.licenses,
			COMMIT, EPOCH, "rustc 1.100.1", **kw,
		)


def entries(path, name):
	if TARGETS[name]["format"] == "zip":
		with zipfile.ZipFile(path) as zf:
			return {i.filename: ((i.external_attr >> 16) & 0xFFFF, zf.read(i) if not i.is_dir() else b"") for i in zf.infolist()}
	with tarfile.open(path, "r:gz") as tf:
		return {m.name + ("/" if m.isdir() else ""): (m.mode, tf.extractfile(m).read() if m.isreg() else b"") for m in tf.getmembers()}


class PackageCase(Base):
	def test_each_target_has_the_exact_entries_names_and_modes(self):
		for name, t in sorted(TARGETS.items()):
			if t["packager"] != "package_portable.py":
				continue
			with self.subTest(name):
				self.write_programs(name)
				path = self.build(name)
				self.assertEqual(path.name, t["asset"].format(version=VERSION))
				got = entries(path, name)
				want = {f"{ROOT}/"} | {f"{ROOT}/{f}" for f in t["executables"] + [t["readme"]] + COMMON}
				self.assertEqual(set(got), want)
				for entry, (mode, _) in got.items():
					if entry.endswith("/"):
						self.assertEqual(stat.S_IMODE(mode), 0o755)
					elif t["os"] == "linux" and entry.rsplit("/", 1)[1] in t["executables"]:
						self.assertEqual(stat.S_IMODE(mode), 0o755, entry)
					else:
						self.assertEqual(stat.S_IMODE(mode), 0o644, entry)

	def test_two_builds_are_byte_identical(self):
		for name in ("windows-arm64", "linux-x64", "linux-arm64"):
			with self.subTest(name):
				self.write_programs(name)
				first = self.build(name).read_bytes()
				second = self.build(name, out=self.base / "again").read_bytes()
				self.assertEqual(first, second)

	def test_a_tar_gz_carries_no_name_time_owner_or_link(self):
		self.write_programs("linux-arm64")
		path = self.build("linux-arm64")
		raw = path.read_bytes()
		self.assertEqual(raw[:2], b"\x1f\x8b")
		self.assertEqual(raw[4:8], b"\x00\x00\x00\x00")  # gzip mtime
		self.assertEqual(raw[3] & 0x08, 0)  # no file name in the header
		with tarfile.open(path, "r:gz") as tf:
			for m in tf.getmembers():
				self.assertEqual((m.uid, m.gid, m.uname, m.gname), (0, 0, "", ""))
				self.assertTrue(m.isreg() or m.isdir())
				self.assertEqual(m.mtime, int(EPOCH))

	def test_the_manifest_and_the_readme(self):
		for name in ("windows-arm64", "linux-x64"):
			with self.subTest(name):
				self.write_programs(name)
				t = TARGETS[name]
				got = entries(self.build(name), name)
				manifest = json.loads(got[f"{ROOT}/MANIFEST.json"][1])
				self.assertEqual(manifest["target"], t["triple"])
				self.assertEqual(manifest["signing"], "unsigned")
				self.assertNotIn("MANIFEST.json", [f["path"] for f in manifest["files"]])
				text = got[f"{ROOT}/{t['readme']}"][1].decode("utf-8")
				for word in ("EXPERIMENTAL, UNTESTED ON REAL HARDWARE", f"v{VERSION}", COMMIT, "games"):
					self.assertIn(word, text)
				if t["os"] == "linux":
					self.assertIn(pp.glibc_floor(), text)

	def test_refusals(self):
		cases = {
			("windows-arm64", "x64 program"): {"reforgeon.exe": make_pe(machine=0x8664)},
			("windows-arm64", "elf program"): {"reforgeon-app.exe": make_elf(machine=183)},
			("windows-arm64", "dll"): {"reforgeon.exe": make_pe(machine=0xAA64, dll=True)},
			("linux-x64", "arm program"): {"reforgeon": make_elf(machine=183)},
			("linux-x64", "pe program"): {"reforgeon-app": make_pe()},
			("linux-arm64", "x64 program"): {"reforgeon-app": make_elf(machine=62)},
			("linux-arm64", "32 bit"): {"reforgeon": make_elf(machine=183, cls=1)},
			("linux-arm64", "not a program"): {"reforgeon": b"#!/bin/sh\necho hi\n"},
		}
		for (name, label), override in cases.items():
			with self.subTest(f"{name} {label}"):
				self.write_programs(name, **override)
				with self.assertRaises(pp.PackageError):
					self.build(name)
				self.assertEqual(list((self.base / "dist").glob("*")) if (self.base / "dist").exists() else [], [])

	def test_other_refusals(self):
		self.write_programs("linux-x64")
		with self.assertRaises(pp.PackageError):
			self.build("linux-x64", version="9.9.9")
		with self.assertRaises(pp.PackageError):
			self.build("macos-arm64")
		with self.assertRaises(pp.PackageError):
			self.build("windows-x64")
		(self.target_dir / "reforgeon-app").unlink()
		with self.assertRaises(pp.PackageError):
			self.build("linux-x64")
		self.write_programs("linux-x64")
		self.sbom.unlink()
		with self.assertRaises(pp.PackageError):
			self.build("linux-x64")

	def test_the_glibc_floor_file_is_a_number(self):
		self.assertRegex(pp.glibc_floor(), r"^[0-9]+\.[0-9]+$")
		bad = self.base / "g.txt"
		bad.write_text("two point three five", encoding="utf-8")
		with self.assertRaises(pp.PackageError):
			pp.glibc_floor(bad)


def quiet(args):
	with contextlib.redirect_stderr(io.StringIO()), contextlib.redirect_stdout(io.StringIO()):
		return cp.main(args)


def run_check(path, name):
	err = io.StringIO()
	with contextlib.redirect_stderr(err), contextlib.redirect_stdout(io.StringIO()):
		code = cp.main([str(path), "--target", name])
	return code, err.getvalue()


def rewrite_zip(src, dst, mutate):
	with zipfile.ZipFile(src) as zf:
		items = [[i.filename, zf.read(i) if not i.is_dir() else b"", (i.external_attr >> 16) & 0xFFFF] for i in zf.infolist()]
	items = mutate(items) or items
	with zipfile.ZipFile(dst, "w", zipfile.ZIP_DEFLATED) as out:
		for name, data, mode in items:
			info = zipfile.ZipInfo(name, (2026, 11, 28, 0, 0, 0))
			info.create_system = 3
			info.external_attr = mode << 16
			out.writestr(info, data)


def rewrite_tar(src, dst, mutate):
	with tarfile.open(src, "r:gz") as tf:
		items = [[m.name, tf.extractfile(m).read() if m.isreg() else b"", m.mode, tarfile.DIRTYPE if m.isdir() else tarfile.REGTYPE,
				  m.uid, m.gid, m.uname, m.gname, ""] for m in tf.getmembers()]
	items = mutate(items) or items
	raw = io.BytesIO()
	with tarfile.open(fileobj=raw, mode="w", format=tarfile.USTAR_FORMAT) as out:
		for name, data, mode, kind, uid, gid, uname, gname, link in items:
			info = tarfile.TarInfo(name)
			info.type, info.mode, info.uid, info.gid, info.uname, info.gname = kind, mode, uid, gid, uname, gname
			info.size = len(data) if kind == tarfile.REGTYPE else 0
			info.linkname = link
			out.addfile(info, io.BytesIO(data) if kind == tarfile.REGTYPE else None)
	with open(dst, "wb") as fh, gzip.GzipFile(filename="", fileobj=fh, mode="wb", mtime=0) as gz:
		gz.write(raw.getvalue())


class CheckCase(Base):
	@classmethod
	def setUpClass(cls):
		cls.shared = tempfile.TemporaryDirectory()
		base = pathlib.Path(cls.shared.name)
		target = base / "release"
		target.mkdir()
		sbom = base / "SBOM.cdx.json"
		sbom.write_text(json.dumps({"bomFormat": "CycloneDX"}), encoding="utf-8")
		lic = base / "THIRD_PARTY_LICENSES.txt"
		lic.write_text("texts", encoding="utf-8")
		cls.good = {}
		for name in ("windows-arm64", "linux-x64"):
			for exe, data in programs(name).items():
				(target / exe).write_bytes(data)
			cls.good[name] = pp.package(name, VERSION, target, base / name, sbom, lic, COMMIT, EPOCH, "rustc")

	@classmethod
	def tearDownClass(cls):
		cls.shared.cleanup()

	def mutated(self, name, mutate):
		dst = self.base / ("m" + TARGETS[name]["asset"].format(version=VERSION).replace(f"reforgeon-{VERSION}", "x"))
		(rewrite_zip if TARGETS[name]["format"] == "zip" else rewrite_tar)(self.good[name], dst, mutate)
		return dst

	def assertFinding(self, name, mutate, text):
		code, err = run_check(self.mutated(name, mutate), name)
		self.assertEqual(code, 1, err)
		self.assertIn(text, err)

	def test_the_good_archives_pass_and_unchanged_rewrites_too(self):
		for name in self.good:
			with self.subTest(name):
				self.assertEqual(run_check(self.good[name], name)[0], 0)
				self.assertEqual(run_check(self.mutated(name, lambda e: None), name)[0], 0)

	def test_the_other_targets_archive_is_refused(self):
		self.assertEqual(run_check(self.good["linux-x64"], "linux-arm64")[0], 1)
		self.assertEqual(run_check(self.good["windows-arm64"], "linux-arm64")[0], 1)
		self.assertEqual(quiet(["x", "--target", "windows-x64"]), 2)
		self.assertEqual(quiet(["x", "--target", "nonsense"]), 2)

	def test_layout_and_names_in_both_formats(self):
		for name in self.good:
			with self.subTest(name):
				fmt = TARGETS[name]["format"]
				extra = [f"{ROOT}/extra.txt", b"x", 0o644] if fmt == "zip" else [f"{ROOT}/extra.txt", b"x", 0o644, tarfile.REGTYPE, 0, 0, "", "", ""]
				self.assertFinding(name, lambda e: e.append(extra), "not on the allow-list")
				self.assertFinding(name, lambda e: [x for x in e if not x[0].endswith("LICENSE-MIT")], "required entry is missing")
				nested = list(extra)
				nested[0] = f"{ROOT}/sub/extra.txt"
				self.assertFinding(name, lambda e: e.append(nested), "not on the allow-list")
				trav = list(extra)
				trav[0] = f"{ROOT}/../evil"
				self.assertFinding(name, lambda e: e.append(trav), "path traversal component")
				dup = list(extra)
				dup[0] = f"{ROOT}/license.md"
				self.assertFinding(name, lambda e: e.append(dup), "duplicate of")

				def lower(e):
					for x in e:
						if x[0].endswith("/LICENSE-MIT"):
							x[0] = x[0].replace("LICENSE-MIT", "license-mit")

				self.assertFinding(name, lower, "differs in case")

	def test_programs_and_content_in_both_formats(self):
		for name in self.good:
			with self.subTest(name):
				t = TARGETS[name]
				exe = f"{ROOT}/{t['executables'][0]}"
				other_cpu = make_pe(machine=0x8664) if t["exe_kind"] == "pe" else make_elf(machine=62 if t["cpu"] == "arm64" else 183)
				other_kind = make_elf() if t["exe_kind"] == "pe" else make_pe()

				def put(e, path, data):
					next(x for x in e if x[0] == path)[1] = data

				self.assertFinding(name, lambda e: put(e, exe, other_cpu), "the target is")
				self.assertFinding(name, lambda e: put(e, exe, other_kind), "not a")
				self.assertFinding(name, lambda e: put(e, f"{ROOT}/LICENSE-MIT", b"\x7fELF" + b"\x00" * 40), "ELF")
				self.assertFinding(name, lambda e: put(e, f"{ROOT}/LICENSE-MIT", b"MZ\x90\x00"), "PE content")
				self.assertFinding(name, lambda e: put(e, f"{ROOT}/LICENSE-MIT", b"\xcf\xfa\xed\xfe" + b"\x00" * 40), "Mach-O")
				self.assertFinding(name, lambda e: put(e, f"{ROOT}/LICENSE-MIT", b"PK\x03\x04" + b"\x00" * 40), "nested zip")
				self.assertFinding(name, lambda e: put(e, f"{ROOT}/SBOM.cdx.json", b"{}"), "CycloneDX")

	def test_the_launcher_is_graphical_and_the_command_line_is_a_console_program_on_windows(self):
		# EPIC-040 TASK-843: a console launcher opens a terminal on a double click.
		for name in (n for n in self.good if TARGETS[n]["exe_kind"] == "pe"):
			with self.subTest(name):
				def put(e, path, data):
					next(x for x in e if x[0] == path)[1] = data

				cpu = TARGETS[name]["cpu"]
				machine = 0xAA64 if cpu == "arm64" else 0x8664
				self.assertFinding(name, lambda e: put(e, f"{ROOT}/reforgeon-app.exe", make_pe(machine=machine, gui=False)),
					"subsystem is console, expected gui")
				self.assertFinding(name, lambda e: put(e, f"{ROOT}/reforgeon.exe", make_pe(machine=machine, gui=True)),
					"subsystem is gui, expected console")

	def test_the_readme_and_the_manifest(self):
		for name in self.good:
			with self.subTest(name):
				readme = f"{ROOT}/{TARGETS[name]['readme']}"

				def edit(e, old, new):
					item = next(x for x in e if x[0] == readme)
					item[1] = item[1].decode("utf-8").replace(old, new).encode("utf-8")

				self.assertFinding(name, lambda e: edit(e, "EXPERIMENTAL, UNTESTED ON REAL HARDWARE", "READY"), "untested on real hardware")
				self.assertFinding(name, lambda e: edit(e, "is not affiliated with", "is partner of"), "non-affiliation")
				self.assertFinding(name, lambda e: edit(e, f"v{VERSION}", "v0.0.0"), "tag of this version")

				def manifest(e, fn):
					item = next(x for x in e if x[0] == f"{ROOT}/MANIFEST.json")
					doc = json.loads(item[1])
					fn(doc)
					item[1] = json.dumps(doc).encode("utf-8")

				self.assertFinding(name, lambda e: manifest(e, lambda d: d["files"].pop()), "is not listed")
				self.assertFinding(name, lambda e: manifest(e, lambda d: d["files"][0].update(sha256="0" * 64)), "hash or size")
				self.assertFinding(name, lambda e: manifest(e, lambda d: d["files"][0].update(mode="0o777")), "the mode of")
				self.assertFinding(name, lambda e: manifest(e, lambda d: d.update(signing="Developer ID")), "signing is")
				self.assertFinding(name, lambda e: manifest(e, lambda d: d.update(target="x86_64-apple-darwin")), "target is")

	def test_modes_in_a_zip_and_an_executable_bit_in_a_tar(self):
		self.assertFinding(
			"windows-arm64", lambda e: next(x for x in e if x[0].endswith("reforgeon.exe")).__setitem__(2, stat.S_IFREG | 0o755),
			"expected 0o644")
		self.assertFinding(
			"linux-x64", lambda e: next(x for x in e if x[0].endswith("/reforgeon")).__setitem__(2, 0o644), "expected 0o755")
		self.assertFinding(
			"linux-x64", lambda e: next(x for x in e if x[0].endswith("LICENSE-MIT")).__setitem__(2, 0o755), "expected 0o644")

	def test_tar_owner_links_and_devices(self):
		def owner(e):
			next(x for x in e if x[0].endswith("LICENSE-MIT"))[4] = 1000

		def named(e):
			next(x for x in e if x[0].endswith("LICENSE-MIT"))[6] = "alice"

		def link(e):
			e.append([f"{ROOT}/evil", b"", 0o777, tarfile.SYMTYPE, 0, 0, "", "", "/etc/passwd"])

		def hard(e):
			e.append([f"{ROOT}/evil2", b"", 0o644, tarfile.LNKTYPE, 0, 0, "", "", f"{ROOT}/reforgeon"])

		self.assertFinding("linux-x64", owner, "owner")
		self.assertFinding("linux-x64", named, "owner")
		self.assertFinding("linux-x64", link, "symbolic link, hard link or special file")
		self.assertFinding("linux-x64", hard, "symbolic link, hard link or special file")

	def test_unreadable_archives_and_usage(self):
		junk = self.base / "junk.tar.gz"
		junk.write_bytes(b"not gzip")
		self.assertEqual(run_check(junk, "linux-x64")[0], 1)
		plain = self.base / "plain.tar.gz"
		plain.write_bytes(gzip.compress(b"not a tar"))
		self.assertEqual(run_check(plain, "linux-x64")[0], 1)
		self.assertEqual(run_check(self.base / "missing.zip", "windows-arm64")[0], 1)
		bad = self.base / "bad.zip"
		bad.write_bytes(b"PK nope")
		self.assertEqual(run_check(bad, "windows-arm64")[0], 1)
		self.assertEqual(quiet([]), 2)


class StagedFolderCase(Base):
	def test_a_staged_folder_passes_for_a_windows_target(self):
		self.write_programs("windows-arm64")
		path = self.build("windows-arm64")
		out = self.base / "unz"
		with zipfile.ZipFile(path) as zf:
			zf.extractall(out)
		self.assertEqual(run_check(out / ROOT, "windows-arm64")[0], 0)


if __name__ == "__main__":
	unittest.main()
