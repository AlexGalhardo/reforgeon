"""Release content check (EPIC-017 D-3 and D-4).

check_content.py <zip-or-directory> [--allowlist FILE] [--kind portable|tree]

Allow-list first and fail closed. The archive is never extracted: the entry
list, the first 4 KiB of each entry (the program header is read from it) and a byte count are read. The sizes of
the zip directory are not trusted: every file entry is decompressed in memory
in chunks, never written to disk, and counted up to the per-file cap, so a zip
that lies about its sizes is caught. Exit 0 on pass,
1 on findings (one line each on stderr), 2 on a usage error.
"""

import argparse
import copy
import importlib.util
import os
import pathlib
import re
import stat
import subprocess
import sys
import tomllib
import unicodedata
import zipfile
import zlib

HERE = pathlib.Path(__file__).resolve().parent
# Enough for the header of a program (the PE header lies in the first KiB); the magic checks only read the start.
HEAD_BYTES = 4096
CHUNK = 1 << 16
RESERVED_DEVICES = {"con", "prn", "aux", "nul", "conin$", "conout$"} | {f"com{i}" for i in range(1, 10)} | {
	f"lpt{i}" for i in range(1, 10)
}
MAGICS = [
	(b"\x7fELF", "ELF header"),
	(b"MComprHD", "CHD header"),
	(b"PK\x03\x04", "nested zip"),
	(b"PK\x05\x06", "nested zip"),
	(b"7z\xbc\xaf\x27\x1c", "nested 7z"),
	(b"\x1f\x8b", "nested gzip"),
	(b"\xfd7zXZ\x00", "nested xz"),
	(b"\x28\xb5\x2f\xfd", "nested zstd"),
	(b"Rar!", "nested rar"),
	(b"BZh", "nested bzip2"),
]
FILE_ATTRIBUTE_REPARSE_POINT = 0x400


def _load(name):
	spec = importlib.util.spec_from_file_location(f"release_{name}", HERE / f"{name}.py")
	module = importlib.util.module_from_spec(spec)
	sys.modules[spec.name] = module
	spec.loader.exec_module(module)
	return module


ef = _load("exe_formats")
# The graphical programs (no terminal on a double click); every other listed program is a console one.
GUI_PROGRAMS = {"reforgeon-app.exe", "reforgeon-player.exe"}


class Entry:
	"""One archive member or staged file, with a lazy reader for its head."""

	def __init__(self, name, size=0, csize=0, is_dir=False, is_link=False, encrypted=False, head=None, measure=None):
		self.name = name
		self.size = size
		self.csize = csize
		self.is_dir = is_dir
		self.is_link = is_link
		self.encrypted = encrypted
		self.head = head or (lambda: b"")
		# measure(limit) -> bytes really produced, counting stops past limit
		self.measure = measure


def load_allowlist(path):
	with open(path, "rb") as fh:
		return tomllib.load(fh)


def zip_entries(path):
	zf = zipfile.ZipFile(path)
	entries = []
	for info in zf.infolist():
		def head(info=info):
			with zf.open(info) as fh:
				return fh.read(HEAD_BYTES)

		def measure(limit, info=info):
			# a copy with an unbounded declared size makes zipfile read to the
			# real end of the compressed stream instead of to the stated size
			probe = copy.copy(info)
			probe.file_size = 1 << 62
			count = 0
			with zf.open(probe) as fh:
				while count <= limit:
					chunk = fh.read(CHUNK)
					if not chunk:
						break
					count += len(chunk)
			return count

		mode = (info.external_attr >> 16) & 0xFFFF
		entries.append(Entry(
			info.orig_filename,
			size=info.file_size,
			csize=info.compress_size,
			is_dir=info.is_dir(),
			is_link=stat.S_ISLNK(mode),
			encrypted=bool(info.flag_bits & 0x1),
			head=head,
			measure=None if info.is_dir() else measure,
		))
	return zf, entries


def dir_entries(root):
	entries = []
	stack = [(root, "")]
	while stack:
		base, prefix = stack.pop()
		with os.scandir(base) as it:
			for de in sorted(it, key=lambda d: d.name):
				rel = prefix + de.name
				st = de.stat(follow_symlinks=False)
				link = stat.S_ISLNK(st.st_mode) or bool(getattr(st, "st_file_attributes", 0) & FILE_ATTRIBUTE_REPARSE_POINT)
				if link:
					entries.append(Entry(rel, is_link=True))
				elif stat.S_ISDIR(st.st_mode):
					entries.append(Entry(rel + "/", is_dir=True))
					stack.append((de.path, rel + "/"))
				elif stat.S_ISREG(st.st_mode):
					def head(p=de.path):
						with open(p, "rb") as fh:
							return fh.read(HEAD_BYTES)

					entries.append(Entry(rel, size=st.st_size, csize=st.st_size, head=head))
				else:
					entries.append(Entry(rel, is_link=True))
	return entries


def name_problems(name):
	"""Structural problems of an entry name, before any allow-list lookup."""
	if name == "" or name.strip("/") == "":
		return ["empty name"]
	problems = []
	if "\\" in name:
		problems.append("backslash in name")
	if any(ord(c) < 0x20 or ord(c) == 0x7F for c in name):
		problems.append("control character in name")
	if name.startswith("/") or re.match(r"^[A-Za-z]:", name):
		problems.append("absolute path or drive letter")
	if ":" in name:
		problems.append("colon in name (drive or NTFS stream)")
	parts = name.rstrip("/").replace("\\", "/").split("/")
	for part in parts:
		if part in ("..", "."):
			problems.append("path traversal component")
		if part == "":
			problems.append("empty path component")
		elif part != part.rstrip(". "):
			problems.append("component ends with a dot or a space")
		stem = part.split(".")[0].rstrip(" ").lower()
		if stem in RESERVED_DEVICES:
			problems.append("Windows reserved device name")
	return sorted(set(problems))


def canonical(name):
	return unicodedata.normalize("NFC", unicodedata.normalize("NFKC", name)).casefold().rstrip("/")


def deny_reason(name, deny):
	lower = name.lower()
	for comp in lower.rstrip("/").split("/"):
		for ext in comp.split(".")[1:]:
			if ext in deny["extensions"]:
				return f"forbidden extension .{ext}"
		for sub in deny["name_substrings"]:
			if sub in comp:
				return f"forbidden name part '{sub}'"
	return None


def magic_reason(head):
	for magic, label in MAGICS:
		if head.startswith(magic):
			return label
	return None


def program_problems(lower_name, head):
	"""The header of a listed Windows program: a usable x64 image, graphical only for the launcher.

	The launcher is a graphical program (no terminal on a double click) and the command line is a
	console program (EPIC-040 TASK-843); a release build that loses either is a finding.
	"""
	try:
		image = ef.parse_pe(head)
	except ef.FormatError as err:
		return [f"not a usable PE program: {err}"]
	found = []
	if image.cpu != "x64":
		found.append(f"built for {image.cpu}, this archive is for x64")
	want = "gui" if lower_name in GUI_PROGRAMS else "console"
	if image.detail != want:
		found.append(f"subsystem is {image.detail}, expected {want}")
	return found


def check_entries(entries, allow):
	"""Return findings for a list of entries in the portable layout."""
	limits = allow["limits"]
	portable = allow["portable"]
	deny = allow["deny"]
	findings = []
	measured = {}
	total_cap = limits["max_total_bytes"]
	running = 0
	for e in entries:
		if e.measure is None or e.is_link or e.encrypted:
			continue
		try:
			actual = e.measure(min(limits["max_file_bytes"], total_cap - running))
		except (OSError, zipfile.BadZipFile, RuntimeError, NotImplementedError, EOFError, zlib.error) as err:
			findings.append(f"{e.name!r}: cannot decompress the entry: {err}")
			continue
		measured[id(e)] = actual
		running += actual
		if actual != e.size:
			findings.append(f"{e.name!r}: declared size {e.size} but decompresses to {actual} bytes or more")
	if len(entries) > limits["max_entries"]:
		findings.append(f"<archive>: {len(entries)} entries exceed the cap of {limits['max_entries']}")
	total = sum(max(e.size, measured.get(id(e), 0)) for e in entries)
	if total > limits["max_total_bytes"]:
		findings.append(f"<archive>: {total} uncompressed bytes exceed the cap of {limits['max_total_bytes']}")

	root_re = re.compile(portable["root_pattern"])
	allowed = {f.lower(): f for f in portable["files"]}
	executables = {f.lower() for f in portable["executables"]}
	seen = {}
	roots = set()
	for e in entries:
		name = e.name
		why = name_problems(name)
		for p in why:
			findings.append(f"{name!r}: {p}")
		key = canonical(name)
		if key in seen:
			findings.append(f"{name!r}: duplicate of {seen[key]!r} (case or Unicode normalisation)")
		seen[key] = name
		if e.is_link:
			findings.append(f"{name!r}: symbolic link or reparse point")
		if e.encrypted:
			findings.append(f"{name!r}: encrypted entry")
		size = max(e.size, measured.get(id(e), 0))
		if size > limits["max_file_bytes"]:
			findings.append(f"{name!r}: {size} bytes exceed the per-file cap")
		if size >= limits["ratio_min_bytes"]:
			if e.csize == 0 or size / e.csize > limits["max_ratio"]:
				findings.append(f"{name!r}: compression ratio above {limits['max_ratio']}")
		reason = deny_reason(name, deny)
		if reason:
			findings.append(f"{name!r}: {reason}")
		if why:
			continue
		parts = name.rstrip("/").split("/")
		roots.add(parts[0].lower())
		if not root_re.match(parts[0]):
			findings.append(f"{name!r}: top-level directory is not reforgeon-X.Y.Z")
			continue
		if e.is_dir:
			if len(parts) != 1:
				findings.append(f"{name!r}: directory not on the allow-list")
			continue
		if len(parts) != 2 or parts[1].lower() not in allowed:
			findings.append(f"{name!r}: not on the allow-list")
			continue
		if e.is_link or e.encrypted:
			continue
		try:
			head = e.head()
		except (OSError, zipfile.BadZipFile, RuntimeError, NotImplementedError) as err:
			findings.append(f"{name!r}: cannot read the entry head: {err}")
			continue
		if parts[1].lower() in executables:
			if not head.startswith(b"MZ"):
				findings.append(f"{name!r}: listed executable is not a PE file")
			else:
				findings.extend(f"{name!r}: {p}" for p in program_problems(parts[1].lower(), head))
			magic = magic_reason(head)
			if magic:
				findings.append(f"{name!r}: {magic}")
		else:
			magic = magic_reason(head)
			if magic:
				findings.append(f"{name!r}: {magic} content")
			if head.startswith(b"MZ"):
				findings.append(f"{name!r}: PE content in a file that is not a listed executable")
	if len(roots) > 1:
		findings.append(f"<archive>: more than one top-level directory {sorted(roots)}")
	return findings


def check_tree(root, allow, names=None):
	"""Names from `git ls-files`; no file is opened."""
	tree = allow["tree"]
	if names is None:
		res = subprocess.run(["git", "ls-files", "-z"], cwd=root, capture_output=True, check=False)
		if res.returncode != 0:
			return [f"git ls-files failed: {res.stderr.decode('utf-8', 'replace').strip()}"]
		names = [n.decode("utf-8", "surrogateescape") for n in res.stdout.split(b"\0") if n]
	findings = []
	exempt = set(tree.get("allow_paths", []))
	for name in names:
		if name in exempt:
			continue
		reason = deny_reason(name, tree)
		if reason:
			findings.append(f"{name!r}: {reason}")
	return findings


def check_target(target, allow, kind):
	target = pathlib.Path(target)
	if kind == "tree":
		if not target.is_dir():
			return ["tree mode needs a directory"]
		return check_tree(target, allow)
	if target.is_dir():
		return check_entries(dir_entries(target), allow)
	if not target.is_file():
		return [f"{target}: not found"]
	try:
		zf, entries = zip_entries(target)
	except (zipfile.BadZipFile, OSError) as err:
		return [f"{target.name}: not a readable zip: {err}"]
	try:
		return check_entries(entries, allow)
	finally:
		zf.close()


def main(argv=None):
	parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
	parser.add_argument("target")
	parser.add_argument("--allowlist", type=pathlib.Path, default=pathlib.Path(__file__).resolve().with_name("allowlist.toml"))
	parser.add_argument("--kind", choices=["portable", "tree"], default="portable")
	try:
		args = parser.parse_args(argv)
	except SystemExit as err:
		return 2 if err.code else 0
	try:
		allow = load_allowlist(args.allowlist)
	except (OSError, tomllib.TOMLDecodeError) as err:
		print(f"cannot read the allow-list: {err}", file=sys.stderr)
		return 2
	findings = check_target(args.target, allow, args.kind)
	for f in findings:
		print(f, file=sys.stderr)
	if not findings:
		print(f"check_content: {args.kind} check passed")
	return 1 if findings else 0


if __name__ == "__main__":
	sys.exit(main())
