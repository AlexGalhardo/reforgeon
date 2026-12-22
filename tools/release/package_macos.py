"""macOS archive with an app bundle (EPIC-024 D-3 to D-8, TASK-455, TASK-456).

package_macos.py --version X.Y.Z --target-dir target/release --out dist/
                 [--arch arm64|x86_64] [--sbom FILE] [--licenses FILE]
                 [--commit HASH] [--icon PNG] [--adhoc-sign]

Stages reforgeon-X.Y.Z/ in a private temporary directory:
REFORGEON.app (launcher bundle), the `reforgeon` command line, the licences,
the notices, the third-party licence texts, the SBOM, a README and a
MANIFEST.json. Writes a deterministic zip
`reforgeon-X.Y.Z-macos-arm64-portable.zip` (or `-macos-x64-portable.zip` for Intel) in --out
and checks the staged tree and the zip with check_content_macos.py.

The programs are signed AD HOC only, never with an identity, and the archive
is NOT notarised: the README says so. --adhoc-sign runs Apple's `codesign`
over the bundle and works on macOS only. Never reads games/, bios/ or any
path other than the repository files named here, --target-dir, --sbom,
--licenses and --icon. Standard library only. Exit 0 on success, 1 on a
failed step, 2 on a usage error.
"""

import argparse
import hashlib
import importlib.util
import json
import os
import pathlib
import plistlib
import re
import shutil
import stat
import string
import struct
import subprocess
import sys
import tempfile
import time
import tomllib
import zipfile

HERE = pathlib.Path(__file__).resolve().parent
REPO = HERE.parent.parent
REPO_URL = "https://github.com/AlexGalhardo/reforgeon"
VERSION_RE = re.compile(r"^[0-9]+\.[0-9]+\.[0-9]+\Z")
COMMIT_RE = re.compile(r"^[0-9a-f]{40}\Z")
# Proposed, not final (ADR-0019, question Q-3 of EPIC-024): it cannot change after the first
# macOS publication. allowlist_macos.toml holds the same value and a test compares the two.
BUNDLE_ID = "io.github.alexgalhardo.reforgeon"
APP_NAME = "REFORGEON.app"
LICENCE_FILES = ["LICENSE.md", "LICENSE-MIT", "LICENSE-APACHE", "LICENSE-AGPL-3.0", "THIRD_PARTY_NOTICES.md"]
ZIP_MIN_EPOCH = 315532800  # 1980-01-01, the earliest time a zip can hold
EXEC_MODE = 0o755
FILE_MODE = 0o644
PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"
CODESIGN = "/usr/bin/codesign"


class PackageError(Exception):
	pass


def _load(name):
	spec = importlib.util.spec_from_file_location(f"release_{name}", HERE / f"{name}.py")
	module = importlib.util.module_from_spec(spec)
	sys.modules[spec.name] = module
	spec.loader.exec_module(module)
	return module


macho = _load("macho")
ARCHES = {"arm64": (macho.CPU_TYPE_ARM64, "macos-arm64"), "x86_64": (macho.CPU_TYPE_X86_64, "macos-x64")}


def sha256_file(path):
	digest = hashlib.sha256()
	with open(path, "rb") as fh:
		while chunk := fh.read(1 << 20):
			digest.update(chunk)
	return digest.hexdigest()


def workspace_version(repo=REPO):
	with open(pathlib.Path(repo) / "Cargo.toml", "rb") as fh:
		data = tomllib.load(fh)
	try:
		version = data["workspace"]["package"]["version"]
	except KeyError as err:
		raise PackageError("Cargo.toml has no [workspace.package] version") from err
	if not isinstance(version, str) or not VERSION_RE.match(version):
		raise PackageError(f"the workspace version {version!r} is not X.Y.Z")
	return version


def png_size(data):
	"""Width and height from the IHDR chunk of a PNG; strict."""
	if len(data) < 33 or not data.startswith(PNG_SIGNATURE):
		raise PackageError("the icon is not a PNG file")
	length, kind = struct.unpack(">I4s", data[8:16])
	if kind != b"IHDR" or length != 13:
		raise PackageError("the icon PNG has no IHDR chunk")
	return struct.unpack(">II", data[16:24])


def make_icns(png):
	"""An icns container with one `ic09` chunk: a 512 by 512 pixel PNG."""
	if png_size(png) != (512, 512):
		raise PackageError("the icon must be a 512 by 512 pixel PNG")
	chunk = b"ic09" + struct.pack(">I", 8 + len(png)) + png
	return b"icns" + struct.pack(">I", 8 + len(chunk)) + chunk


def info_plist(version, min_os):
	template = string.Template((HERE / "macos" / "Info.plist.template").read_text(encoding="utf-8"))
	text = template.substitute(bundle_id=BUNDLE_ID, version=version, min_os=min_os)
	parsed = plistlib.loads(text.encode("utf-8"))
	if parsed.get("CFBundleShortVersionString") != version or parsed.get("LSMinimumSystemVersion") != min_os:
		raise PackageError("the Info.plist template did not produce the expected values")
	return text.encode("utf-8")


def readme(version, commit, min_os, statement):
	template = string.Template((HERE / "macos" / "README-MACOS.txt.template").read_text(encoding="utf-8"))
	return template.substitute(
		version=version, commit=commit, min_os=min_os, statement=statement, repo_url=REPO_URL
	).encode("utf-8")


def run(args, cwd=REPO):
	res = subprocess.run(args, cwd=cwd, capture_output=True, text=True, encoding="utf-8", check=False)
	if res.returncode != 0:
		raise PackageError(f"{' '.join(str(a) for a in args[:3])} failed: {(res.stderr or res.stdout).strip()[:300]}")
	return res.stdout.strip()


def check_binary(path, min_os_tuple, label, cpu=macho.CPU_TYPE_ARM64, signature=True):
	data = pathlib.Path(path).read_bytes()
	try:
		info = macho.parse(data)
	except macho.MachOError as err:
		raise PackageError(f"{label}: {err}") from err
	found = macho.problems(info, min_os_tuple, cpu=cpu)
	if not signature:
		found = [f for f in found if "signature" not in f]
	if found:
		raise PackageError(f"{label}: " + "; ".join(found))
	return info


INTENDED = {}


def put(path, data, mode):
	path = pathlib.Path(path)
	path.parent.mkdir(parents=True, exist_ok=True)
	path.write_bytes(data)
	os.chmod(path, mode)
	INTENDED[str(path)] = mode


def mode_of(path):
	"""0o755 or 0o644: from the file system on Unix, from what put() intended elsewhere (Windows has no Unix modes)."""
	if os.name == "posix":
		return EXEC_MODE if stat.S_IMODE(pathlib.Path(path).stat().st_mode) & 0o111 else FILE_MODE
	return INTENDED.get(str(path), FILE_MODE)


def adhoc_sign(app, cli):
	"""Ad-hoc sign the bundle and the CLI with Apple's codesign; macOS only; never with an identity."""
	if sys.platform != "darwin":
		raise PackageError("--adhoc-sign needs macOS: codesign is Apple's tool")
	if not pathlib.Path(CODESIGN).is_file():
		raise PackageError(f"{CODESIGN} not found")
	run([CODESIGN, "--force", "--sign", "-", "--timestamp=none", str(app)])
	run([CODESIGN, "--force", "--sign", "-", "--timestamp=none", str(cli)])
	run([CODESIGN, "--verify", "--deep", "--strict", "--verbose=2", str(app)])
	run([CODESIGN, "--verify", "--strict", "--verbose=2", str(cli)])


def listing(top):
	"""Every file under top (relative posix path, absolute path), sorted by path."""
	top = pathlib.Path(top)
	return sorted(
		((p.relative_to(top).as_posix(), p) for p in top.rglob("*") if p.is_file()),
		key=lambda item: item[0],
	)


def stage(root, version, target_dir, sbom, licenses, commit, repo, rustc, epoch, statement, icon_png, min_os, sign, arch):
	"""Create the reforgeon-X.Y.Z tree under root; return its path."""
	min_os_tuple = macho.parse_version_text(min_os)
	top = pathlib.Path(root) / f"reforgeon-{version}"
	app = top / APP_NAME
	cli = pathlib.Path(target_dir) / "reforgeon"
	gui = pathlib.Path(target_dir) / "reforgeon-app"
	for src, label in ((cli, "reforgeon"), (gui, "reforgeon-app")):
		if not src.is_file():
			raise PackageError(f"{label} not found in the target directory")
		# only the arm64 linker signs by itself; an Intel binary is signed below
		check_binary(src, min_os_tuple, label, ARCHES[arch][0], signature=(arch == "arm64"))
	(app / "Contents" / "MacOS").mkdir(parents=True)
	(app / "Contents" / "Resources").mkdir(parents=True)
	put(top / "reforgeon", cli.read_bytes(), EXEC_MODE)
	put(app / "Contents" / "MacOS" / "reforgeon-app", gui.read_bytes(), EXEC_MODE)
	put(app / "Contents" / "Info.plist", info_plist(version, min_os), FILE_MODE)
	put(app / "Contents" / "Resources" / "AppIcon.icns", make_icns(pathlib.Path(icon_png).read_bytes()), FILE_MODE)
	for name in LICENCE_FILES:
		src = pathlib.Path(repo) / name
		if not src.is_file():
			raise PackageError(f"{name} not found in the repository")
		put(top / name, src.read_bytes(), FILE_MODE)
	put(app / "Contents" / "Resources" / "LICENSE-AGPL-3.0", (pathlib.Path(repo) / "LICENSE-AGPL-3.0").read_bytes(), FILE_MODE)
	if not pathlib.Path(sbom).is_file():
		raise PackageError(f"SBOM {sbom} not found: run gen_sbom.py first")
	put(top / "SBOM.cdx.json", pathlib.Path(sbom).read_bytes(), FILE_MODE)
	if not pathlib.Path(licenses).is_file():
		raise PackageError(f"{licenses} not found: run gen_licenses.py first")
	put(top / "THIRD_PARTY_LICENSES.txt", pathlib.Path(licenses).read_bytes(), FILE_MODE)
	put(top / "README-MACOS.txt", readme(version, commit, min_os, statement), FILE_MODE)
	if sign:
		adhoc_sign(app, top / "reforgeon")
		# codesign rewrote the executables: the manifest below describes the signed bytes
		for signed, label in ((app / "Contents" / "MacOS" / "reforgeon-app", "reforgeon-app"), (top / "reforgeon", "reforgeon")):
			check_binary(signed, min_os_tuple, label + " after signing", ARCHES[arch][0])
	files = []
	for rel, path in listing(top):
		mode = mode_of(path)
		files.append({"path": rel, "size": path.stat().st_size, "sha256": sha256_file(path), "mode": oct(mode)})
	manifest = {
		"schema_version": 1,
		"version": version,
		"commit": commit,
		"target": f"{arch}-apple-darwin",
		"minimum_macos": min_os,
		"signing": "ad hoc, not notarised",
		"build": {"rustc": rustc, "source_date_epoch": str(epoch), "bundle_sealed": bool(sign)},
		"files": files,
	}
	put(top / "MANIFEST.json", (json.dumps(manifest, indent=2, sort_keys=True) + "\n").encode("utf-8"), FILE_MODE)
	return top


def write_zip(top, zip_path, epoch):
	"""Deterministic zip: sorted entries, fixed times and modes, fixed level, no links."""
	date_time = time.gmtime(max(int(epoch), ZIP_MIN_EPOCH))[:6]
	top = pathlib.Path(top)
	entries = []
	for p in sorted(top.rglob("*"), key=lambda q: q.relative_to(top.parent).as_posix()):
		if p.is_symlink():
			raise PackageError(f"{p.name}: symbolic links are not packaged")
		entries.append(p)
	with zipfile.ZipFile(zip_path, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as zf:
		root = zipfile.ZipInfo(top.name + "/", date_time)
		root.create_system = 3
		root.external_attr = (stat.S_IFDIR | 0o755) << 16
		zf.writestr(root, b"")
		for p in entries:
			rel = p.relative_to(top.parent).as_posix()
			if p.is_dir():
				info = zipfile.ZipInfo(rel + "/", date_time)
				info.create_system = 3
				info.external_attr = (stat.S_IFDIR | 0o755) << 16
				zf.writestr(info, b"")
			else:
				info = zipfile.ZipInfo(rel, date_time)
				info.create_system = 3
				info.external_attr = (stat.S_IFREG | mode_of(p)) << 16
				zf.writestr(info, p.read_bytes(), compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)


def run_check(target, extra=()):
	args = [sys.executable, "-I", str(HERE / "check_content_macos.py"), str(target), *extra]
	res = subprocess.run(args, capture_output=True, text=True, encoding="utf-8", check=False)
	if res.returncode != 0:
		raise PackageError("content check failed:\n" + res.stderr.strip())


def package(version, target_dir, out, sbom, licenses, commit, epoch, rustc, icon_png, arch="arm64", sign=False,
			repo=REPO, min_os=None):
	if not VERSION_RE.match(version):
		raise PackageError(f"version {version!r} is not X.Y.Z")
	if workspace_version(repo) != version:
		raise PackageError("the version differs from the workspace version in Cargo.toml")
	if arch not in ARCHES:
		raise PackageError(f"unknown architecture {arch!r}")
	if arch != "arm64" and not sign:
		raise PackageError("an Intel build has no automatic signature: use --adhoc-sign")
	min_os = min_os or macho.deployment_target()[0]
	statement = (HERE / "non_affiliation.txt").read_text(encoding="utf-8").strip()
	out = pathlib.Path(out)
	out.mkdir(parents=True, exist_ok=True)
	zip_path = out / f"reforgeon-{version}-{ARCHES[arch][1]}-portable.zip"
	extra = ["--arch", arch] + (["--require-seal"] if sign else [])
	with tempfile.TemporaryDirectory(prefix="reforgeon-stage-") as tmp:
		top = stage(tmp, version, target_dir, sbom, licenses, commit, repo, rustc, epoch, statement, icon_png, min_os, sign, arch)
		run_check(top, extra)
		tmp_zip = pathlib.Path(tmp) / "out.zip"
		write_zip(top, tmp_zip, epoch)
		run_check(tmp_zip, extra)
		if zip_path.exists():
			zip_path.unlink()
		shutil.move(str(tmp_zip), str(zip_path))
	return zip_path


def main(argv=None):
	parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
	parser.add_argument("--version", required=True)
	parser.add_argument("--target-dir", required=True, type=pathlib.Path)
	parser.add_argument("--out", required=True, type=pathlib.Path)
	parser.add_argument("--arch", default="arm64", choices=sorted(ARCHES))
	parser.add_argument("--sbom", type=pathlib.Path)
	parser.add_argument("--licenses", type=pathlib.Path)
	parser.add_argument("--commit")
	parser.add_argument("--icon", type=pathlib.Path, default=REPO / "docs" / "assets" / "brand" / "icon-512.png")
	parser.add_argument("--adhoc-sign", action="store_true")
	try:
		args = parser.parse_args(argv)
	except SystemExit as err:
		return 2 if err.code else 0
	try:
		commit = args.commit or run(["git", "rev-parse", "HEAD"])
		if not COMMIT_RE.match(commit):
			raise PackageError("the commit is not a 40-digit hash")
		epoch = os.environ.get("SOURCE_DATE_EPOCH") or run(["git", "show", "-s", "--format=%ct", commit])
		if not re.fullmatch(r"[0-9]{1,12}", str(epoch)):
			raise PackageError("SOURCE_DATE_EPOCH is not a number")
		try:
			rustc = run(["rustc", "--version"])
		except (PackageError, OSError):
			rustc = "unknown"
		sbom = args.sbom or args.out / "SBOM.cdx.json"
		licenses = args.licenses or args.out / "THIRD_PARTY_LICENSES.txt"
		zip_path = package(args.version, args.target_dir, args.out, sbom, licenses, commit, epoch, rustc, args.icon,
						   arch=args.arch, sign=args.adhoc_sign)
	except (PackageError, OSError, tomllib.TOMLDecodeError) as err:
		print(f"package_macos: {err}", file=sys.stderr)
		return 1
	print(f"package_macos: wrote {zip_path.name}, {zip_path.stat().st_size} bytes, sha256 {sha256_file(zip_path)}")
	with zipfile.ZipFile(zip_path) as zf:
		for info in zf.infolist():
			if not info.is_dir():
				print(f"  {info.filename} {info.file_size}")
	return 0


if __name__ == "__main__":
	sys.exit(main())
