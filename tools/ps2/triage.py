"""Boot triage of a PS2 library: run every disc and group the titles by where they stop.

triage.py <disc-or-directory>... [--bench PATH] [--frames N] [--seconds N] [--jobs N]

It runs the `bench_boot` example of `reforgeon-ps2` once per disc and prints metadata only
(counts, addresses and service ids), never disc contents. Build the example first:

cargo build --release -p reforgeon-ps2 --example bench_boot
"""

import argparse
import concurrent.futures
import os
import pathlib
import re
import subprocess
import sys

DISC_SUFFIXES = (".iso", ".chd")
RAM = range(0x0001_0000, 0x0200_0000)
# Fewer primitives than this is a cleared screen or a logo at most, not a picture of the game.
DRAWING_PRIMS = 100
FIELD_RE = re.compile(r"(\w+)=(\S+)")

CLASSES = ("error", "crash", "idle", "busy", "draws")


def parse(output: str) -> dict[str, str]:
	"""`key=value` fields of one `bench_boot` report."""
	fields = {}
	for line in output.splitlines():
		if line.startswith("  "):
			fields.update(FIELD_RE.findall(line))
	return fields


def classify(fields: dict[str, str]) -> str:
	"""One of `CLASSES`: how far the title got."""
	if "pc" not in fields:
		return "error"
	if fields["halt"] == "true" or int(fields["pc"], 16) & 0x1FFF_FFFF not in RAM:
		return "crash"
	if int(fields["prims"]) >= DRAWING_PRIMS:
		return "draws"
	return "idle" if fields["idle"] == "true" else "busy"


def discs(paths: list[str]) -> list[pathlib.Path]:
	found = []
	for path in map(pathlib.Path, paths):
		if path.is_dir():
			found += sorted(p for p in path.iterdir() if p.suffix.lower() in DISC_SUFFIXES)
		else:
			found.append(path)
	return found


def run(bench: pathlib.Path, disc: pathlib.Path, frames: int, seconds: int) -> dict[str, str]:
	env = os.environ | {
		"REFORGEON_BENCH_FRAMES": str(frames),
		"REFORGEON_BENCH_SECONDS": str(seconds),
	}
	try:
		done = subprocess.run(
			[str(bench), str(disc)],
			env=env,
			capture_output=True,
			text=True,
			errors="replace",
			timeout=seconds + 60,
			check=False,
		)
	except subprocess.TimeoutExpired:
		return {}
	fields = parse(done.stdout)
	if done.returncode != 0:
		# A panic of the runtime leaves no report.
		return {}
	return fields


def report(results: list[tuple[str, dict[str, str]]]) -> str:
	columns = ("fps", "mips", "pc", "last_rpc", "rpc", "disc_reads", "prims", "gaps")
	rows = sorted(results, key=lambda r: (CLASSES.index(classify(r[1])), r[1].get("last_rpc", ""), r[0]))
	lines = ["class | " + " | ".join(columns) + " | title"]
	for title, fields in rows:
		values = " | ".join(fields.get(name, "-") for name in columns)
		lines.append(f"{classify(fields)} | {values} | {title}")
	counts = {name: sum(classify(f) == name for _, f in results) for name in CLASSES}
	lines.append(" ".join(f"{name}={count}" for name, count in counts.items() if count))
	return "\n".join(lines)


def main(argv: list[str]) -> int:
	root = pathlib.Path(__file__).resolve().parents[2]
	default_bench = root / "target" / "release" / "examples" / ("bench_boot.exe" if os.name == "nt" else "bench_boot")
	parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
	parser.add_argument("paths", nargs="+")
	parser.add_argument("--bench", type=pathlib.Path, default=default_bench)
	# Ten minutes of guest time: a title that mostly idles runs hundreds of frames a second and
	# would hit a low limit before it draws. `--seconds` bounds the titles that compute.
	parser.add_argument("--frames", type=int, default=36_000)
	parser.add_argument("--seconds", type=int, default=30)
	parser.add_argument("--jobs", type=int, default=2)
	args = parser.parse_args(argv)
	if not args.bench.is_file():
		print(f"bench_boot not found at {args.bench}; build it first", file=sys.stderr)
		return 2
	found = discs(args.paths)
	with concurrent.futures.ThreadPoolExecutor(max_workers=max(args.jobs, 1)) as pool:
		results = list(pool.map(lambda d: (d.stem, run(args.bench, d, args.frames, args.seconds)), found))
	print(report(results))
	return 0


if __name__ == "__main__":
	sys.exit(main(sys.argv[1:]))
