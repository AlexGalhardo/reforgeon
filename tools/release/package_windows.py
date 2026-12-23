"""Portable Windows archive (EPIC-017 D-2, D-7, D-18, TASK-316).

package_windows.py --version X.Y.Z --target-dir target/release --out dist/
                   [--sbom FILE] [--licenses FILE] [--commit HASH] [--build]

Stages reforgeon-X.Y.Z/ in a private temporary directory, checks the staged
tree, writes a deterministic zip `reforgeon-X.Y.Z-windows-x64-portable.zip`
in --out and checks the zip with check_content.py. Never reads games/, bios/
or any path other than the repository files named below, --target-dir and
--sbom. Exit 0 on success, 1 on a failed step, 2 on a usage error.
"""

import argparse
import hashlib
import json
import os
import pathlib
import re
import shutil
import stat
import subprocess
import sys
import tempfile
import time
import zipfile

HERE = pathlib.Path(__file__).resolve().parent
REPO = HERE.parent.parent
REPO_URL = "https://github.com/AlexGalhardo/reforgeon"
VERSION_RE = re.compile(r"^[0-9]+\.[0-9]+\.[0-9]+\Z")
LICENCE_FILES = ["LICENSE.md", "LICENSE-MIT", "LICENSE-APACHE", "LICENSE-AGPL-3.0", "THIRD_PARTY_NOTICES.md"]
ZIP_MIN_EPOCH = 315532800  # 1980-01-01, the earliest time a zip can hold


class PackageError(Exception):
	pass


def sha256_file(path):
	digest = hashlib.sha256()
	with open(path, "rb") as fh:
		while chunk := fh.read(1 << 20):
			digest.update(chunk)
	return digest.hexdigest()


def portable_readme(version, commit, has_app, statement):
	gui = (
		"reforgeon-app.exe is the desktop launcher. It is distributed under AGPL-3.0 (see LICENSE-AGPL-3.0)."
		if has_app
		else "This archive contains the command line only: the desktop launcher is not part of this release."
	)
	return f"""REFORGEON {version} - portable Windows x64 archive
==================================================

What this is
  A folder you can extract anywhere and run. reforgeon.exe is the command line.
  {gui}
  Run "reforgeon --help" in a terminal opened in this folder to start.

No installation and no administrator rights
  Nothing is installed and nothing is written outside this folder and the
  data directory below. Do not run it as administrator.

Data directory
  Settings, library, saves and caches live in %LOCALAPPDATA%\\reforgeon.
  Change it with the --data-dir option or the REFORGEON_DATA_DIR environment
  variable. Deleting this extracted folder removes the program and leaves
  the data directory in place; delete that directory yourself if you want
  the data gone.

Building a game
  Open reforgeon-app.exe, choose your disc image, choose a folder and click
  Start. The recompilation engine is inside reforgeon-player.exe, which is
  copied under the game's name: nothing else has to be installed or downloaded.
  Keep reforgeon-player.exe in the same folder as the launcher.

No game data
  This archive contains no disc image, BIOS, firmware, key, game asset or
  generated game code, and never will. You supply your own legally obtained
  disc image. {statement}

Signing status: unsigned
  The executables are not code-signed. Windows SmartScreen or security
  software may warn when you run them. Check the download before running it:
  compare the SHA-256 of the zip with the SHA256SUMS file of the release
  (sha256sum --check SHA256SUMS, or certutil -hashfile <zip> SHA256).

Source and licences
  Built from tag v{version}, commit {commit}.
  Source code: {REPO_URL}/tree/v{version}
  Licence texts: LICENSE.md, LICENSE-AGPL-3.0, LICENSE-MIT, LICENSE-APACHE.
  Third-party notices: THIRD_PARTY_NOTICES.md. Third-party licence texts:
  THIRD_PARTY_LICENSES.txt. Software bill of materials:
  SBOM.cdx.json. Every file with its SHA-256: MANIFEST.json.
"""


def sanitise_flags(flags):
	"""Keep the shape of a path remap but never record a checkout path."""
	return re.sub(r"(--remap-path-prefix[= ])\S+?=(\S*)", r"\1<checkout>=\2", flags)


def run(args, cwd=REPO):
	res = subprocess.run(args, cwd=cwd, capture_output=True, text=True, encoding="utf-8", check=False)
	if res.returncode != 0:
		raise PackageError(f"{' '.join(str(a) for a in args[:3])} failed: {(res.stderr or res.stdout).strip()[:300]}")
	return res.stdout.strip()


def stage(root, version, target_dir, sbom, licenses, commit, repo, rustc, rustflags, epoch, statement):
	"""Create the reforgeon-X.Y.Z tree under root; return its path."""
	top = pathlib.Path(root) / f"reforgeon-{version}"
	top.mkdir()
	cli = pathlib.Path(target_dir) / "reforgeon.exe"
	app = pathlib.Path(target_dir) / "reforgeon-app.exe"
	if not cli.is_file():
		raise PackageError(f"{cli.name} not found in the target directory")
	shutil.copyfile(cli, top / "reforgeon.exe")
	has_app = app.is_file()
	if has_app:
		# The launcher builds games by copying the player, so it never ships without it.
		player = pathlib.Path(target_dir) / "reforgeon-player.exe"
		if not player.is_file():
			raise PackageError(f"{player.name} not found in the target directory")
		shutil.copyfile(app, top / "reforgeon-app.exe")
		shutil.copyfile(player, top / "reforgeon-player.exe")
	for name in LICENCE_FILES:
		src = pathlib.Path(repo) / name
		if not src.is_file():
			raise PackageError(f"{name} not found in the repository")
		shutil.copyfile(src, top / name)
	if not pathlib.Path(sbom).is_file():
		raise PackageError(f"SBOM {sbom} not found: run gen_sbom.py first")
	shutil.copyfile(sbom, top / "SBOM.cdx.json")
	if not pathlib.Path(licenses).is_file():
		raise PackageError(f"{licenses} not found: run gen_licenses.py first")
	shutil.copyfile(licenses, top / "THIRD_PARTY_LICENSES.txt")
	(top / "README-PORTABLE.txt").write_text(portable_readme(version, commit, has_app, statement), encoding="utf-8", newline="\n")
	files = []
	for p in sorted(top.iterdir(), key=lambda q: q.name):
		files.append({"path": p.name, "size": p.stat().st_size, "sha256": sha256_file(p)})
	manifest = {
		"schema_version": 1,
		"version": version,
		"commit": commit,
		"build": {"rustc": rustc, "rustflags": sanitise_flags(rustflags), "source_date_epoch": str(epoch), "gui_included": has_app},
		"files": files,
	}
	(top / "MANIFEST.json").write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="utf-8", newline="\n")
	return top


def write_zip(top, zip_path, epoch):
	"""Deterministic zip: sorted entries, fixed times and modes, fixed level."""
	date_time = time.gmtime(max(int(epoch), ZIP_MIN_EPOCH))[:6]
	top = pathlib.Path(top)
	with zipfile.ZipFile(zip_path, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as zf:
		dinfo = zipfile.ZipInfo(top.name + "/", date_time)
		dinfo.create_system = 3
		dinfo.external_attr = (stat.S_IFDIR | 0o755) << 16
		zf.writestr(dinfo, b"")
		for p in sorted(top.iterdir(), key=lambda q: q.name):
			info = zipfile.ZipInfo(f"{top.name}/{p.name}", date_time)
			info.create_system = 3
			info.external_attr = (stat.S_IFREG | 0o644) << 16
			# compresslevel on writestr works on every supported Python; the ZipInfo
			# attribute of the same purpose only exists from 3.13 (CI runs 3.12).
			zf.writestr(info, p.read_bytes(), compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)


def run_check(target, allowlist=None):
	args = [sys.executable, "-I", str(HERE / "check_content.py"), str(target)]
	if allowlist:
		args += ["--allowlist", str(allowlist)]
	res = subprocess.run(args, capture_output=True, text=True, encoding="utf-8", check=False)
	if res.returncode != 0:
		raise PackageError("content check failed:\n" + res.stderr.strip())


def package(version, target_dir, out, sbom, licenses, commit, epoch, rustc, rustflags, repo=REPO, allowlist=None):
	if not VERSION_RE.match(version):
		raise PackageError(f"version {version!r} is not X.Y.Z")
	statement = pathlib.Path(HERE / "non_affiliation.txt").read_text(encoding="utf-8").strip()
	out = pathlib.Path(out)
	out.mkdir(parents=True, exist_ok=True)
	zip_path = out / f"reforgeon-{version}-windows-x64-portable.zip"
	with tempfile.TemporaryDirectory(prefix="reforgeon-stage-") as tmp:
		top = stage(tmp, version, target_dir, sbom, licenses, commit, repo, rustc, rustflags, epoch, statement)
		run_check(tmp, allowlist)
		tmp_zip = pathlib.Path(tmp) / "out.zip"
		write_zip(top, tmp_zip, epoch)
		run_check(tmp_zip, allowlist)
		if zip_path.exists():
			zip_path.unlink()
		shutil.move(str(tmp_zip), str(zip_path))
	return zip_path


def main(argv=None):
	parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
	parser.add_argument("--version", required=True)
	parser.add_argument("--target-dir", required=True, type=pathlib.Path)
	parser.add_argument("--out", required=True, type=pathlib.Path)
	parser.add_argument("--sbom", type=pathlib.Path)
	parser.add_argument("--licenses", type=pathlib.Path)
	parser.add_argument("--commit")
	parser.add_argument("--build", action="store_true", help="run cargo build --release --locked first")
	try:
		args = parser.parse_args(argv)
	except SystemExit as err:
		return 2 if err.code else 0
	try:
		if args.build:
			cmd = ["cargo", "build", "--release", "--locked", "-p", "reforgeon-cli"]
			if (REPO / "crates" / "reforgeon-app").is_dir():
				cmd += ["-p", "reforgeon-app", "-p", "reforgeon-player"]
			run(cmd)
		commit = args.commit or run(["git", "rev-parse", "HEAD"])
		if not re.fullmatch(r"[0-9a-f]{40}", commit):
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
		zip_path = package(args.version, args.target_dir, args.out, sbom, licenses, commit, epoch, rustc, os.environ.get("RUSTFLAGS", ""))
	except (PackageError, OSError) as err:
		print(f"package_windows: {err}", file=sys.stderr)
		return 1
	print(f"package_windows: wrote {zip_path.name}, {zip_path.stat().st_size} bytes, sha256 {sha256_file(zip_path)}")
	with zipfile.ZipFile(zip_path) as zf:
		for info in zf.infolist():
			if not info.is_dir():
				print(f"  {info.filename} {info.file_size}")
	return 0


if __name__ == "__main__":
	sys.exit(main())
