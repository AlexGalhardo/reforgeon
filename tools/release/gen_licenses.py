"""Third-party licence texts of the release (EPIC-017 D-6, open item a).

gen_licenses.py --out dist/THIRD_PARTY_LICENSES.txt [--metadata FILE]
                [--root-package NAME ...]

MIT, BSD and Apache-2.0 require the licence text and the copyright notice to
travel with the binaries. This collects the licence, copyright and notice
files that every third-party crate of the release graph ships in its own
package directory (the local cargo registry; no network), groups crates whose
files are byte-identical and writes one plain text file. Crates that publish
no such file fail the run unless licence_gaps.toml names that exact crate and
version (an owner-accepted gap); accepted gaps are listed in the output with
their licence expression and a warning. Standard library only.
Exit 0 on success, 1 on a failed step, 2 on a usage error.
"""

import argparse
import hashlib
import importlib.util
import json
import pathlib
import re
import subprocess
import sys
import tomllib

HERE = pathlib.Path(__file__).resolve().parent
REPO = HERE.parent.parent
GAPS_FILE = HERE / "licence_gaps.toml"
DEFAULT_ROOTS = ("reforgeon-cli", "reforgeon-app", "reforgeon-player")
NAME_RE = re.compile(r"^(LICEN[CS]E|COPYING|COPYRIGHT|NOTICE|UNLICEN[CS]E)([-_.].*)?$", re.I)
MAX_FILE_BYTES = 262144
RULE = "=" * 78


def load_sbom_module():
	spec = importlib.util.spec_from_file_location("release_gen_sbom_for_licenses", HERE / "gen_sbom.py")
	module = importlib.util.module_from_spec(spec)
	spec.loader.exec_module(module)
	return module


def load_metadata(path):
	if path:
		return json.loads(pathlib.Path(path).read_text(encoding="utf-8"))
	res = subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked"], cwd=REPO, capture_output=True, text=True, encoding="utf-8", check=False)
	if res.returncode != 0:
		raise RuntimeError(f"cargo metadata failed: {res.stderr.strip()[:300]}")
	return json.loads(res.stdout)


def licence_files(pkg_dir):
	"""Top-level licence-like regular files of one crate directory, sorted by name."""
	found = []
	for p in sorted(pathlib.Path(pkg_dir).iterdir(), key=lambda q: q.name):
		if p.is_symlink() or not p.is_file() or not NAME_RE.match(p.name):
			continue
		if p.stat().st_size > MAX_FILE_BYTES:
			raise RuntimeError(f"{p.name} in {pkg_dir} is larger than {MAX_FILE_BYTES} bytes")
		text = p.read_bytes().decode("utf-8", errors="replace").replace("\r\n", "\n").replace("\r", "\n")
		found.append((p.name, text.strip("\n") + "\n"))
	return found


def load_gaps(path=GAPS_FILE):
	data = tomllib.loads(pathlib.Path(path).read_text(encoding="utf-8"))
	return {(g["name"], g["version"]) for g in data.get("gap", [])}


def collect(meta, roots, gaps=frozenset()):
	"""(groups, missing): groups map the hash of a file text to its text and its crates."""
	pkgs, _, _ = load_sbom_module().release_packages(meta, set(roots))
	groups = {}
	missing = []
	for pkg in sorted(pkgs.values(), key=lambda p: (p["name"], p["version"])):
		if not pkg.get("source"):
			continue
		pkg_dir = pathlib.Path(pkg["manifest_path"]).parent
		files = licence_files(pkg_dir)
		if not files:
			if (pkg["name"], pkg["version"]) not in gaps:
				raise RuntimeError(f"{pkg['name']} {pkg['version']}: no licence file in its package and not in licence_gaps.toml")
			missing.append((pkg["name"], pkg["version"], pkg.get("license") or "no licence expression"))
			continue
		for fname, text in files:
			key = hashlib.sha256(text.encode("utf-8")).hexdigest()
			group = groups.setdefault(key, {"text": text, "crates": set(), "files": set()})
			group["crates"].add(f"{pkg['name']} {pkg['version']}")
			group["files"].add(fname)
	return groups, missing


def render(groups, missing):
	out = [
		"REFORGEON third-party licence texts",
		RULE,
		"",
		"The licence, copyright and notice files below are the ones the crates",
		"themselves publish, copied unchanged (line endings normalised). Crates",
		"with identical files are listed together. The licence expression of each",
		"crate is in THIRD_PARTY_NOTICES.md and SBOM.cdx.json.",
		"",
	]
	if missing:
		out += ["Crates that publish no licence file in their package", "-" * 52]
		out += [f"  {n} {v}: {lic}" for n, v, lic in missing]
		out += ["", "For these the licence expression is the only text available offline;", "see the crate's repository for the copyright notice.", ""]
	ordered = sorted(groups.values(), key=lambda g: (sorted(g["crates"])[0], sorted(g["files"])[0]))
	for g in ordered:
		out += [RULE, "Applies to: " + ", ".join(sorted(g["crates"])), "File: " + ", ".join(sorted(g["files"])), RULE, "", g["text"].rstrip("\n"), ""]
	return "\n".join(out) + "\n"


def main(argv=None):
	parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
	parser.add_argument("--out", required=True, type=pathlib.Path)
	parser.add_argument("--metadata", type=pathlib.Path)
	parser.add_argument("--root-package", action="append", dest="roots")
	try:
		args = parser.parse_args(argv)
	except SystemExit as err:
		return 2 if err.code else 0
	try:
		groups, missing = collect(load_metadata(args.metadata), args.roots or DEFAULT_ROOTS, load_gaps())
		if not groups:
			raise RuntimeError("no licence file found for any third-party crate: is the cargo registry present?")
		text = render(groups, missing)
		args.out.parent.mkdir(parents=True, exist_ok=True)
		with open(args.out, "w", encoding="utf-8", newline="\n") as fh:
			fh.write(text)
	except (OSError, RuntimeError, KeyError, ValueError, json.JSONDecodeError, tomllib.TOMLDecodeError) as err:
		print(f"gen_licenses: {err}", file=sys.stderr)
		return 1
	for n, v, _ in missing:
		print(f"gen_licenses: warning: {n} {v} publishes no licence file", file=sys.stderr)
	print(f"gen_licenses: {len(groups)} distinct texts, {len(missing)} crates without a file, written to {args.out.name}")
	return 0


if __name__ == "__main__":
	sys.exit(main())
