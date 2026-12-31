"""CycloneDX 1.5 SBOM generator (EPIC-017 D-9, owner decision Q-7).

gen_sbom.py --out dist/SBOM.cdx.json [--metadata FILE] [--lock Cargo.lock]
            [--commit HASH] [--root-package NAME ...]

Own generator from `cargo metadata --locked`: no third-party tool. The
timestamp comes from SOURCE_DATE_EPOCH (the commit time when unset) and the
serial number is derived from the commit hash, so two runs on one commit give
identical bytes. The structure is checked by `validate_structure`; conformance
to the CycloneDX JSON schema is NOT validated with an external validator.
Exit 0 on success, 1 on a failed build of the document, 2 on a usage error.
"""

import argparse
import datetime
import json
import os
import pathlib
import re
import subprocess
import sys
import tomllib
import uuid

REPO = pathlib.Path(__file__).resolve().parent.parent.parent
DEFAULT_ROOTS = ("reforgeon-cli", "reforgeon-app", "reforgeon-player")


def run(args, cwd=REPO):
	res = subprocess.run(args, cwd=cwd, capture_output=True, text=True, encoding="utf-8", check=False)
	if res.returncode != 0:
		raise RuntimeError(f"{' '.join(args[:2])} failed: {res.stderr.strip()}")
	return res.stdout.strip()


def load_metadata(path):
	if path:
		return json.loads(pathlib.Path(path).read_text(encoding="utf-8"))
	return json.loads(run(["cargo", "metadata", "--format-version", "1", "--locked"]))


def lock_checksums(lock_path):
	data = tomllib.loads(pathlib.Path(lock_path).read_text(encoding="utf-8"))
	return {(p["name"], p["version"]): p.get("checksum") for p in data.get("package", [])}


def release_packages(meta, roots):
	"""(packages by id, edges by id) over the normal dependencies of the root packages."""
	by_id = {p["id"]: p for p in meta["packages"]}
	nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
	members = set(meta["workspace_members"])
	start = [p["id"] for p in meta["packages"] if p["name"] in roots and p["id"] in members]
	if not start:
		raise RuntimeError(f"none of the root packages {sorted(roots)} is in the workspace")
	seen = set(start)
	edges = {}
	stack = list(start)
	while stack:
		cur = stack.pop()
		out = []
		for dep in nodes.get(cur, {}).get("deps", []):
			kinds = dep.get("dep_kinds") or [{"kind": None}]
			if not any(k.get("kind") is None for k in kinds):
				continue
			out.append(dep["pkg"])
			if dep["pkg"] not in seen:
				seen.add(dep["pkg"])
				stack.append(dep["pkg"])
		edges[cur] = out
	return {i: by_id[i] for i in seen}, edges, start


def purl(pkg):
	return f"pkg:cargo/{pkg['name']}@{pkg['version']}"


def source_kind(pkg):
	src = pkg.get("source")
	if not src:
		return "workspace"
	return src.split("+", 1)[0]


def epoch_to_iso(epoch):
	return datetime.datetime.fromtimestamp(int(epoch), datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def build_bom(meta, checksums, commit, epoch, roots=DEFAULT_ROOTS):
	pkgs, edges, start = release_packages(meta, set(roots))
	refs = {}
	components = []
	for pid, pkg in pkgs.items():
		ref = purl(pkg)
		if ref in refs.values():
			raise RuntimeError(f"two packages share {ref}")
		refs[pid] = ref
		comp = {
			"type": "library",
			"bom-ref": ref,
			"name": pkg["name"],
			"version": pkg["version"],
			"purl": ref,
			"properties": [{"name": "cargo:source", "value": source_kind(pkg)}],
		}
		if pkg.get("license"):
			comp["licenses"] = [{"expression": pkg["license"]}]
		checksum = checksums.get((pkg["name"], pkg["version"]))
		if checksum:
			if not re.fullmatch(r"[0-9a-f]{64}", checksum):
				raise RuntimeError(f"{ref}: Cargo.lock checksum is not SHA-256 hex")
			comp["hashes"] = [{"alg": "SHA-256", "content": checksum}]
		components.append(comp)
	components.sort(key=lambda c: c["bom-ref"])
	dependencies = [
		{"ref": refs[pid], "dependsOn": sorted({refs[d] for d in deps})}
		for pid, deps in edges.items()
	]
	dependencies.sort(key=lambda d: d["ref"])
	workspace_version = sorted({pkgs[s]["version"] for s in start})[0]
	return {
		"bomFormat": "CycloneDX",
		"specVersion": "1.5",
		"serialNumber": "urn:uuid:" + str(uuid.UUID(commit[:32])),
		"version": 1,
		"metadata": {
			"timestamp": epoch_to_iso(epoch),
			"component": {
				"type": "application",
				"bom-ref": "reforgeon",
				"name": "reforgeon",
				"version": workspace_version,
				"properties": [{"name": "git:commit", "value": commit}],
			},
		},
		"components": components,
		"dependencies": dependencies,
	}


def validate_structure(bom):
	"""Structural checks only: required fields, unique refs, resolvable dependencies."""
	problems = []
	for key in ("bomFormat", "specVersion", "serialNumber", "version", "metadata", "components"):
		if key not in bom:
			problems.append(f"missing top-level field {key}")
	if bom.get("bomFormat") != "CycloneDX":
		problems.append("bomFormat is not CycloneDX")
	if bom.get("specVersion") != "1.5":
		problems.append("specVersion is not 1.5")
	if not re.fullmatch(r"urn:uuid:[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}", str(bom.get("serialNumber", ""))):
		problems.append("serialNumber is not a urn:uuid")
	if not re.fullmatch(r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ", str(bom.get("metadata", {}).get("timestamp", ""))):
		problems.append("metadata.timestamp is not an ISO 8601 UTC time")
	refs = []
	main = bom.get("metadata", {}).get("component")
	if not main or not all(main.get(k) for k in ("type", "name", "version", "bom-ref")):
		problems.append("metadata.component lacks type, name, version or bom-ref")
	else:
		refs.append(main["bom-ref"])
	for comp in bom.get("components", []):
		for key in ("type", "name", "version", "bom-ref", "purl"):
			if not comp.get(key):
				problems.append(f"component {comp.get('name', '?')} lacks {key}")
		refs.append(comp.get("bom-ref"))
		for h in comp.get("hashes", []):
			if h.get("alg") != "SHA-256" or not re.fullmatch(r"[0-9a-f]{64}", h.get("content", "")):
				problems.append(f"component {comp.get('name')} has a malformed hash")
	if len(refs) != len(set(refs)):
		problems.append("bom-ref values are not unique")
	known = set(refs)
	for dep in bom.get("dependencies", []):
		for r in [dep.get("ref")] + dep.get("dependsOn", []):
			if r not in known:
				problems.append(f"dependency refers to unknown ref {r}")
	return problems


def serialise(bom):
	return json.dumps(bom, indent=2, sort_keys=True, ensure_ascii=True) + "\n"


def main(argv=None):
	parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
	parser.add_argument("--out", required=True, type=pathlib.Path)
	parser.add_argument("--metadata", type=pathlib.Path)
	parser.add_argument("--lock", type=pathlib.Path, default=REPO / "Cargo.lock")
	parser.add_argument("--commit")
	parser.add_argument("--root-package", action="append", dest="roots")
	try:
		args = parser.parse_args(argv)
	except SystemExit as err:
		return 2 if err.code else 0
	try:
		commit = args.commit or run(["git", "rev-parse", "HEAD"])
		if not re.fullmatch(r"[0-9a-f]{40}", commit):
			raise RuntimeError("the commit is not a 40-digit hash")
		epoch = os.environ.get("SOURCE_DATE_EPOCH") or run(["git", "show", "-s", "--format=%ct", commit])
		if not re.fullmatch(r"[0-9]{1,12}", epoch):
			raise RuntimeError("SOURCE_DATE_EPOCH is not a number")
		bom = build_bom(load_metadata(args.metadata), lock_checksums(args.lock), commit, epoch, args.roots or DEFAULT_ROOTS)
		problems = validate_structure(bom)
		if problems:
			raise RuntimeError("; ".join(problems))
		args.out.parent.mkdir(parents=True, exist_ok=True)
		with open(args.out, "w", encoding="utf-8", newline="\n") as fh:
			fh.write(serialise(bom))
	except (OSError, RuntimeError, KeyError, ValueError, json.JSONDecodeError, tomllib.TOMLDecodeError) as err:
		print(f"gen_sbom: {err}", file=sys.stderr)
		return 1
	print(f"gen_sbom: {len(bom['components'])} components written to {args.out.name}")
	return 0


if __name__ == "__main__":
	sys.exit(main())
