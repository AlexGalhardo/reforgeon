"""Notice agreement check (EPIC-017 D-6).

check_notices.py [--notices THIRD_PARTY_NOTICES.md] [--metadata FILE] [--deny deny.toml]
                 [--root-package NAME ...]

Every third-party crate in the normal-dependency graph of the release binaries
must appear in the table of THIRD_PARTY_NOTICES.md (or in a grouped row whose
version cell says "see `Cargo.lock`") with the licence expression of the
`cargo metadata` output, and that expression must be satisfiable with the
licences of deny.toml. Exit 0 on pass, 1 on findings,
2 on a usage or input error.
"""

import argparse
import json
import pathlib
import re
import subprocess
import sys
import tomllib

REPO = pathlib.Path(__file__).resolve().parent.parent.parent
DEFAULT_ROOTS = ("reforgeon-cli", "reforgeon-app", "reforgeon-player")
GROUPED = "see `cargo.lock`"


def load_metadata(path):
	if path:
		return json.loads(pathlib.Path(path).read_text(encoding="utf-8"))
	res = subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked"], cwd=REPO, capture_output=True, text=True, encoding="utf-8", check=False)
	if res.returncode != 0:
		raise RuntimeError(f"cargo metadata failed: {res.stderr.strip()}")
	return json.loads(res.stdout)


def release_graph(meta, roots):
	"""Third-party packages reachable from the root packages through normal dependencies."""
	by_id = {p["id"]: p for p in meta["packages"]}
	nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
	start = [p["id"] for p in meta["packages"] if p["name"] in roots and p["id"] in set(meta["workspace_members"])]
	if not start:
		raise RuntimeError(f"none of the root packages {sorted(roots)} is in the workspace")
	seen = set(start)
	stack = list(start)
	while stack:
		cur = stack.pop()
		for dep in nodes.get(cur, {}).get("deps", []):
			kinds = dep.get("dep_kinds") or [{"kind": None}]
			if not any(k.get("kind") is None for k in kinds):
				continue
			if dep["pkg"] not in seen:
				seen.add(dep["pkg"])
				stack.append(dep["pkg"])
	return sorted(
		((by_id[i]["name"], by_id[i]["version"], by_id[i].get("license")) for i in seen if by_id[i].get("source")),
		key=lambda t: (t[0], t[1]),
	)


def norm_license(expr):
	"""Whitespace and `/` normalised; operands of a flat AND or OR list are sorted."""
	expr = re.sub(r"\s*/\s*", " OR ", expr)
	expr = re.sub(r"\s+", " ", expr).strip()
	if "(" not in expr:
		for op in (" OR ", " AND "):
			if op in expr and (" AND " if op == " OR " else " OR ") not in expr:
				return op.join(sorted(expr.split(op)))
	return expr


def base_version(version):
	"""Semver build metadata (`+spec-1.1.0`) does not identify a release."""
	return version.split("+", 1)[0]


def parse_table(text):
	"""Rows of the 'Distributed third-party code' table as (names, versions or None, licence)."""
	lines = text.splitlines()
	try:
		start = next(i for i, ln in enumerate(lines) if ln.strip() == "## Distributed third-party code")
	except StopIteration as err:
		raise ValueError("no '## Distributed third-party code' section") from err
	rows = []
	errors = []
	for ln in lines[start + 1:]:
		if ln.startswith("## "):
			break
		if not ln.startswith("|"):
			continue
		cells = [c.strip() for c in ln.strip().strip("|").split("|")]
		if len(cells) < 3 or cells[0].lower() == "crate" or set(cells[0]) <= set("- :"):
			continue
		names = re.findall(r"`([^`]+)`", cells[0])
		if not names:
			errors.append(f"notices row without a crate name: {ln.strip()[:60]}")
			continue
		vcell = cells[1]
		if vcell.lower() == GROUPED:
			versions = None
		else:
			versions = [v.strip() for v in vcell.split(",") if v.strip()]
			if len(versions) == 1:
				versions = versions * len(names)
			elif len(versions) != len(names):
				errors.append(f"notices row {names}: {len(names)} crates but {len(versions)} versions")
				continue
		rows.append((names, versions, norm_license(cells[2])))
	return rows, errors


def tokenise(expr):
	return re.findall(r"\(|\)|[A-Za-z0-9.+\-:]+", expr)


def satisfiable(expr, allowed):
	"""Evaluate an SPDX expression: OR needs one allowed side, AND needs both."""
	tokens = tokenise(expr)
	pos = 0

	def peek():
		return tokens[pos] if pos < len(tokens) else None

	def take():
		nonlocal pos
		if pos >= len(tokens):
			raise ValueError("unexpected end of expression")
		pos += 1
		return tokens[pos - 1]

	def atom():
		tok = take()
		if tok == "(":
			val = orexpr()
			if peek() != ")":
				raise ValueError("unbalanced parenthesis")
			take()
			return val
		if tok in ("AND", "OR", ")", "WITH"):
			raise ValueError(f"unexpected {tok}")
		val = tok in allowed
		if peek() == "WITH":
			take()
			take()
		return val

	def andexpr():
		val = atom()
		while peek() == "AND":
			take()
			rhs = atom()
			val = val and rhs
		return val

	def orexpr():
		val = andexpr()
		while peek() == "OR":
			take()
			rhs = andexpr()
			val = val or rhs
		return val

	if not tokens:
		raise ValueError("empty expression")
	val = orexpr()
	if pos != len(tokens):
		raise ValueError("trailing tokens")
	return val


def allowed_licenses(deny_path):
	data = tomllib.loads(pathlib.Path(deny_path).read_text(encoding="utf-8"))
	lic = data.get("licenses", {})
	exceptions = {}
	for ex in lic.get("exceptions", []):
		exceptions.setdefault(ex["crate"], set()).update(ex.get("allow", []))
	return set(lic.get("allow", [])), exceptions


REQUIRED_SECTIONS = ("## Downloaded, not distributed", "## Source", "## Never distributed")


def check_sections(text):
	"""The statements D-7 and D-19 require; the EPIC-016 text may still be pending."""
	lines = {ln.strip() for ln in text.splitlines()}
	return [f"THIRD_PARTY_NOTICES.md has no '{h}' section" for h in REQUIRED_SECTIONS if h not in lines]


def check(meta, roots, notices_text, deny_path, require_sections=False):
	findings = check_sections(notices_text) if require_sections else []
	try:
		rows, errors = parse_table(notices_text)
	except ValueError as err:
		return [str(err)]
	findings += errors
	by_name = {}
	for names, versions, lic in rows:
		for i, name in enumerate(names):
			by_name.setdefault(name, []).append((versions[i] if versions else None, lic))
	allowed, exceptions = allowed_licenses(deny_path)
	for name, version, lic in release_graph(meta, set(roots)):
		if not lic:
			findings.append(f"{name} {version}: no licence expression in cargo metadata")
			continue
		ok = set(allowed) | exceptions.get(name, set())
		try:
			# Normalised first: older crates write `MIT/Apache-2.0`, which is an OR.
			if not satisfiable(norm_license(lic), ok):
				findings.append(f"{name} {version}: licence '{lic}' is outside the allowed list")
		except ValueError as err:
			findings.append(f"{name} {version}: cannot parse licence '{lic}': {err}")
		entries = by_name.get(name)
		if not entries:
			findings.append(f"{name} {version}: missing from THIRD_PARTY_NOTICES.md")
			continue
		match = [e for e in entries if e[0] is None or base_version(e[0]) == base_version(version)]
		if not match:
			listed = ", ".join(sorted({e[0] for e in entries}))
			findings.append(f"{name} {version}: notices list version {listed}")
			continue
		if not any(e[1] == norm_license(lic) for e in match):
			findings.append(f"{name} {version}: notices say '{match[0][1]}', cargo metadata says '{norm_license(lic)}'")
	return findings


def main(argv=None):
	parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
	parser.add_argument("--notices", type=pathlib.Path, default=REPO / "THIRD_PARTY_NOTICES.md")
	parser.add_argument("--metadata", type=pathlib.Path, help="read cargo metadata JSON from a file instead of running cargo")
	parser.add_argument("--deny", type=pathlib.Path, default=REPO / "deny.toml")
	parser.add_argument("--root-package", action="append", dest="roots")
	try:
		args = parser.parse_args(argv)
	except SystemExit as err:
		return 2 if err.code else 0
	try:
		meta = load_metadata(args.metadata)
		text = args.notices.read_text(encoding="utf-8")
		findings = check(meta, args.roots or DEFAULT_ROOTS, text, args.deny, require_sections=True)
	except (OSError, RuntimeError, ValueError, KeyError, tomllib.TOMLDecodeError) as err:
		print(f"check_notices: {err}", file=sys.stderr)
		return 2
	for f in findings:
		print(f, file=sys.stderr)
	if not findings:
		print("check_notices: notices agree with the dependency graph")
	return 1 if findings else 0


if __name__ == "__main__":
	sys.exit(main())
