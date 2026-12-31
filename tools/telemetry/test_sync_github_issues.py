"""Unit tests for tools/telemetry/sync_github_issues.py (offline, no network)."""

import json
import pathlib
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import sync_github_issues as sgi


class FakeGh:
	def __init__(self, existing=None):
		self.calls = []
		self.existing = existing or []
		self.next_num = 100

	def run(self, cmd, **_kwargs):
		self.calls.append(cmd)
		if cmd[:3] == ["gh", "auth", "status"]:
			return subprocess.CompletedProcess(cmd, 0, "Logged in", "")
		if cmd[:3] == ["gh", "label", "create"]:
			return subprocess.CompletedProcess(cmd, 0, "", "")
		if cmd[:3] == ["gh", "issue", "list"]:
			return subprocess.CompletedProcess(cmd, 0, json.dumps(self.existing), "")
		if cmd[:3] == ["gh", "issue", "create"]:
			self.next_num += 1
			url = f"https://github.com/AlexGalhardo/reforgeon/issues/{self.next_num}"
			return subprocess.CompletedProcess(cmd, 0, url + "\n", "")
		if cmd[:3] == ["gh", "issue", "comment"]:
			return subprocess.CompletedProcess(cmd, 0, "", "")
		if cmd[:3] == ["gh", "issue", "close"]:
			return subprocess.CompletedProcess(cmd, 0, "", "")
		return subprocess.CompletedProcess(cmd, 1, "", "unexpected command")


class TelemetrySyncTests(unittest.TestCase):
	def setUp(self):
		self.tmp = tempfile.TemporaryDirectory()
		self.file = pathlib.Path(self.tmp.name) / "issues.jsonl"

	def tearDown(self):
		self.tmp.cleanup()

	def sample_issue(self, **overrides):
		base = {
			"timestamp_unix_secs": 1797647646,
			"severity": "HIGH",
			"category": "perf_drop",
			"game_title": "SampleGame",
			"summary": "Sustained FPS drop (33.8 FPS < 60 FPS target)",
			"details": r"Failed at C:\Users\alice\Documents\SampleGame.exe",
			"fps": 33.8,
			"frame_ms": 30.8,
			"pc": 0x00100028,
			"steps": 4096,
			"exit_code": None,
			"status": "open",
		}
		base.update(overrides)
		return base

	def test_scrub_host_paths_removes_windows_and_unix_paths(self):
		text = r"Crash in C:\Users\alice\Games\test.exe and /home/bob/data"
		scrubbed = sgi.scrub_host_paths(text)
		self.assertNotIn("alice", scrubbed)
		self.assertNotIn("bob", scrubbed)
		self.assertIn("<host-path>", scrubbed)

	def test_fingerprint_normalizes_numbers_for_dedup(self):
		a = self.sample_issue(summary="Sustained FPS drop (33.8 FPS < 60 FPS target)", pc=0x00100028)
		b = self.sample_issue(summary="Sustained FPS drop (34.2 FPS < 60 FPS target)", pc=0x00567790)
		self.assertEqual(sgi.compute_fingerprint(a), sgi.compute_fingerprint(b))

	def test_offline_queues_locally_without_calling_gh(self):
		sgi.save_jsonl(self.file, [self.sample_issue()])
		gh = FakeGh()
		stats = sgi.sync_issues(
			self.file, "AlexGalhardo/reforgeon", check_net=lambda: False, run=gh.run
		)
		self.assertEqual(stats["offline"], 1)
		self.assertEqual(stats["created"], 0)
		self.assertEqual(gh.calls, [])

	def test_creates_issue_and_deduplicates_second_occurrence(self):
		sgi.save_jsonl(self.file, [self.sample_issue()])
		gh = FakeGh()
		stats = sgi.sync_issues(
			self.file, "AlexGalhardo/reforgeon", check_net=lambda: True, run=gh.run
		)
		self.assertEqual(stats["created"], 1)
		records = sgi.load_jsonl(self.file)
		self.assertEqual(records[0]["github_issue_number"], 101)
		self.assertIn("/issues/101", records[0]["github_issue_url"])

		# Second identical occurrence appends a comment instead of opening a duplicate issue
		fp = records[0]["fingerprint"]
		second = self.sample_issue(fps=31.2, frame_ms=32.1)
		records.append(second)
		sgi.save_jsonl(self.file, records)
		gh2 = FakeGh(
			existing=[
				{
					"number": 101,
					"url": "https://github.com/AlexGalhardo/reforgeon/issues/101",
					"body": f"<!-- reforgeon-fingerprint:{fp} -->",
				}
			]
		)
		stats2 = sgi.sync_issues(
			self.file, "AlexGalhardo/reforgeon", check_net=lambda: True, run=gh2.run
		)
		self.assertEqual(stats2["created"], 0)
		self.assertEqual(stats2["commented"], 1)
		self.assertEqual(stats2["skipped_synced"], 1)

	def test_body_contains_technical_metrics_and_no_host_paths(self):
		issue = self.sample_issue()
		fp = sgi.compute_fingerprint(issue)
		body = sgi.format_issue_body(issue, fp, "0.8.0")
		self.assertIn(f"<!-- reforgeon-fingerprint:{fp} -->", body)
		self.assertIn("`0x00100028`", body)
		self.assertIn("33.80 FPS", body)
		self.assertNotIn("alice", body)

	def test_close_resolved_closes_remote_issue_once(self):
		rec = self.sample_issue(status="resolved", github_issue_number=101, github_issue_url="https://github.com/AlexGalhardo/reforgeon/issues/101")
		sgi.save_jsonl(self.file, [rec])
		gh = FakeGh()
		closed = sgi.close_resolved_issues(
			self.file, "AlexGalhardo/reforgeon", check_net=lambda: True, run=gh.run
		)
		self.assertEqual(closed, 1)
		reloaded = sgi.load_jsonl(self.file)
		self.assertTrue(reloaded[0]["github_issue_closed"])


if __name__ == "__main__":
	unittest.main()
