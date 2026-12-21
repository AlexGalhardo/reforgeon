"""Release notes generator (EPIC-017 D-10, D-16).

notes.py --version X.Y.Z --dist dist/ [--engine-status FILE] [--signing FILE]
         [--provenance none|verified] [--changelog CHANGELOG.md] [--records docs/release/test-records]
         [--tag-url-base URL] --out dist/RELEASE_NOTES.md

The notes are generated, never typed: the CHANGELOG.md section of the version
verbatim (it must hold only headings and linked-commit bullets, otherwise the
generator refuses) followed by fixed data tables. Nothing about a feature is
written here. Exit 0 on success, 1 on a refused input, 2 on a usage error.
"""

import argparse
import hashlib
import json
import pathlib
import re
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
REPO = HERE.parent.parent
REPO_URL = "https://github.com/AlexGalhardo/reforgeon"
VERSION_RE = re.compile(r"^[0-9]+\.[0-9]+\.[0-9]+\Z")
BULLET_RE = re.compile(r"^- .+ \(\[[0-9a-f]{7,40}\]\(https://github\.com/[^)\s]+/commit/[0-9a-f]{7,40}\)\)$")
GROUP_RE = re.compile(r"^### (Added|Changed|Fixed|Removed|Deprecated|Security)$")
NOT_PINNED = "engine not pinned in this release"
NOT_RECORDED = "engine reference not recorded in these notes"
UNSIGNED_NOTE = "Unsigned artefacts may trigger a Windows SmartScreen or security software warning."
NO_GAME_DATA = "No game, BIOS, firmware or generated code is included."


class NotesError(Exception):
	pass


def changelog_section(text, version):
	"""Heading and body of `## [version] - date`, verbatim, or None."""
	lines = text.splitlines()
	head = re.compile(r"^## \[" + re.escape(version) + r"\] - [0-9]{4}-[0-9]{2}-[0-9]{2}\s*$")
	for i, line in enumerate(lines):
		if head.match(line):
			body = [line]
			for rest in lines[i + 1:]:
				if rest.startswith("## "):
					break
				body.append(rest)
			while body and not body[-1].strip():
				body.pop()
			return "\n".join(body)
	return None


def check_section_shape(section):
	"""Only the heading, group headings, blank lines and linked-commit bullets."""
	bullets = 0
	for no, line in enumerate(section.splitlines()[1:], 2):
		if not line.strip() or GROUP_RE.match(line):
			continue
		if BULLET_RE.match(line):
			bullets += 1
			continue
		raise NotesError(f"changelog section line {no} is not a linked-commit bullet or a group heading: {line[:60]!r}")
	if bullets == 0:
		raise NotesError("changelog section lists no linked commit")


def engine_block(status_path):
	if status_path is None:
		# No status file says nothing about the pin, which may be built in (EPIC-016).
		return [("Reference", NOT_RECORDED)]
	try:
		data = json.loads(pathlib.Path(status_path).read_text(encoding="utf-8"))
	except (OSError, json.JSONDecodeError) as err:
		raise NotesError(f"cannot read the engine status: {err}") from err
	if not isinstance(data, dict):
		raise NotesError("engine status is not a JSON object")
	if data.get("ok") is False:
		err = data.get("error", {})
		if err.get("code") == "RF-ENGINE-008":
			return [("Reference", NOT_PINNED)]
		raise NotesError(f"engine status reports an error: {err.get('code', 'unknown')}")
	payload = data.get("data", data)
	ref = payload.get("engine") if isinstance(payload, dict) else None
	if not isinstance(ref, dict):
		raise NotesError("engine status has no 'engine' object")
	kind, commit, manifest = ref.get("kind"), ref.get("commit"), ref.get("toolchain_manifest_sha256")
	if not isinstance(kind, str) or not kind:
		raise NotesError("engine status has no kind")
	if not isinstance(commit, str) or not re.fullmatch(r"[0-9a-f]{40}", commit):
		raise NotesError("engine status commit is not a 40-digit hash")
	if not isinstance(manifest, str) or not re.fullmatch(r"[0-9a-f]{64}", manifest):
		raise NotesError("engine status manifest hash is not a SHA-256")
	return [("Kind", kind), ("Commit", commit), ("Toolchain manifest SHA-256", manifest)]


def signing_word(name, signing):
	"""`unsigned` unless a verification result says otherwise (D-16)."""
	entry = (signing or {}).get(name)
	if entry is None:
		return "unsigned"
	if entry == "checksummed only":
		return "checksummed only"
	if isinstance(entry, dict) and entry.get("verified") is True and isinstance(entry.get("scheme"), str) and entry["scheme"]:
		return f"signed ({entry['scheme']})"
	return "unsigned"


def sha256_file(path):
	digest = hashlib.sha256()
	with open(path, "rb") as fh:
		while chunk := fh.read(1 << 20):
			digest.update(chunk)
	return digest.hexdigest()


def content_check(zip_path):
	res = subprocess.run([sys.executable, "-I", str(HERE / "check_content.py"), str(zip_path)], capture_output=True, text=True, encoding="utf-8", check=False)
	if res.returncode != 0:
		raise NotesError("content check failed on " + pathlib.Path(zip_path).name + ": " + res.stderr.strip()[:300])


def artefacts(dist):
	dist = pathlib.Path(dist)
	zips = sorted(dist.glob("reforgeon-*-portable.zip"))
	if len(zips) != 1:
		raise NotesError(f"expected one portable zip in the dist directory, found {len(zips)}")
	files = list(zips)
	setups = sorted(dist.glob("reforgeon-*-windows-x64-setup.exe"))
	files.extend(setups)
	sbom = dist / "SBOM.cdx.json"
	if sbom.is_file():
		files.append(sbom)
	return files


def platform_rows(version, records, tag_url_base):
	rows = []
	for platform, record in (("windows-x64 (portable)", f"{version}-windows-x64-portable.md"), ("linux-x64", None), ("macos", None)):
		if record and records and (pathlib.Path(records) / record).is_file():
			rows.append((platform, f"[test record]({tag_url_base}/docs/release/test-records/{record})"))
		else:
			rows.append((platform, "untested"))
	return rows


def table(header, rows):
	out = ["| " + " | ".join(header) + " |", "| " + " | ".join("---" for _ in header) + " |"]
	out += ["| " + " | ".join(r) + " |" for r in rows]
	return "\n".join(out)


PROVENANCE_TEXT = {
	"none": "none",
	"verified": "verified with `gh attestation verify` (build provenance, not a signature)",
}


def build_notes(version, changelog_text, dist, engine_status=None, signing=None, records=None, allowlist=None, provenance="none", tag_url_base=None, run_check=True):
	if provenance not in PROVENANCE_TEXT:
		raise NotesError(f"provenance {provenance!r} is not one of {sorted(PROVENANCE_TEXT)}")
	if not VERSION_RE.match(version):
		raise NotesError(f"version {version!r} is not X.Y.Z")
	section = changelog_section(changelog_text, version)
	if section is None:
		raise NotesError(f"CHANGELOG.md has no '## [{version}] - YYYY-MM-DD' section")
	check_section_shape(section)
	files = artefacts(dist)
	if run_check:
		content_check(files[0])
	allowlist = pathlib.Path(allowlist or HERE / "allowlist.toml")
	tag_url_base = tag_url_base or f"{REPO_URL}/blob/v{version}"
	parts = [section, ""]
	parts += ["## Engine", "", table(["Field", "Value"], [(k, f"`{v}`" if k != "Reference" else v) for k, v in engine_block(engine_status)]), ""]
	rows = [(f"`{f.name}`", str(f.stat().st_size), f"`{sha256_file(f)}`", signing_word(f.name, signing)) for f in files]
	parts += ["## Artefacts", "", table(["File", "Size (bytes)", "SHA-256", "Signing"], rows)]
	if any(r[3] == "unsigned" for r in rows):
		parts += ["", UNSIGNED_NOTE]
	parts += ["", "## Provenance", "", table(["Attestation"], [(PROVENANCE_TEXT[provenance],)]), ""]
	parts += ["## Platforms", "", table(["Platform", "Test record"], platform_rows(version, records, tag_url_base)), ""]
	parts += ["## Content check", "", f"Passed. Allow-list SHA-256 `{sha256_file(allowlist)}`. {NO_GAME_DATA}", ""]
	return "\n".join(parts)


def main(argv=None):
	parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
	parser.add_argument("--version", required=True)
	parser.add_argument("--dist", required=True, type=pathlib.Path)
	parser.add_argument("--out", required=True, type=pathlib.Path)
	parser.add_argument("--engine-status", type=pathlib.Path)
	parser.add_argument("--signing", type=pathlib.Path, help="JSON of verified signing results per file name")
	parser.add_argument("--changelog", type=pathlib.Path, default=REPO / "CHANGELOG.md")
	parser.add_argument("--records", type=pathlib.Path, default=REPO / "docs" / "release" / "test-records")
	parser.add_argument("--provenance", default="none", choices=sorted(PROVENANCE_TEXT), help="result of gh attestation verify")
	parser.add_argument("--tag-url-base")
	try:
		args = parser.parse_args(argv)
	except SystemExit as err:
		return 2 if err.code else 0
	try:
		signing = json.loads(args.signing.read_text(encoding="utf-8")) if args.signing else None
		text = build_notes(
			args.version, args.changelog.read_text(encoding="utf-8"), args.dist, args.engine_status, signing,
			args.records, provenance=args.provenance, tag_url_base=args.tag_url_base,
		)
		args.out.parent.mkdir(parents=True, exist_ok=True)
		with open(args.out, "w", encoding="utf-8", newline="\n") as fh:
			fh.write(text)
	except (NotesError, OSError, json.JSONDecodeError) as err:
		print(f"notes: {err}", file=sys.stderr)
		return 1
	print(f"notes: wrote {args.out.name}")
	return 0


if __name__ == "__main__":
	sys.exit(main())
