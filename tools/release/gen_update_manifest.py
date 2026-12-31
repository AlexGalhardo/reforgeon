"""Update manifest generator (EPIC-023 TASK-447, D-4).

gen_update_manifest.py manifest --zip dist/reforgeon-X.Y.Z-windows-x64-portable.zip
                                --sums dist/SHA256SUMS --tag vX.Y.Z --minimum-version A.B.C
                                [--platform windows-x64] [--revoked-key-id ID ...]
                                [--released-at-epoch N] --out dist/update-manifest-windows-x64.json
gen_update_manifest.py comment manifest|sums --version X.Y.Z [--platform windows-x64]

`manifest` writes the manifest the launcher verifies with a minisign signature.
Everything in it is measured from the zip, never typed: sizes and SHA-256
values are recomputed, the SHA256SUMS file is verified first, the archive is
read in memory (never extracted) and compared with its inner MANIFEST.json and
with the allow-list of check_content.py, which runs first. `comment` prints
the trusted-comment string to give to `minisign -t` (the manifest and
SHA256SUMS have distinct comments, so a signature over one is never valid for
the other). No key is read or created here. The output is byte-stable.
Exit 0 on success, 1 on a refused input, 2 on a usage error.
"""

import argparse
import datetime
import hashlib
import json
import pathlib
import re
import subprocess
import sys
import tomllib
import zipfile

HERE = pathlib.Path(__file__).resolve().parent
REPO = HERE.parent.parent
PRODUCT = "reforgeon"
SCHEMA_VERSION = 1
MAX_MANIFEST_BYTES = 16384
MAX_ARTEFACT_BYTES = 268435456
MAX_EXPANDED_BYTES = 536870912
MAX_ENTRIES = 32
CHUNK = 1 << 16
PART = r"(?:0|[1-9][0-9]{0,3})"
VERSION_RE = re.compile(rf"^{PART}\.{PART}\.{PART}\Z")
TAG_RE = re.compile(rf"^v({PART}\.{PART}\.{PART})\Z")
PLATFORM_RE = re.compile(r"^[a-z0-9]+(?:-[a-z0-9]+)*\Z")
KEY_ID_RE = re.compile(r"^[0-9A-F]{16}\Z")
SUMS_LINE_RE = re.compile(r"^([0-9a-f]{64})  ([^/\\\x00-\x1f]+)$")
SHA_RE = re.compile(r"^[0-9a-f]{64}\Z")
RELEASE_URL = "https://github.com/AlexGalhardo/reforgeon/releases/download/v{version}/{name}"


class ManifestError(Exception):
	pass


def manifest_trusted_comment(platform, version):
	return f"reforgeon update {platform} {version}"


def sums_trusted_comment(version):
	return f"reforgeon sha256sums {version}"


def version_tuple(version):
	return tuple(int(p) for p in version.split("."))


def sha256_file(path):
	digest = hashlib.sha256()
	with open(path, "rb") as fh:
		while chunk := fh.read(CHUNK):
			digest.update(chunk)
	return digest.hexdigest()


def verify_sums(sums_path, zip_name):
	"""Strictly verify SHA256SUMS (every listed file next to it) and return {name: sha256}."""
	sums_path = pathlib.Path(sums_path)
	try:
		raw = sums_path.read_bytes()
		text = raw.decode("utf-8")
	except (OSError, UnicodeDecodeError) as err:
		raise ManifestError(f"cannot read {sums_path.name}: {err}") from err
	if not text or not text.endswith("\n") or "\r" in text:
		raise ManifestError(f"{sums_path.name} must be non-empty, LF-terminated text without CR")
	listed = {}
	for no, line in enumerate(text.split("\n")[:-1], 1):
		m = SUMS_LINE_RE.match(line)
		if not m:
			raise ManifestError(f"{sums_path.name} line {no} is malformed (expected '<sha256>  <name>' without a path)")
		digest, name = m.groups()
		if name in listed or name in (".", ".."):
			raise ManifestError(f"{sums_path.name} line {no}: {name!r} is invalid or listed twice")
		target = sums_path.parent / name
		if target.is_symlink() or not target.is_file():
			raise ManifestError(f"{name} is listed in {sums_path.name} but is missing")
		if sha256_file(target) != digest:
			raise ManifestError(f"{name} does not match its checksum in {sums_path.name}")
		listed[name] = digest
	if zip_name not in listed:
		raise ManifestError(f"{zip_name} is not listed in {sums_path.name}")
	return listed


def run_content_check(zip_path):
	res = subprocess.run(
		[sys.executable, "-I", str(HERE / "check_content.py"), str(zip_path)],
		capture_output=True, text=True, encoding="utf-8", check=False,
	)
	if res.returncode != 0:
		raise ManifestError("content check failed on the archive:\n" + res.stderr.strip())


def measure_members(zip_path, root):
	"""{name: (size, sha256, data_for_inner_manifest or None)} measured by reading the zip in memory."""
	out = {}
	total = 0
	try:
		zf = zipfile.ZipFile(zip_path)
	except (zipfile.BadZipFile, OSError) as err:
		raise ManifestError(f"cannot read the archive: {err}") from err
	with zf:
		infos = zf.infolist()
		if len(infos) > MAX_ENTRIES:
			raise ManifestError(f"the archive has {len(infos)} entries, more than {MAX_ENTRIES}")
		for info in infos:
			if info.is_dir():
				if info.filename != root + "/":
					raise ManifestError(f"unexpected directory entry {info.filename!r}")
				continue
			prefix = root + "/"
			if not info.filename.startswith(prefix) or "/" in info.filename[len(prefix):]:
				raise ManifestError(f"entry {info.filename!r} is not directly inside {root}/")
			name = info.filename[len(prefix):]
			if name in out:
				raise ManifestError(f"duplicate entry {name!r}")
			digest = hashlib.sha256()
			size = 0
			keep = bytearray() if name == "MANIFEST.json" else None
			with zf.open(info) as fh:
				while chunk := fh.read(CHUNK):
					size += len(chunk)
					total += len(chunk)
					if total > MAX_EXPANDED_BYTES:
						raise ManifestError("the archive expands beyond the cap")
					digest.update(chunk)
					if keep is not None:
						if len(keep) + len(chunk) > MAX_MANIFEST_BYTES:
							raise ManifestError("the inner MANIFEST.json is too large")
						keep += chunk
			out[name] = (size, digest.hexdigest(), bytes(keep) if keep is not None else None)
	return out


def expected_files(allowlist_path):
	data = tomllib.loads(pathlib.Path(allowlist_path).read_text(encoding="utf-8"))
	return list(data["portable"]["files"])


def check_inner_manifest(inner_bytes, measured, version):
	try:
		inner = json.loads(inner_bytes.decode("utf-8"))
	except (UnicodeDecodeError, json.JSONDecodeError) as err:
		raise ManifestError(f"the inner MANIFEST.json is not valid JSON: {err}") from err
	if not isinstance(inner, dict) or inner.get("schema_version") != 1:
		raise ManifestError("the inner MANIFEST.json has an unknown schema")
	if inner.get("version") != version:
		raise ManifestError(f"the inner MANIFEST.json says version {inner.get('version')!r}, expected {version}")
	listed = inner.get("files")
	if not isinstance(listed, list):
		raise ManifestError("the inner MANIFEST.json has no files list")
	seen = {}
	for entry in listed:
		if not isinstance(entry, dict) or set(entry) != {"path", "size", "sha256"}:
			raise ManifestError("an inner MANIFEST.json entry has unexpected fields")
		seen[entry["path"]] = entry
	expected_names = {n for n in measured if n != "MANIFEST.json"}
	if set(seen) != expected_names:
		diff = sorted(set(seen) ^ expected_names)
		raise ManifestError(f"the inner MANIFEST.json file list differs from the archive: {diff}")
	for name, entry in seen.items():
		size, digest, _ = measured[name]
		if entry["size"] != size or entry["sha256"] != digest:
			raise ManifestError(f"the inner MANIFEST.json entry for {name} does not match the measured file")


def released_at(epoch):
	return datetime.datetime.fromtimestamp(int(epoch), datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def tag_epoch(tag, repo):
	res = subprocess.run(
		["git", "log", "-1", "--format=%ct", f"refs/tags/{tag}^{{commit}}"],
		cwd=repo, capture_output=True, text=True, encoding="utf-8", check=False,
	)
	if res.returncode != 0 or not re.fullmatch(r"[0-9]{1,12}", res.stdout.strip()):
		raise ManifestError(f"cannot read the commit time of tag {tag}: pass --released-at-epoch")
	return res.stdout.strip()


def build_manifest(zip_path, sums_path, tag, minimum_version, platform, epoch, revoked_ids=(), allowlist=None):
	m = TAG_RE.match(tag)
	if not m:
		raise ManifestError(f"tag {tag!r} is not vX.Y.Z (digits only, no leading zeros, at most 9999 per part)")
	version = m.group(1)
	if not VERSION_RE.match(minimum_version):
		raise ManifestError(f"minimum version {minimum_version!r} is not X.Y.Z")
	if version_tuple(minimum_version) > version_tuple(version):
		raise ManifestError(f"minimum version {minimum_version} is above the release version {version}")
	if not PLATFORM_RE.match(platform):
		raise ManifestError(f"platform {platform!r} is not a lower-case identifier")
	for key_id in revoked_ids:
		if not KEY_ID_RE.match(key_id):
			raise ManifestError(f"revoked key id {key_id!r} is not 16 upper-case hex digits")
	if not re.fullmatch(r"[0-9]{1,12}", str(epoch)):
		raise ManifestError("the release time is not an epoch number")
	zip_path = pathlib.Path(zip_path)
	name = zip_path.name
	if name != f"reforgeon-{version}-{platform}-portable.zip":
		raise ManifestError(f"archive name {name!r} is not reforgeon-{version}-{platform}-portable.zip")
	if not zip_path.is_file() or zip_path.is_symlink():
		raise ManifestError(f"{name} is not a regular file")
	size = zip_path.stat().st_size
	if size == 0 or size > MAX_ARTEFACT_BYTES:
		raise ManifestError(f"archive size {size} is zero or above {MAX_ARTEFACT_BYTES}")
	sums = verify_sums(sums_path, name)
	digest = sha256_file(zip_path)
	if sums[name] != digest:
		raise ManifestError(f"{name} does not match its checksum in SHA256SUMS")
	run_content_check(zip_path)
	root = f"reforgeon-{version}"
	measured = measure_members(zip_path, root)
	wanted = sorted(expected_files(allowlist or HERE / "allowlist.toml"))
	if sorted(measured) != wanted:
		raise ManifestError(f"the archive files differ from the layout: {sorted(set(measured) ^ set(wanted))}")
	for exe in ("reforgeon.exe", "reforgeon-app.exe", "reforgeon-player.exe"):
		if measured[exe][0] == 0:
			raise ManifestError(f"{exe} is empty")
	check_inner_manifest(measured["MANIFEST.json"][2], measured, version)
	manifest = {
		"schema_version": SCHEMA_VERSION,
		"product": PRODUCT,
		"platform": platform,
		"version": version,
		"minimum_version": minimum_version,
		"released_at": released_at(epoch),
		"artefact": {
			"name": name,
			"url": RELEASE_URL.format(version=version, name=name),
			"size": size,
			"sha256": digest,
		},
		"files": [{"name": n, "size": measured[n][0], "sha256": measured[n][1]} for n in sorted(measured)],
	}
	if revoked_ids:
		manifest["revoked_key_ids"] = sorted(set(revoked_ids))
	return manifest


def serialise(manifest):
	text = json.dumps(manifest, indent=2, sort_keys=True, ensure_ascii=True) + "\n"
	if len(text.encode("utf-8")) > MAX_MANIFEST_BYTES:
		raise ManifestError(f"the manifest is larger than {MAX_MANIFEST_BYTES} bytes")
	return text


def validate_shape(manifest):
	"""Structural self-check of the document that was built (what the launcher will parse)."""
	problems = []
	allowed = {"schema_version", "product", "platform", "version", "minimum_version", "released_at", "artefact", "files", "revoked_key_ids"}
	if set(manifest) - allowed:
		problems.append(f"unknown fields {sorted(set(manifest) - allowed)}")
	if manifest.get("schema_version") != 1 or manifest.get("product") != PRODUCT:
		problems.append("bad schema_version or product")
	if not VERSION_RE.match(str(manifest.get("version"))) or not VERSION_RE.match(str(manifest.get("minimum_version"))):
		problems.append("bad version or minimum_version")
	if not re.fullmatch(r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ", str(manifest.get("released_at"))):
		problems.append("bad released_at")
	art = manifest.get("artefact", {})
	if set(art) != {"name", "url", "size", "sha256"} or not SHA_RE.match(str(art.get("sha256"))):
		problems.append("bad artefact")
	for f in manifest.get("files", []):
		if set(f) != {"name", "size", "sha256"} or not SHA_RE.match(str(f.get("sha256"))):
			problems.append(f"bad file entry {f.get('name')}")
	return problems


def main(argv=None):
	parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
	sub = parser.add_subparsers(dest="cmd", required=True)
	gen = sub.add_parser("manifest")
	gen.add_argument("--zip", required=True, type=pathlib.Path)
	gen.add_argument("--sums", required=True, type=pathlib.Path)
	gen.add_argument("--tag", required=True)
	gen.add_argument("--minimum-version", required=True)
	gen.add_argument("--platform", default="windows-x64")
	gen.add_argument("--revoked-key-id", action="append", default=[], dest="revoked")
	gen.add_argument("--released-at-epoch")
	gen.add_argument("--out", required=True, type=pathlib.Path)
	com = sub.add_parser("comment")
	com.add_argument("kind", choices=["manifest", "sums"])
	com.add_argument("--version", required=True)
	com.add_argument("--platform", default="windows-x64")
	try:
		args = parser.parse_args(argv)
	except SystemExit as err:
		return 2 if err.code else 0
	try:
		if args.cmd == "comment":
			if not VERSION_RE.match(args.version) or not PLATFORM_RE.match(args.platform):
				raise ManifestError("bad version or platform")
			text = manifest_trusted_comment(args.platform, args.version) if args.kind == "manifest" else sums_trusted_comment(args.version)
			print(text)
			return 0
		epoch = args.released_at_epoch or tag_epoch(args.tag, REPO)
		manifest = build_manifest(args.zip, args.sums, args.tag, args.minimum_version, args.platform, epoch, args.revoked)
		problems = validate_shape(manifest)
		if problems:
			raise ManifestError("; ".join(problems))
		text = serialise(manifest)
		args.out.parent.mkdir(parents=True, exist_ok=True)
		with open(args.out, "w", encoding="utf-8", newline="\n") as fh:
			fh.write(text)
	except (ManifestError, OSError) as err:
		print(f"gen_update_manifest: {err}", file=sys.stderr)
		return 1
	print(f"gen_update_manifest: wrote {args.out.name} for {manifest['version']} ({len(manifest['files'])} files)")
	return 0


if __name__ == "__main__":
	sys.exit(main())
