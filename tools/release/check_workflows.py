"""Workflow lint for the release workflows (EPIC-017 TASK-320, TASK-321, TASK-322).

check_workflows.py <workflow.yml>...

This is NOT a YAML validator. It reads a small, strict subset of YAML (block
mappings and lists, block scalars, simple flow lists, `{}`) and fails closed
on anything else. It checks the properties that matter for a privileged
workflow: least permissions, pinned actions, no untrusted expression in a
shell, no unexpected secret, draft-only releases. Exit 0 on pass, 1 on
findings, 2 on a usage error.

Rules that name jobs (`publish`, `attest`, `sign`) are written so that a job
`sign` can be added later: it may use `MINISIGN_*` secrets, nothing else may.
"""

import argparse
import pathlib
import re
import sys

ALLOWED_ACTIONS = {
	"actions/checkout",
	"actions/upload-artifact",
	"actions/download-artifact",
	"actions/attest-build-provenance",
	"Swatinem/rust-cache",
}
# Jobs that may hold a write permission, and which ones.
WRITE_PERMISSIONS = {
	"publish": {"contents"},
	"attest": {"attestations", "id-token"},
}
SECRET_JOBS = {"sign": re.compile(r"^MINISIGN_[A-Z0-9_]+$")}
MAX_RETENTION_DAYS = 7
SHA_RE = re.compile(r"^[0-9a-f]{40}$")
KEY_RE = re.compile(r"""^(?P<k>"[^"]*"|'[^']*'|[A-Za-z0-9_][\w.\-/*]*)\s*:(?:\s+(?P<v>.*))?$""")


class YamlError(Exception):
	pass


def strip_comment(line):
	out, quote = [], None
	for i, ch in enumerate(line):
		if quote:
			if ch == quote:
				quote = None
		elif ch in "\"'":
			quote = ch
		elif ch == "#" and (i == 0 or line[i - 1] in " \t"):
			break
		out.append(ch)
	return "".join(out).rstrip()


def unquote(text):
	text = text.strip()
	if len(text) >= 2 and text[0] == text[-1] and text[0] in "\"'":
		return text[1:-1]
	return text


def scalar(text):
	text = text.strip()
	if text in ("", "~", "null"):
		return None
	if text.startswith(("&", "*", "!", "|*")):
		raise YamlError(f"anchors, aliases and tags are not supported: {text[:30]!r}")
	if text.startswith("[") and text.endswith("]"):
		inner = text[1:-1].strip()
		if "[" in inner or "{" in inner:
			raise YamlError("nested flow collections are not supported")
		return [scalar(p) for p in inner.split(",")] if inner else []
	if text.startswith("{") and not text.startswith("${{"):
		if text == "{}":
			return {}
		raise YamlError(f"flow mappings are not supported: {text[:30]!r}")
	text = unquote(text)
	if re.fullmatch(r"[0-9]+", text):
		return int(text)
	return text


class Parser:
	def __init__(self, text):
		self.lines = []
		for no, raw in enumerate(text.split("\n"), 1):
			if "\t" in raw[: len(raw) - len(raw.lstrip())]:
				raise YamlError(f"line {no}: tab indentation")
			self.lines.append((no, raw))
		self.pos = 0

	def peek(self):
		while self.pos < len(self.lines):
			no, raw = self.lines[self.pos]
			body = strip_comment(raw)
			if body.strip() == "" or body.strip() == "---":
				self.pos += 1
				continue
			return no, len(body) - len(body.lstrip()), body.strip()
		return None

	def parse(self):
		first = self.peek()
		if first is None:
			return {}
		value = self.block(first[1])
		if self.peek() is not None:
			raise YamlError(f"line {self.peek()[0]}: unexpected content")
		return value

	def block(self, indent):
		no, ind, body = self.peek()
		if body.startswith("- ") or body == "-":
			return self.sequence(ind)
		return self.mapping(ind)

	def sequence(self, indent):
		items = []
		while True:
			nxt = self.peek()
			if nxt is None or nxt[1] != indent or not (nxt[2].startswith("- ") or nxt[2] == "-"):
				if nxt is not None and nxt[1] > indent:
					raise YamlError(f"line {nxt[0]}: unexpected indentation in a list")
				return items
			no, _, body = nxt
			rest = body[1:].lstrip()
			if rest == "":
				self.pos += 1
				child = self.peek()
				items.append(self.block(child[1]) if child and child[1] > indent else None)
				continue
			inner = indent + (len(body) - len(rest))
			if KEY_RE.match(rest):
				self.lines[self.pos] = (no, " " * inner + rest)
				items.append(self.mapping(inner))
			else:
				self.pos += 1
				items.append(scalar(rest))

	def mapping(self, indent):
		result = {}
		while True:
			nxt = self.peek()
			if nxt is None or nxt[1] < indent:
				return result
			no, ind, body = nxt
			if ind > indent:
				raise YamlError(f"line {no}: unexpected indentation")
			if body.startswith("- "):
				return result
			m = KEY_RE.match(body)
			if not m:
				raise YamlError(f"line {no}: cannot read {body[:40]!r} as a key")
			key = unquote(m.group("k"))
			value = (m.group("v") or "").strip()
			if key in result:
				raise YamlError(f"line {no}: duplicate key {key!r}")
			self.pos += 1
			if value[:1] in ("|", ">"):
				if not re.fullmatch(r"[|>][+-]?[0-9]?", value):
					raise YamlError(f"line {no}: unsupported block scalar header {value!r}")
				result[key] = self.block_scalar(indent)
				continue
			if value == "":
				child = self.peek()
				if child is not None and (child[1] > indent or (child[1] == indent and child[2].startswith("- "))):
					result[key] = self.block(child[1])
				else:
					result[key] = None
				continue
			result[key] = scalar(value)
			child = self.peek()
			if child is not None and child[1] > indent:
				raise YamlError(f"line {child[0]}: multi-line plain scalars are not supported")

	def block_scalar(self, key_indent):
		collected = []
		while self.pos < len(self.lines):
			no, raw = self.lines[self.pos]
			if raw.strip() == "":
				collected.append("")
				self.pos += 1
				continue
			ind = len(raw) - len(raw.lstrip())
			if ind <= key_indent:
				break
			collected.append(raw)
			self.pos += 1
		real = [ln for ln in collected if ln.strip()]
		if not real:
			return ""
		cut = min(len(ln) - len(ln.lstrip()) for ln in real)
		return "\n".join(ln[cut:] if ln.strip() else "" for ln in collected).rstrip("\n") + "\n"


def parse_workflow(text):
	return Parser(text).parse()


def job_slices(text):
	"""Raw text of each job: name -> text."""
	lines = text.split("\n")
	start = next((i for i, ln in enumerate(lines) if re.match(r"^jobs:\s*$", ln)), None)
	if start is None:
		return {}
	slices, name, buf = {}, None, []
	for ln in lines[start + 1:]:
		if ln.strip() and not ln.startswith(" "):
			break
		m = re.match(r"^  ([A-Za-z0-9_\-]+):\s*(#.*)?$", ln)
		if m:
			if name:
				slices[name] = "\n".join(buf)
			name, buf = m.group(1), []
		elif name:
			buf.append(ln)
	if name:
		slices[name] = "\n".join(buf)
	return slices


def as_list(value):
	if value is None:
		return []
	return value if isinstance(value, list) else [value]


def triggers(wf):
	on = wf.get("on", wf.get(True))
	if isinstance(on, dict):
		return on
	return {t: None for t in as_list(on)}


def lint(text, filename):
	findings = []

	def add(msg, job=None):
		findings.append(f"{filename}: {'job ' + job + ': ' if job else ''}{msg}")

	try:
		wf = parse_workflow(text)
	except YamlError as err:
		return [f"{filename}: unsupported or malformed YAML ({err})"]
	if not isinstance(wf, dict) or not isinstance(wf.get("jobs"), dict) or not wf["jobs"]:
		return [f"{filename}: no jobs found"]

	for forbidden in ("pull_request_target", "workflow_run"):
		if re.search(r"\b" + forbidden + r"\b", text):
			add(f"{forbidden} is forbidden")
	if re.search(r"^\s*secrets:\s*inherit\b", text, re.M):
		add("'secrets: inherit' is forbidden")

	top = wf.get("permissions")
	if not isinstance(top, dict):
		add("top-level permissions must be a mapping (contents: read)")
	else:
		for scope, level in top.items():
			if level not in ("read", "none"):
				add(f"top-level permission {scope}: {level} is not read or none")
	if not (isinstance(wf.get("concurrency"), dict) and wf["concurrency"].get("group")):
		add("a concurrency group is required")

	slices = job_slices(text)
	jobs = wf["jobs"]
	for name, job in jobs.items():
		if not isinstance(job, dict):
			add("is not a mapping", name)
			continue
		perms = job.get("permissions")
		if not isinstance(perms, dict):
			add("permissions must be a mapping", name)
			perms = {}
		for scope, level in perms.items():
			if level not in ("read", "write", "none"):
				add(f"permission {scope}: {level} is not read, write or none", name)
			if level == "write" and scope not in WRITE_PERMISSIONS.get(name, set()):
				add(f"write permission {scope} is not allowed in this job", name)
		timeout = job.get("timeout-minutes")
		if not isinstance(timeout, int) or not 1 <= timeout <= 360:
			add("timeout-minutes (1 to 360) is required", name)
		runs_on = job.get("runs-on")
		if not isinstance(runs_on, str) or re.search(r"-latest\b", runs_on + slices.get(name, "")):
			add(f"runs-on must be a fixed image label (no -latest), not {runs_on!r}", name)
		for step in as_list(job.get("steps")):
			if not isinstance(step, dict):
				add("a step is not a mapping", name)
				continue
			run = step.get("run")
			if isinstance(run, str) and "${{" in run:
				add(f"expression inside run: {run.strip().splitlines()[0][:50]!r} (pass values through env)", name)
			uses = step.get("uses")
			if uses is not None:
				check_uses(uses, step, name, add)

	# Pins and their version comments, from the raw text.
	for no, line in enumerate(text.split("\n"), 1):
		m = re.match(r"^\s*-?\s*uses:\s*(\S+)(\s*#\s*(\S.*))?$", line)
		if m and not m.group(3):
			add(f"line {no}: uses {m.group(1)} has no version comment")

	# Secrets.
	for name, body in slices.items():
		for ref in re.findall(r"secrets\.([A-Za-z0-9_]+)", body):
			rule = SECRET_JOBS.get(name)
			if ref != "GITHUB_TOKEN" and not (rule and rule.match(ref)):
				add(f"secret {ref} is not allowed here", name)
	outside = set(re.findall(r"secrets\.([A-Za-z0-9_]+)", text)) - {"GITHUB_TOKEN"}
	in_jobs = set()
	for body in slices.values():
		in_jobs |= set(re.findall(r"secrets\.([A-Za-z0-9_]+)", body))
	for ref in outside - in_jobs:
		add(f"secret {ref} outside a job")
	if re.search(r"secrets\[", text):
		add("indexed secrets access is forbidden")

	# Release-only rules.
	releases = [p for p in re.findall(r"gh release (\w+)", text)]
	for sub in releases:
		if sub != "create" and sub != "view":
			add(f"'gh release {sub}' is forbidden: a release is never edited, uploaded to or deleted")
	if "--latest" in text:
		add("--latest is forbidden")
	for no, line in enumerate(text.split("\n"), 1):
		if "gh release create" in line:
			block = text.split("\n")
			joined = " ".join(block[no - 1 : no + 12])
			for flag in ("--draft", "--verify-tag"):
				if flag not in joined:
					add(f"line {no}: gh release create without {flag}")

	if pathlib.PurePath(filename).name == "release.yml":
		lint_release(wf, jobs, text, add)
	elif "publish" in jobs or "attest" in jobs:
		lint_release(wf, jobs, text, add)
	return findings


def check_uses(uses, step, job, add):
	if not isinstance(uses, str):
		add("uses is not a string", job)
		return
	m = re.fullmatch(r"([A-Za-z0-9_.\-]+/[A-Za-z0-9_.\-]+)(/[^@\s]+)?@(\S+)", uses)
	if not m:
		add(f"uses {uses!r} is not owner/repo@sha", job)
		return
	repo, _, ref = m.groups()
	if not SHA_RE.match(ref):
		add(f"{repo} is pinned by {ref!r}, not a 40-hex commit SHA", job)
	if repo not in ALLOWED_ACTIONS:
		add(f"action {repo} is not on the allow-list of check_workflows.py", job)
	with_ = step.get("with") if isinstance(step.get("with"), dict) else {}
	if repo == "actions/checkout" and str(with_.get("persist-credentials")).lower() != "false":
		add("actions/checkout needs persist-credentials: false", job)
	if repo == "actions/upload-artifact":
		days = with_.get("retention-days")
		if not isinstance(days, int) or not 1 <= days <= MAX_RETENTION_DAYS:
			add(f"upload-artifact needs retention-days between 1 and {MAX_RETENTION_DAYS}", job)


def lint_release(wf, jobs, text, add):
	on = triggers(wf)
	if set(on) != {"push"} or not isinstance(on.get("push"), dict) or set(on["push"]) != {"tags"}:
		add("release.yml may trigger only on push of tags")
	else:
		tags = as_list(on["push"]["tags"])
		if tags != ["v*.*.*"]:
			add(f"release tags must be exactly v*.*.*, got {tags}")
	publish = jobs.get("publish")
	if not isinstance(publish, dict):
		add("a job named publish is required")
	else:
		perms = publish.get("permissions") or {}
		if perms.get("contents") != "write":
			add("publish needs contents: write", "publish")
		if "build" not in as_list(publish.get("needs")):
			add("publish must need build", "publish")
		if "gh release create" not in text:
			add("publish must create the release with gh release create", "publish")
	for name, job in jobs.items():
		perms = (job.get("permissions") or {}) if isinstance(job, dict) else {}
		if name != "publish" and perms.get("contents") == "write":
			add("contents: write appears outside publish", name)
		if name != "attest":
			for scope in ("id-token", "attestations"):
				if perms.get(scope) == "write":
					add(f"{scope}: write appears outside attest", name)
	attest = jobs.get("attest")
	if isinstance(attest, dict):
		if "attest" not in as_list((publish or {}).get("needs")):
			add("publish must need attest", "publish")
		if "gh attestation verify" not in text:
			add("publish must verify the attestation with gh attestation verify", "publish")
		perms = attest.get("permissions") or {}
		if perms != {"contents": "read", "id-token": "write", "attestations": "write"}:
			add("attest permissions must be exactly contents: read, id-token: write, attestations: write", "attest")
		if "build" not in as_list(attest.get("needs")):
			add("attest must need build", "attest")
	for name, job in jobs.items():
		for step in as_list(job.get("steps")) if isinstance(job, dict) else []:
			uses = step.get("uses") if isinstance(step, dict) else None
			if isinstance(uses, str) and uses.startswith("actions/attest-build-provenance@") and name != "attest":
				add("actions/attest-build-provenance is allowed in the attest job only", name)
			uses = step.get("uses") if isinstance(step, dict) else None
			if isinstance(uses, str) and uses.split("@")[0] in ("Swatinem/rust-cache", "actions/cache"):
				add("no cache may be restored in a release workflow", name)
	for name in ("build",):
		job = jobs.get(name)
		if isinstance(job, dict) and (job.get("permissions") or {}) != {"contents": "read"}:
			add("build permissions must be exactly contents: read", name)


def main(argv=None):
	parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
	parser.add_argument("files", nargs="+", type=pathlib.Path)
	try:
		args = parser.parse_args(argv)
	except SystemExit as err:
		return 2 if err.code else 0
	findings = []
	for path in args.files:
		try:
			text = path.read_text(encoding="utf-8")
		except OSError as err:
			findings.append(f"{path}: cannot read: {err}")
			continue
		findings += lint(text, path.name)
	for f in findings:
		print(f, file=sys.stderr)
	if not findings:
		print("check_workflows: " + ", ".join(p.name for p in args.files) + " passed (a text lint, not a YAML validator)")
	return 1 if findings else 0


if __name__ == "__main__":
	sys.exit(main())
