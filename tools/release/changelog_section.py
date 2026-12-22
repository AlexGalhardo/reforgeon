"""Changelog section of a version: one linked-commit bullet per commit.

changelog_section.py --version X.Y.Z --since TAG [--until REV] [--date YYYY-MM-DD]
                     [--write CHANGELOG.md]

The printed text is used unchanged in three places: the CHANGELOG.md section of the
version, the release notes (notes.py copies that section) and the description of the
release pull request (.agents/workflows/release-pr.md).
"""

import argparse
import datetime
import pathlib
import re
import subprocess
import sys

REPO_URL = "https://github.com/AlexGalhardo/reforgeon"
SUBJECT_RE = re.compile(r"^(?P<type>[a-z]+)(\((?P<scope>[^)]+)\))?!?: (?P<text>.+)$")
GROUPS = ("Added", "Changed", "Fixed", "Removed")
GROUP_OF_TYPE = {"feat": "Added", "fix": "Fixed", "revert": "Removed"}


def bullet(commit: str, subject: str) -> tuple[str, str]:
	"""`(group, line)` of one commit."""
	match = SUBJECT_RE.match(subject)
	if match:
		group = GROUP_OF_TYPE.get(match["type"], "Changed")
		text = match["text"][0].upper() + match["text"][1:]
		if match["scope"]:
			text = f"**{match['scope']}:** {text}"
	else:
		group, text = "Changed", subject
	return group, f"- {text} ([{commit[:7]}]({REPO_URL}/commit/{commit}))"


def section(version: str, date: str, commits: list[tuple[str, str]]) -> str:
	"""Markdown of the version from `(hash, subject)` pairs, oldest first."""
	grouped = {name: [] for name in GROUPS}
	for commit, subject in commits:
		group, line = bullet(commit, subject)
		grouped[group].append(line)
	lines = [f"## [{version}] - {date}"]
	for name in GROUPS:
		if grouped[name]:
			lines += ["", f"### {name}", "", *grouped[name]]
	return "\n".join(lines) + "\n"


def replace_section(changelog: str, version: str, generated: str) -> str:
	"""`changelog` with the section of `version` replaced, or added above the older versions."""
	lines = changelog.splitlines()
	head = f"## [{version}]"
	start = next((i for i, line in enumerate(lines) if line.startswith(head)), None)
	if start is None:
		# Above the first released version, below [Unreleased].
		start = next(
			(i for i, line in enumerate(lines) if re.match(r"## \[[0-9]", line)),
			len(lines),
		)
		end = start
	else:
		end = next((i for i in range(start + 1, len(lines)) if lines[i].startswith("## ")), len(lines))
	merged = lines[:start] + generated.rstrip("\n").split("\n") + [""] + lines[end:]
	return "\n".join(merged).rstrip("\n") + "\n"


def commits_between(since: str, until: str) -> list[tuple[str, str]]:
	log = subprocess.run(
		["git", "log", "--no-merges", "--reverse", "--format=%H%x09%s", f"{since}..{until}"],
		capture_output=True,
		text=True,
		encoding="utf-8",
		check=True,
	)
	pairs = (line.split("\t", 1) for line in log.stdout.splitlines() if line)
	return [(commit, subject) for commit, subject in pairs]


def main(argv: list[str] | None = None) -> int:
	parser = argparse.ArgumentParser()
	parser.add_argument("--version", required=True)
	parser.add_argument("--since", required=True, help="tag of the previous release")
	parser.add_argument("--until", default="HEAD")
	parser.add_argument("--date", default=datetime.date.today().isoformat())
	parser.add_argument("--write", metavar="CHANGELOG", help="also put the section in this file")
	args = parser.parse_args(argv)
	commits = commits_between(args.since, args.until)
	if not commits:
		print("no commit in the range", file=sys.stderr)
		return 1
	generated = section(args.version, args.date, commits)
	if args.write:
		path = pathlib.Path(args.write)
		old = path.read_bytes().decode("utf-8")
		new = replace_section(old.replace("\r\n", "\n"), args.version, generated)
		if "\r\n" in old:
			new = new.replace("\n", "\r\n")
		path.write_bytes(new.encode("utf-8"))
	sys.stdout.reconfigure(encoding="utf-8", newline="\n")
	sys.stdout.write(generated)
	return 0


if __name__ == "__main__":
	sys.exit(main())
