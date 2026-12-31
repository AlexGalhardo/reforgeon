import contextlib
import io
import pathlib
import tempfile
import unittest

from helpers import REPO_ROOT, load

cw = load("check_workflows")
WORKFLOWS = REPO_ROOT / ".github" / "workflows"
SHA = "3d3c42e5aac5ba805825da76410c181273ba90b1"


def read(name):
	return (WORKFLOWS / name).read_text(encoding="utf-8")


def lint(text, name="release-check.yml"):
	return cw.lint(text, name)


class Mutations(unittest.TestCase):
	"""One mutation of the real release-check.yml per rule; each must fail on its own."""

	def setUp(self):
		self.good = read("release-check.yml")

	def assertFlagged(self, text, needle, name="release-check.yml"):
		findings = lint(text, name)
		self.assertTrue(any(needle in f for f in findings), f"{needle!r} not in {findings}")

	def mutate(self, old, new, count=1):
		self.assertIn(old, self.good)
		return self.good.replace(old, new, count)

	def test_real_file_passes(self):
		self.assertEqual(lint(self.good), [])

	def test_tag_pinned_action_fails(self):
		self.assertFlagged(self.mutate(f"actions/checkout@{SHA} # v7.0.1", "actions/checkout@v7 # v7"), "not a 40-hex commit SHA")

	def test_short_sha_fails(self):
		self.assertFlagged(self.mutate(f"actions/checkout@{SHA}", f"actions/checkout@{SHA[:39]}"), "not a 40-hex commit SHA")

	def test_missing_version_comment_fails(self):
		self.assertFlagged(self.mutate(f"actions/checkout@{SHA} # v7.0.1", f"actions/checkout@{SHA}"), "no version comment")

	def test_unlisted_action_fails(self):
		self.assertFlagged(self.mutate(f"actions/checkout@{SHA}", f"someone/else@{SHA}"), "not on the allow-list")

	def test_expression_in_run_fails(self):
		self.assertFlagged(self.mutate('run: python -I -c "import sys; print(sys.version)"', "run: echo ${{ github.event.pull_request.title }}"), "expression inside run")

	def test_expression_in_multiline_run_fails(self):
		self.assertFlagged(self.mutate("          echo \"VERSION=$version\" >> \"$GITHUB_ENV\"", "          echo ${{ github.ref_name }}"), "expression inside run")

	def test_expression_in_env_is_fine(self):
		self.assertEqual(lint(self.good), [])
		self.assertIn("${{ github.workspace }}", self.good)

	def test_missing_top_level_permissions(self):
		self.assertFlagged(self.mutate("permissions:\n  contents: read\n\nconcurrency", "concurrency"), "top-level permissions")

	def test_top_level_write_fails(self):
		self.assertFlagged(self.mutate("permissions:\n  contents: read\n\nconcurrency", "permissions:\n  contents: write\n\nconcurrency"), "top-level permission")

	def test_missing_job_permissions(self):
		self.assertFlagged(self.mutate("    timeout-minutes: 45\n    permissions:\n      contents: read\n", "    timeout-minutes: 45\n"), "permissions must be a mapping")

	def test_write_in_a_job_that_is_not_allowed(self):
		self.assertFlagged(self.mutate("    timeout-minutes: 45\n    permissions:\n      contents: read\n", "    timeout-minutes: 45\n    permissions:\n      contents: write\n"), "write permission contents")

	def test_id_token_write_outside_attest(self):
		self.assertFlagged(self.mutate("    timeout-minutes: 45\n    permissions:\n      contents: read\n", "    timeout-minutes: 45\n    permissions:\n      contents: read\n      id-token: write\n"), "write permission id-token")

	def test_pull_request_target_fails(self):
		self.assertFlagged(self.mutate("on:\n  pull_request:", "on:\n  pull_request_target:"), "pull_request_target")

	def test_workflow_run_fails(self):
		self.assertFlagged(self.mutate("  workflow_dispatch:\n", "  workflow_dispatch:\n  workflow_run:\n"), "workflow_run")

	def test_other_secret_fails(self):
		self.assertFlagged(self.mutate("    env:\n      RUSTFLAGS:", "    env:\n      TOKEN: ${{ secrets.DEPLOY_KEY }}\n      RUSTFLAGS:"), "secret DEPLOY_KEY")

	def test_github_token_is_allowed(self):
		self.assertEqual(lint(self.mutate("    env:\n      RUSTFLAGS:", "    env:\n      GH_TOKEN: ${{ secrets.GITHUB_TOKEN }}\n      RUSTFLAGS:")), [])

	def test_secrets_inherit_and_index_fail(self):
		self.assertFlagged(self.good + "\n# secrets: inherit\n  x:\n    secrets: inherit\n", "secrets: inherit")
		self.assertFlagged(self.mutate("    env:\n      RUSTFLAGS:", "    env:\n      T: ${{ secrets['X'] }}\n      RUSTFLAGS:"), "indexed secrets")

	def test_checkout_without_persist_credentials_false(self):
		self.assertFlagged(self.mutate("        with:\n          persist-credentials: false\n", "        with:\n          fetch-depth: 0\n"), "persist-credentials: false")

	def test_missing_timeout(self):
		self.assertFlagged(self.mutate("    timeout-minutes: 45\n", ""), "timeout-minutes")

	def test_latest_runner_fails(self):
		self.assertFlagged(self.mutate("    runs-on: windows-2025\n", "    runs-on: windows-latest\n"), "no -latest")
		self.assertFlagged(self.mutate("os: [ubuntu-24.04, windows-2025]", "os: [ubuntu-latest, windows-2025]"), "no -latest")

	def test_missing_concurrency(self):
		self.assertFlagged(self.mutate("concurrency:\n  group: release-check-${{ github.workflow }}-${{ github.ref }}\n  cancel-in-progress: true\n", ""), "concurrency")

	def test_artifact_retention(self):
		self.assertFlagged(self.mutate("retention-days: 7", "retention-days: 30"), "retention-days")
		self.assertFlagged(self.mutate("          retention-days: 7\n", ""), "retention-days")

	def test_gh_release_edit_upload_and_latest_fail(self):
		for cmd, needle in (("gh release edit v1 --notes x", "gh release edit"), ("gh release upload v1 f", "gh release upload"), ("gh release delete v1", "gh release delete"), ("gh release create v1 --draft --verify-tag --latest", "--latest")):
			self.assertFlagged(self.good + f"\n# {cmd}\n", needle)

	def test_gh_release_create_needs_draft_and_verify_tag(self):
		self.assertFlagged(self.good + "\n# gh release create v1 --draft\n", "--verify-tag")
		self.assertFlagged(self.good + "\n# gh release create v1 --verify-tag\n", "--draft")


class ReleaseMutations(unittest.TestCase):
	"""Mutations of the real release.yml (EPIC-017 D-11, D-13)."""

	def setUp(self):
		self.good = read("release.yml")

	def flagged(self, text, needle):
		findings = lint(text, "release.yml")
		self.assertTrue(any(needle in f for f in findings), f"{needle!r} not in {findings}")

	def mutate(self, old, new, count=1):
		self.assertIn(old, self.good)
		return self.good.replace(old, new, count)

	def test_real_file_passes(self):
		self.assertEqual(lint(self.good, "release.yml"), [])

	def test_write_only_in_publish(self):
		self.flagged(self.mutate("    timeout-minutes: 60\n    permissions:\n      contents: read\n", "    timeout-minutes: 60\n    permissions:\n      contents: write\n"), "write permission contents")
		self.flagged(self.mutate("    timeout-minutes: 60\n    permissions:\n      contents: read\n", "    timeout-minutes: 60\n    permissions:\n      contents: write\n"), "build permissions must be exactly")

	def test_publish_must_write_and_need_build(self):
		self.flagged(self.mutate("    needs: [build, attest]\n", "    needs: attest\n"), "publish must need build")
		self.flagged(self.mutate("    needs: [build, attest]\n", "    needs: build\n"), "publish must need attest")
		self.flagged(self.mutate("    needs: [build, attest]\n", ""), "publish must need build")
		self.flagged(self.mutate("    permissions:\n      contents: write\n", "    permissions:\n      contents: read\n"), "publish needs contents: write")

	def test_draft_and_verify_tag_are_required(self):
		self.flagged(self.mutate("--draft --verify-tag", "--verify-tag"), "without --draft")
		self.flagged(self.mutate("--draft --verify-tag", "--draft"), "without --verify-tag")

	def test_edit_upload_delete_and_latest_are_refused(self):
		for sub in ("edit", "upload", "delete"):
			self.flagged(self.good + f"\n# gh release {sub} x\n", f"gh release {sub}")
		self.flagged(self.mutate("--draft --verify-tag", "--draft --verify-tag --latest"), "--latest")

	def test_triggers(self):
		self.flagged(self.mutate("on:\n  push:\n    tags: [\"v*.*.*\"]\n", "on:\n  push:\n    tags: [\"v*.*.*\"]\n  workflow_dispatch:\n"), "only on push of tags")
		self.flagged(self.mutate("on:\n  push:\n    tags: [\"v*.*.*\"]\n", "on:\n  push:\n    tags: [\"v*\"]\n"), "exactly v*.*.*")
		self.flagged(self.mutate("on:\n  push:\n    tags: [\"v*.*.*\"]\n", "on:\n  push:\n    branches: [main]\n    tags: [\"v*.*.*\"]\n"), "only on push of tags")
		self.flagged(self.mutate("on:\n  push:\n    tags: [\"v*.*.*\"]\n", "on:\n  pull_request:\n"), "only on push of tags")

	def test_attest_permissions_are_exact_and_only_there(self):
		both = "      id-token: write\n      attestations: write\n"
		self.flagged(self.mutate(both, both + "      packages: write\n"), "write permission packages")
		self.flagged(self.mutate(both, "      id-token: write\n"), "attest permissions must be exactly")
		self.flagged(self.mutate(both, "      attestations: write\n"), "attest permissions must be exactly")
		self.flagged(self.mutate("    needs: build\n    runs-on: ubuntu-24.04\n    timeout-minutes: 10\n", "    runs-on: ubuntu-24.04\n    timeout-minutes: 10\n"), "attest must need build")
		publish_perms = "    timeout-minutes: 20\n    permissions:\n      contents: write\n"
		self.flagged(self.mutate(publish_perms, publish_perms + "      id-token: write\n"), "id-token: write appears outside attest")
		self.flagged(self.mutate(publish_perms, publish_perms + "      attestations: write\n"), "attestations: write appears outside attest")

	def test_attest_action_only_in_the_attest_job(self):
		step = "      - uses: actions/attest-build-provenance@4d101475d8b20a2381f78447822ac1eab6504dd8 # v4.2.2\n        with:\n          subject-path: x\n"
		marker = "      - name: Verify the provenance attestation of the archive\n"
		self.flagged(self.mutate(marker, step + marker), "attest job only")

	def test_publish_must_verify_the_attestation(self):
		self.flagged(self.good.replace("gh attestation verify", "gh attestation show"), "must verify the attestation")

	def test_cache_is_refused(self):
		step = "      - uses: Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0 # v2.9.3\n"
		self.flagged(self.mutate("      - name: Install toolchain from rust-toolchain.toml\n", step + "      - name: Install toolchain from rust-toolchain.toml\n"), "no cache")

	def test_tag_name_only_through_env(self):
		self.flagged(self.mutate('check_version.py --tag "$TAG" --git-checks\n          echo', 'check_version.py --tag "${{ github.ref_name }}" --git-checks\n          echo'), "expression inside run")

	def test_token_only_github_token(self):
		self.flagged(self.mutate("GH_TOKEN: ${{ secrets.GITHUB_TOKEN }}", "GH_TOKEN: ${{ secrets.PAT }}"), "secret PAT")

	def test_future_sign_job_may_use_minisign_secrets_only(self):
		sign = (
			"\n  sign:\n    name: sign\n    needs: build\n    runs-on: ubuntu-24.04\n    timeout-minutes: 10\n"
			"    permissions:\n      contents: read\n    steps:\n      - name: sign\n        env:\n          KEY: ${{ secrets.MINISIGN_SECRET_KEY }}\n        run: echo ok\n"
		)
		self.assertEqual(lint(self.good + sign, "release.yml"), [])
		self.flagged(self.good + sign.replace("MINISIGN_SECRET_KEY", "OTHER_KEY"), "secret OTHER_KEY")
		self.flagged(self.good + sign.replace("sign:\n    name: sign", "signx:\n    name: sign").replace("steps:\n      - name: sign", "steps:\n      - name: sign"), "secret MINISIGN_SECRET_KEY")
		self.flagged(self.good + sign.replace("contents: read", "contents: write"), "write permission contents")


class ParserCases(unittest.TestCase):
	def test_unsupported_constructs_fail_closed(self):
		for text in ("a: &x\n  b: 1\n", "a: {b: 1}\n", "a: *x\n", "a: 1\na: 2\n", "a:\n\tb: 1\n", "a: b\n  c\n"):
			with self.assertRaises(cw.YamlError, msg=text):
				cw.parse_workflow(text)
		findings = lint("jobs:\n  a: {x: 1}\n")
		self.assertTrue(any("unsupported or malformed" in f for f in findings))

	def test_supported_subset(self):
		doc = cw.parse_workflow(
			"on:\n  push:\n    tags: [\"v*.*.*\", main]\n# comment\nenv: {}\njobs:\n  a:\n    steps:\n      - name: x # trailing\n        run: |\n          echo a # kept\n\n          echo b\n      - uses: o/r@abc\n      - plain\n"
		)
		self.assertEqual(doc["on"]["push"]["tags"], ["v*.*.*", "main"])
		self.assertEqual(doc["env"], {})
		steps = doc["jobs"]["a"]["steps"]
		self.assertEqual(steps[0]["name"], "x")
		self.assertEqual(steps[0]["run"], "echo a # kept\n\necho b\n")
		self.assertEqual(steps[1], {"uses": "o/r@abc"})
		self.assertEqual(steps[2], "plain")

	def test_existing_repository_workflows_parse(self):
		for path in WORKFLOWS.glob("*.yml"):
			cw.parse_workflow(path.read_text(encoding="utf-8"))

	def test_no_jobs(self):
		self.assertEqual(lint("name: x\n"), ["release-check.yml: no jobs found"])


class Cli(unittest.TestCase):
	def test_cli(self):
		with tempfile.TemporaryDirectory() as d:
			bad = pathlib.Path(d) / "bad.yml"
			bad.write_text("on: pull_request_target\njobs:\n  a:\n    runs-on: x\n", encoding="utf-8")
			with contextlib.redirect_stderr(io.StringIO()), contextlib.redirect_stdout(io.StringIO()):
				self.assertEqual(cw.main([str(bad)]), 1)
				self.assertEqual(cw.main([str(WORKFLOWS / "release-check.yml")]), 0)
				self.assertEqual(cw.main([str(pathlib.Path(d) / "none.yml")]), 1)
				self.assertEqual(cw.main([]), 2)


if __name__ == "__main__":
	unittest.main()
