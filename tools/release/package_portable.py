"""Portable archives for Windows ARM64, Linux x64 and Linux ARM64 (EPIC-024 TASK-461).

package_portable.py --target windows-arm64|linux-x64|linux-arm64 --version X.Y.Z
                    --target-dir target/release --out dist/
                    [--sbom FILE] [--licenses FILE] [--commit HASH]

Stages reforgeon-X.Y.Z/ (a flat folder: the two programs, the licences, the
notices, the SBOM, a README and MANIFEST.json) in a private temporary
directory and writes a deterministic archive named by tools/release/targets.toml
(a zip for Windows, a tar.gz for Linux), then checks the staged folder and the
archive with check_content_portable.py. Every program must be a 64-bit image
of the target's CPU: a PE file for Windows, an ELF file for Linux; anything
else fails closed. macOS has its own packager (package_macos.py). Standard
library only. Exit 0 on success, 1 on a failed step, 2 on a usage error.
"""

import argparse
import gzip
import hashlib
import importlib.util
import io
import json
import os
import pathlib
import re
import shutil
import stat
import string
import subprocess
import sys
import tarfile
import tempfile
import time
import tomllib
import zipfile

HERE = pathlib.Path(__file__).resolve().parent
REPO = HERE.parent.parent
REPO_URL = "https://github.com/AlexGalhardo/reforgeon"
VERSION_RE = re.compile(r"^[0-9]+\.[0-9]+\.[0-9]+\Z")
COMMIT_RE = re.compile(r"^[0-9a-f]{40}\Z")
LICENCE_FILES = ["LICENSE.md", "LICENSE-MIT", "LICENSE-APACHE", "LICENSE-AGPL-3.0", "THIRD_PARTY_NOTICES.md"]
ZIP_MIN_EPOCH = 315532800
EXEC_MODE = 0o755
FILE_MODE = 0o644
PACKAGED = ("windows-arm64", "linux-x64", "linux-arm64")
TEMPLATES = {"README-PORTABLE.txt": "README-PORTABLE.txt.template", "README-LINUX.txt": "README-LINUX.txt.template"}


class PackageError(Exception):
	pass


def _load(name):
	spec = importlib.util.spec_from_file_location(f"release_{name}", HERE / f"{name}.py")
	module = importlib.util.module_from_spec(spec)
	sys.modules[spec.name] = module
	spec.loader.exec_module(module)
	return module


exe_formats = _load("exe_formats")


def load_targets(path=HERE / "targets.toml"):
	with open(path, "rb") as fh:
		return tomllib.load(fh)


def sha256_bytes(data):
	return hashlib.sha256(data).hexdigest()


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


def check_program(data, target, label):
	"""A program of the right kind and CPU, or PackageError."""
	try:
		image = exe_formats.parse_pe(data) if target["exe_kind"] == "pe" else exe_formats.parse_elf(data)
	except exe_formats.FormatError as err:
		raise PackageError(f"{label}: {err}") from err
	if image.cpu != target["cpu"]:
		raise PackageError(f"{label}: built for {image.cpu}, the target is {target['cpu']}")
	return image


def glibc_floor(path=HERE / "linux-glibc-minimum.txt"):
	text = pathlib.Path(path).read_text(encoding="utf-8").strip()
	if not re.fullmatch(r"[0-9]+\.[0-9]+", text):
		raise PackageError("the glibc floor file must hold a number like 2.35")
	return text


def run(args, cwd=REPO):
	res = subprocess.run(args, cwd=cwd, capture_output=True, text=True, encoding="utf-8", check=False)
	if res.returncode != 0:
		raise PackageError(f"{' '.join(str(a) for a in args[:3])} failed: {(res.stderr or res.stdout).strip()[:300]}")
	return res.stdout.strip()


def readme(target, version, commit, statement):
	name = target["readme"]
	template = string.Template((HERE / "portable" / TEMPLATES[name]).read_text(encoding="utf-8"))
	return template.substitute(
		version=version, commit=commit, statement=statement, repo_url=REPO_URL,
		cpu_text="ARM64" if target["cpu"] == "arm64" else "x64", glibc=glibc_floor(),
	).encode("utf-8")


def stage(root, name, target, version, target_dir, sbom, licenses, commit, repo, rustc, epoch, statement):
	"""Create reforgeon-X.Y.Z under root; return (path, {relative name: intended mode})."""
	top = pathlib.Path(root) / f"reforgeon-{version}"
	top.mkdir()
	modes = {}
	files = {}
	for exe in target["executables"]:
		src = pathlib.Path(target_dir) / exe
		if not src.is_file():
			raise PackageError(f"{exe} not found in the target directory")
		data = src.read_bytes()
		check_program(data, target, exe)
		files[exe] = data
		modes[exe] = EXEC_MODE if target["os"] == "linux" else FILE_MODE
	for lic in LICENCE_FILES:
		src = pathlib.Path(repo) / lic
		if not src.is_file():
			raise PackageError(f"{lic} not found in the repository")
		files[lic] = src.read_bytes()
	if not pathlib.Path(sbom).is_file():
		raise PackageError(f"SBOM {sbom} not found: run gen_sbom.py first")
	files["SBOM.cdx.json"] = pathlib.Path(sbom).read_bytes()
	if not pathlib.Path(licenses).is_file():
		raise PackageError(f"{licenses} not found: run gen_licenses.py first")
	files["THIRD_PARTY_LICENSES.txt"] = pathlib.Path(licenses).read_bytes()
	files[target["readme"]] = readme(target, version, commit, statement)
	listed = []
	for rel in sorted(files):
		modes.setdefault(rel, FILE_MODE)
		listed.append({"path": rel, "size": len(files[rel]), "sha256": sha256_bytes(files[rel]), "mode": oct(modes[rel])})
	manifest = {
		"schema_version": 1,
		"version": version,
		"commit": commit,
		"target": target["triple"],
		"signing": "unsigned",
		"build": {"rustc": rustc, "source_date_epoch": str(epoch), "target_name": name},
		"files": listed,
	}
	files["MANIFEST.json"] = (json.dumps(manifest, indent=2, sort_keys=True) + "\n").encode("utf-8")
	modes["MANIFEST.json"] = FILE_MODE
	for rel, data in files.items():
		(top / rel).write_bytes(data)
		os.chmod(top / rel, modes[rel])
	return top, modes


def write_zip(top, modes, zip_path, epoch):
	date_time = time.gmtime(max(int(epoch), ZIP_MIN_EPOCH))[:6]
	top = pathlib.Path(top)
	with zipfile.ZipFile(zip_path, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as zf:
		root = zipfile.ZipInfo(top.name + "/", date_time)
		root.create_system = 3
		root.external_attr = (stat.S_IFDIR | 0o755) << 16
		zf.writestr(root, b"")
		for p in sorted(top.iterdir(), key=lambda q: q.name):
			info = zipfile.ZipInfo(f"{top.name}/{p.name}", date_time)
			info.create_system = 3
			info.external_attr = (stat.S_IFREG | modes[p.name]) << 16
			zf.writestr(info, p.read_bytes(), compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)


def write_tar_gz(top, modes, archive_path, epoch):
	"""Deterministic tar.gz: sorted entries, owner 0:0 with no names, fixed times and modes, no gzip name or time."""
	top = pathlib.Path(top)
	mtime = max(int(epoch), 0)
	raw = io.BytesIO()
	with tarfile.open(fileobj=raw, mode="w", format=tarfile.USTAR_FORMAT) as tf:
		def entry(name, kind, mode, size=0):
			info = tarfile.TarInfo(name)
			info.type = kind
			info.mode = mode
			info.size = size
			info.mtime = mtime
			info.uid = info.gid = 0
			info.uname = info.gname = ""
			return info

		tf.addfile(entry(top.name + "/", tarfile.DIRTYPE, 0o755))
		for p in sorted(top.iterdir(), key=lambda q: q.name):
			data = p.read_bytes()
			tf.addfile(entry(f"{top.name}/{p.name}", tarfile.REGTYPE, modes[p.name], len(data)), io.BytesIO(data))
	with open(archive_path, "wb") as out:
		with gzip.GzipFile(filename="", mode="wb", fileobj=out, compresslevel=9, mtime=0) as gz:
			gz.write(raw.getvalue())


def run_check(name, target_path):
	args = [sys.executable, "-I", str(HERE / "check_content_portable.py"), str(target_path), "--target", name]
	res = subprocess.run(args, capture_output=True, text=True, encoding="utf-8", check=False)
	if res.returncode != 0:
		raise PackageError("content check failed:\n" + res.stderr.strip())


def package(name, version, target_dir, out, sbom, licenses, commit, epoch, rustc, repo=REPO):
	targets = load_targets()["targets"]
	if name not in PACKAGED or name not in targets:
		raise PackageError(f"{name!r} is not a target of package_portable.py")
	target = targets[name]
	if not VERSION_RE.match(version):
		raise PackageError(f"version {version!r} is not X.Y.Z")
	if workspace_version(repo) != version:
		raise PackageError("the version differs from the workspace version in Cargo.toml")
	statement = (HERE / "non_affiliation.txt").read_text(encoding="utf-8").strip()
	out = pathlib.Path(out)
	out.mkdir(parents=True, exist_ok=True)
	archive = out / target["asset"].format(version=version)
	with tempfile.TemporaryDirectory(prefix="reforgeon-stage-") as tmp:
		top, modes = stage(tmp, name, target, version, target_dir, sbom, licenses, commit, repo, rustc, epoch, statement)
		run_check(name, top)
		tmp_archive = pathlib.Path(tmp) / "out.archive"
		if target["format"] == "zip":
			write_zip(top, modes, tmp_archive, epoch)
		else:
			write_tar_gz(top, modes, tmp_archive, epoch)
		run_check(name, tmp_archive)
		if archive.exists():
			archive.unlink()
		shutil.move(str(tmp_archive), str(archive))
	return archive


def main(argv=None):
	parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
	parser.add_argument("--target", required=True, choices=PACKAGED)
	parser.add_argument("--version", required=True)
	parser.add_argument("--target-dir", required=True, type=pathlib.Path)
	parser.add_argument("--out", required=True, type=pathlib.Path)
	parser.add_argument("--sbom", type=pathlib.Path)
	parser.add_argument("--licenses", type=pathlib.Path)
	parser.add_argument("--commit")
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
		archive = package(args.target, args.version, args.target_dir, args.out, sbom, licenses, commit, epoch, rustc)
	except (PackageError, OSError, tomllib.TOMLDecodeError) as err:
		print(f"package_portable: {err}", file=sys.stderr)
		return 1
	print(f"package_portable: wrote {archive.name}, {archive.stat().st_size} bytes, sha256 {sha256_bytes(archive.read_bytes())}")
	return 0


if __name__ == "__main__":
	sys.exit(main())
