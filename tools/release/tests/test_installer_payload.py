import contextlib
import hashlib
import io
import json
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
import unittest
import zipfile
from unittest import mock

from exe_fixtures import make_pe
from helpers import REPO_ROOT, RELEASE_DIR, load

bi = load("build_installer")
pw = load("package_windows")
cs = load("check_statements")

VERSION = "1.2.3"
COMMIT = "0123456789abcdef0123456789abcdef01234567"
EPOCH = "1795887025"
ZIP_NAME = f"reforgeon-{VERSION}-windows-x64-portable.zip"
GITHUB = {"GITHUB_ACTIONS": "true"}


def sha(data):
	return hashlib.sha256(data).hexdigest()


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
		cls.zip = pw.package(VERSION, target, base / "built", base / "SBOM.cdx.json", base / "THIRD_PARTY_LICENSES.txt", COMMIT, EPOCH, "rustc test", "", REPO_ROOT)
		with zipfile.ZipFile(cls.zip) as zf:
			cls.layout = {i.filename.split("/", 1)[1]: zf.read(i) for i in zf.infolist() if not i.is_dir()}

	@classmethod
	def tearDownClass(cls):
		cls.base.cleanup()

	def setUp(self):
		self.tmp = tempfile.TemporaryDirectory()
		self.dir = pathlib.Path(self.tmp.name)
		self.work = self.dir / "work"

	def tearDown(self):
		self.tmp.cleanup()

	def zip_with(self, layout, name=ZIP_NAME, root=f"reforgeon-{VERSION}"):
		path = self.dir / name
		with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as zf:
			zf.writestr(zipfile.ZipInfo(root + "/", (2026, 11, 28, 0, 0, 0)), b"")
			for n in sorted(layout):
				zf.writestr(zipfile.ZipInfo(f"{root}/{n}", (2026, 11, 28, 0, 0, 0)), layout[n])
		return path

	def fake_pin(self, data=b"fake compiler installer"):
		"""A pin file for synthetic bytes, so no real download is ever needed."""
		pin = tomllib.loads((RELEASE_DIR / "installer" / "inno-pin.toml").read_text(encoding="utf-8"))
		i = pin["inno_setup"]
		text = (
			f'[inno_setup]\nversion = "{i["version"]}"\nfile = "{i["file"]}"\nurl = "{i["url"]}"\n'
			f'size = {len(data)}\nsha256 = "{sha(data)}"\nlicence_sha256 = "{i["licence_sha256"]}"\nobserved = "x"\n'
			f'allowed_hosts = {json.dumps(i["allowed_hosts"])}\n\n[app]\napp_id = "{pin["app"]["app_id"]}"\n'
		)
		path = self.dir / "pin.toml"
		path.write_text(text, encoding="utf-8")
		return path, data


class Pin(Base):
	def test_real_pin_matches_adr_0011(self):
		pin, app_id = bi.load_pin()
		adr = (REPO_ROOT / "docs" / "adrs" / "0011-distribution-and-updates.md").read_text(encoding="utf-8")
		for needle in (pin["sha256"], pin["url"], str(pin["size"]), pin["licence_sha256"], pin["version"]):
			self.assertIn(needle, adr)
		self.assertRegex(app_id, r"^[0-9A-F]{8}(-[0-9A-F]{4}){3}-[0-9A-F]{12}$")

	def test_malformed_pins_are_refused(self):
		base = (RELEASE_DIR / "installer" / "inno-pin.toml").read_text(encoding="utf-8")
		real_sha = bi.load_pin()[0]["sha256"]
		cases = {
			"http": base.replace('url = "https://', 'url = "http://'),
			"other host": base.replace("https://github.com/", "https://example.invalid/"),
			"query": base.replace('exe"\nsize', 'exe?x=1"\nsize'),
			"short sha": base.replace(real_sha, real_sha[:-1]),
			"file mismatch": base.replace('file = "innosetup-7.1.1-x64.exe"', 'file = "other.exe"'),
			"zero size": base.replace("size = 14336568", "size = 0"),
		}
		for label, text in cases.items():
			path = self.dir / "p.toml"
			path.write_text(text, encoding="utf-8")
			with self.assertRaises(bi.InstallerError, msg=label):
				bi.load_pin(path)

	def test_verify_inno_file(self):
		path, data = self.fake_pin()
		pin, _ = bi.load_pin(path)
		good = self.dir / "inno.exe"
		good.write_bytes(data)
		bi.verify_inno_file(good, pin)
		for label, content in (("one byte changed", b"X" + data[1:]), ("shorter", data[:-1]), ("longer", data + b"x")):
			good.write_bytes(content)
			with self.assertRaises(bi.InstallerError, msg=label):
				bi.verify_inno_file(good, pin)
		with self.assertRaises(bi.InstallerError):
			bi.verify_inno_file(self.dir / "missing.exe", pin)


class Fetch(Base):
	def pin_and_data(self):
		path, data = self.fake_pin()
		return bi.load_pin(path)[0], data

	def opener(self, data, url="https://objects.githubusercontent.com/x"):
		return lambda requested: (url, io.BytesIO(data))

	def test_verified_download_is_kept(self):
		pin, data = self.pin_and_data()
		out = bi.fetch_inno(self.dir / "dl", pin, self.opener(data))
		self.assertEqual(out.read_bytes(), data)
		self.assertEqual([p.name for p in (self.dir / "dl").iterdir()], [pin["file"]])

	def test_requests_exactly_the_pinned_url(self):
		pin, data = self.pin_and_data()
		seen = []

		def opener(url):
			seen.append(url)
			return pin["url"], io.BytesIO(data)

		bi.fetch_inno(self.dir / "dl", pin, opener)
		self.assertEqual(seen, [pin["url"]])

	def test_bad_downloads_leave_nothing(self):
		pin, data = self.pin_and_data()
		cases = {
			"wrong hash": data[:-1] + b"X",
			"too short": data[:-1],
			"too long": data + b"x",
			"empty": b"",
		}
		for label, content in cases.items():
			with self.assertRaises(bi.InstallerError, msg=label):
				bi.fetch_inno(self.dir / "dl", pin, self.opener(content))
			self.assertEqual(list((self.dir / "dl").iterdir()), [], label)

	def test_redirect_to_a_foreign_host_or_http(self):
		pin, data = self.pin_and_data()
		for url in ("https://evil.example/x", "http://github.com/x", "file:///x"):
			with self.assertRaises(bi.InstallerError, msg=url):
				bi.fetch_inno(self.dir / "dl", pin, self.opener(data, url))

	def test_stale_files_are_removed_first(self):
		pin, data = self.pin_and_data()
		(self.dir / "dl").mkdir()
		(self.dir / "dl" / pin["file"]).write_bytes(b"stale")
		(self.dir / "dl" / (pin["file"] + ".part")).write_bytes(b"stale")
		out = bi.fetch_inno(self.dir / "dl", pin, self.opener(data))
		self.assertEqual(out.read_bytes(), data)


class Payload(Base):
	def test_payload_equals_the_portable_layout(self):
		top, version = bi.extract_payload(self.zip, self.work)
		self.assertEqual(version, VERSION)
		self.assertEqual(sorted(p.name for p in top.iterdir()), sorted(bi.portable_files()))
		for name, data in self.layout.items():
			self.assertEqual((top / name).read_bytes(), data)

	def test_plan_executes_nothing_but_the_content_check(self):
		real = subprocess.run
		calls = []

		def guard(args, *a, **k):
			calls.append(args)
			self.assertEqual(args[0], sys.executable)
			self.assertIn("check_content.py", " ".join(map(str, args)))
			return real(args, *a, **k)

		with mock.patch.object(bi.subprocess, "run", guard):
			info = bi.plan(self.zip, self.work)
		self.assertEqual(len(calls), 2)
		self.assertEqual(info["compile"][0].replace("\\", "/").split("/")[-1], "ISCC.exe")
		self.assertIn(f"/DAppVersion={VERSION}", info["compile"])

	def test_plan_verifies_a_given_compiler_installer(self):
		path, data = self.fake_pin()
		good = self.dir / "inno.exe"
		good.write_bytes(data)
		bi.plan(self.zip, self.work, good, pin_file=path)
		good.write_bytes(data + b"x")
		with self.assertRaises(bi.InstallerError):
			bi.plan(self.zip, self.work, good, pin_file=path)

	def test_forbidden_content_is_refused_first(self):
		with self.assertRaises(bi.InstallerError) as cm:
			bi.extract_payload(self.zip_with(dict(self.layout, **{"game.iso": b"x"})), self.work)
		self.assertIn("content check failed", str(cm.exception))
		self.assertFalse((self.work / "payload").exists())

	def test_cli_only_archive_is_not_enough(self):
		layout = {k: v for k, v in self.layout.items() if k != "reforgeon-app.exe"}
		with self.assertRaises(bi.InstallerError) as cm:
			bi.extract_payload(self.zip_with(layout), self.work)
		self.assertIn("reforgeon-app.exe", str(cm.exception))

	def test_wrong_archive_name(self):
		for name in ("reforgeon-1.2.3-windows-x64.zip", "x.zip", "reforgeon-1.2-windows-x64-portable.zip"):
			with self.assertRaises(bi.InstallerError, msg=name):
				bi.extract_payload(self.zip_with(self.layout, name=name), self.work)

	def test_payload_must_match_its_manifest(self):
		inner = json.loads(self.layout["MANIFEST.json"])
		inner["files"][0]["sha256"] = "0" * 64
		with self.assertRaises(bi.InstallerError) as cm:
			bi.extract_payload(self.zip_with(dict(self.layout, **{"MANIFEST.json": json.dumps(inner).encode()})), self.work)
		self.assertIn("does not match MANIFEST.json", str(cm.exception))
		inner = json.loads(self.layout["MANIFEST.json"])
		inner["version"] = "9.9.9"
		with self.assertRaises(bi.InstallerError):
			bi.extract_payload(self.zip_with(dict(self.layout, **{"MANIFEST.json": json.dumps(inner).encode()})), self.work)

	def test_not_a_zip(self):
		path = self.dir / ZIP_NAME
		path.write_bytes(b"nope")
		with self.assertRaises(bi.InstallerError):
			bi.extract_payload(path, self.work)

	def test_old_payload_is_replaced(self):
		bi.extract_payload(self.zip, self.work)
		stale = self.work / "payload" / "stale.txt"
		stale.write_text("x", encoding="utf-8")
		bi.extract_payload(self.zip, self.work)
		self.assertFalse(stale.exists())


class Commands(Base):
	def test_iscc_command_is_a_list_without_a_shell(self):
		cmd = bi.iscc_command("C:/x/ISCC.exe", "1.2.3", "payload dir", "out dir")
		self.assertEqual(cmd[1], "/Q")
		self.assertIn("/DPayloadDir=payload dir", cmd)
		self.assertIn("/DOutputDir=out dir", cmd)
		self.assertTrue(cmd[-1].endswith("reforgeon.iss"))
		for bad in ("1.2", "1.2.3; calc", "v1.2.3", ""):
			with self.assertRaises(bi.InstallerError):
				bi.iscc_command("x", bad, "p", "o")

	def test_silent_flags_are_per_user(self):
		cmd = bi.setup_install_command("setup.exe", "dir", "log")
		self.assertIn("/CURRENTUSER", cmd)
		self.assertIn("/VERYSILENT", cmd)
		self.assertNotIn("/ALLUSERS", cmd)
		self.assertIn("/DIR=dir", cmd)
		self.assertEqual(bi.inno_install_command("i.exe", "d", "l")[1:5], bi.SILENT_FLAGS[:4])


class Build(Base):
	def setUp(self):
		super().setUp()
		self.pin_file, self.data = self.fake_pin()
		self.inno = self.dir / "inno.exe"
		self.inno.write_bytes(self.data)
		self.out = self.dir / "out"

	def fake_run(self, produce_iscc=True, produce_setup=True, install_code=0, compile_code=0, record=None):
		def run(cmd, **kw):
			if record is not None:
				record.append(cmd)
			if "/CURRENTUSER" in cmd:
				if produce_iscc:
					inno_dir = pathlib.Path(next(a for a in cmd if a.startswith("/DIR=")).split("=", 1)[1])
					inno_dir.mkdir(parents=True, exist_ok=True)
					(inno_dir / "ISCC.exe").write_bytes(b"fake")
				return subprocess.CompletedProcess(cmd, install_code)
			if produce_setup:
				self.out.mkdir(parents=True, exist_ok=True)
				(self.out / f"reforgeon-{VERSION}-windows-x64-setup.exe").write_bytes(b"setup")
			return subprocess.CompletedProcess(cmd, compile_code)

		return run

	def build(self, **kw):
		return bi.build(self.zip, self.work, self.out, self.inno, run=self.fake_run(**{k: v for k, v in kw.items() if k in ("produce_iscc", "produce_setup", "install_code", "compile_code", "record")}), env=kw.get("env", GITHUB), pin_file=self.pin_file)

	def test_refuses_outside_the_runner(self):
		for env in ({}, {"GITHUB_ACTIONS": "false"}, {"GITHUB_ACTIONS": ""}, {"CI": "true"}):
			record = []
			with self.assertRaises(bi.InstallerError, msg=str(env)):
				self.build(env=env, record=record)
			self.assertEqual(record, [])

	def test_builds_with_fakes_and_runs_the_expected_commands(self):
		record = []
		setup, version = self.build(record=record)
		self.assertEqual((setup.name, version), (f"reforgeon-{VERSION}-windows-x64-setup.exe", VERSION))
		self.assertEqual(len(record), 2)
		self.assertEqual(record[0][0], str(self.inno))
		self.assertTrue(record[1][0].endswith("ISCC.exe"))

	def test_relative_folders_reach_the_compiler_as_absolute_paths(self):
		record = []
		self.work, self.out = pathlib.Path("work"), pathlib.Path("installer-out")
		with contextlib.chdir(self.dir):
			self.build(record=record)
		defines = dict(a[2:].split("=", 1) for a in record[1] if a.startswith("/D"))
		root = self.dir.resolve()
		self.assertEqual(pathlib.Path(defines["OutputDir"]), root / "installer-out")
		self.assertTrue(pathlib.Path(defines["PayloadDir"]).is_relative_to(root / "work"))

	def test_unverified_compiler_installer_never_runs(self):
		record = []
		self.inno.write_bytes(self.data + b"x")
		with self.assertRaises(bi.InstallerError):
			self.build(record=record)
		self.assertEqual(record, [])

	def test_installer_changed_between_check_and_run_is_caught_by_the_second_check(self):
		calls = {"n": 0}
		real = bi.verify_inno_file

		def flaky(path, pin):
			calls["n"] += 1
			if calls["n"] == 2:
				pathlib.Path(path).write_bytes(b"tampered")
			return real(path, pin)

		record = []
		with mock.patch.object(bi, "verify_inno_file", flaky), self.assertRaises(bi.InstallerError):
			self.build(record=record)
		self.assertEqual(calls["n"], 2)

	def test_failures(self):
		for kw in ({"install_code": 1}, {"produce_iscc": False}, {"compile_code": 2}, {"produce_setup": False}):
			shutil.rmtree(self.work, ignore_errors=True)
			shutil.rmtree(self.out, ignore_errors=True)
			with self.assertRaises(bi.InstallerError, msg=str(kw)):
				self.build(**kw)

	def test_downloads_when_no_file_is_given_and_verifies(self):
		opener = lambda url: ("https://github.com/x", io.BytesIO(self.data))  # noqa: E731
		setup, _ = bi.build(self.zip, self.work, self.out, None, run=self.fake_run(), opener=opener, env=GITHUB, pin_file=self.pin_file)
		self.assertTrue(setup.is_file())
		bad = lambda url: ("https://github.com/x", io.BytesIO(self.data + b"x"))  # noqa: E731
		with self.assertRaises(bi.InstallerError):
			bi.build(self.zip, self.dir / "w2", self.out, None, run=self.fake_run(), opener=bad, env=GITHUB, pin_file=self.pin_file)

	def test_cli_plan_and_usage(self):
		args = ["plan", "--zip", str(self.zip), "--work", str(self.work)]
		with contextlib.redirect_stdout(io.StringIO()) as out, contextlib.redirect_stderr(io.StringIO()):
			self.assertEqual(bi.main(args), 0)
			self.assertEqual(bi.main(["plan", "--zip", str(self.dir / "none.zip"), "--work", str(self.work)]), 1)
			self.assertEqual(bi.main([]), 2)
			with mock.patch.dict("os.environ", {"GITHUB_ACTIONS": ""}):
				self.assertEqual(bi.main(["build", "--zip", str(self.zip), "--work", str(self.work), "--out", str(self.out)]), 1)
		self.assertIn("nothing was executed", out.getvalue())


class Script(unittest.TestCase):
	@classmethod
	def setUpClass(cls):
		cls.text = bi.SCRIPT.read_text(encoding="utf-8")
		cls.lines = [ln.strip() for ln in cls.text.splitlines() if ln.strip() and not ln.strip().startswith(";")]

	def setting(self, key):
		for ln in self.lines:
			if ln.startswith(key + "="):
				return ln.split("=", 1)[1]
		return None

	def test_is_ascii_without_a_code_section(self):
		self.text.encode("ascii")
		self.assertNotIn("[Code]", self.text)
		self.assertNotIn("[Run]", self.text)
		self.assertNotIn("[UninstallRun]", self.text)

	def test_per_user_only(self):
		code = "\n".join(self.lines)
		self.assertEqual(self.setting("PrivilegesRequired"), "lowest")
		self.assertIsNone(self.setting("PrivilegesRequiredOverridesAllowed"))
		self.assertEqual(self.setting("DefaultDirName"), r"{localappdata}\Programs\reforgeon")
		self.assertEqual(self.setting("ArchitecturesAllowed"), "x64compatible")
		for forbidden in ("{pf}", "{autopf}", "{commonappdata}", "{commonpf", "{win}", "{sys}", "HKLM", "HKCR", "admin"):
			self.assertNotIn(forbidden, code, forbidden)

	def test_never_touches_the_data_directory_or_signs(self):
		code = "\n".join(self.lines)
		for forbidden in ("{userappdata}", "[UninstallDelete]", "[InstallDelete]", "DelTree", "SignTool", "SignedUninstaller", "[Registry]", "[INI]"):
			self.assertNotIn(forbidden, code, forbidden)
		# the only localappdata use is the program folder under Programs
		self.assertEqual([ln for ln in self.lines if "localappdata" in ln], [r"DefaultDirName={localappdata}\Programs\reforgeon"])

	def test_files_are_exactly_the_portable_layout_one_by_one(self):
		sources = re.findall(r'^Source: "\{#PayloadDir\}\\([^"\\]+)"; DestDir: "\{app\}"; Flags: ignoreversion$', self.text, re.M)
		self.assertEqual(sorted(sources), sorted(bi.portable_files()))
		self.assertEqual(len(sources), len(set(sources)))
		self.assertNotIn("*", "\n".join(ln for ln in self.lines if ln.startswith("Source:")))
		self.assertEqual(len([ln for ln in self.lines if ln.startswith("Source:")]), len(sources))

	def test_required_defines_and_app_id(self):
		for name in ("AppVersion", "PayloadDir", "OutputDir"):
			self.assertIn(f"#ifndef {name}", self.text)
			self.assertRegex(self.text, rf"#ifndef {name}\n\s+#error")
		_, app_id = bi.load_pin()
		self.assertIn("AppId={{" + app_id + "}", self.text)

	def test_start_menu_entry_and_uninstall_label(self):
		self.assertIn(r'Name: "{autoprograms}\REFORGEON"; Filename: "{app}\reforgeon-app.exe"', self.text)
		self.assertEqual(self.setting("OutputBaseFilename"), "reforgeon-{#AppVersion}-windows-x64-setup")
		self.assertEqual(self.setting("InfoBeforeFile"), "INFO-BEFORE.txt")

	def test_info_text_says_unsigned_per_user_and_keeps_the_statement(self):
		info = (bi.INSTALLER_DIR / "INFO-BEFORE.txt").read_text(encoding="utf-8")
		for needle in ("administrator rights", "never creates, changes or\nremoves it", "Unsigned", "SmartScreen", "SHA256SUMS", "No game data"):
			self.assertIn(needle, info)
		self.assertTrue(cs.contains_statement(info, cs.canonical_statement()))

	def test_script_is_used_by_the_release_workflow(self):
		release = (REPO_ROOT / ".github" / "workflows" / "release.yml").read_text(encoding="utf-8")
		for word in ("setup.exe", "build_installer.py", "verify_installer.py"):
			self.assertIn(word, release)


if __name__ == "__main__":
	unittest.main()
