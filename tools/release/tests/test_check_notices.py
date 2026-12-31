import contextlib
import io
import json
import pathlib
import tempfile
import unittest

from helpers import REPO_ROOT, load

cn = load("check_notices")

DENY = """
[licenses]
allow = ["MIT", "Apache-2.0", "BSD-3-Clause", "Zlib"]
"""

TABLE = """# Notices

## Distributed third-party code

Intro.

| Crate | Version | Licence | Used by |
| --- | --- | --- | --- |
| `alpha` | 1.0.0 | MIT OR Apache-2.0 | x |
| `beta`, `gamma` | 2.0.0, 3.0.0 | MIT | x |
| `delta`, `eps` | 0.1.0 | Zlib | x |
| `grouped-a`, `grouped-b` | see `Cargo.lock` | MIT OR Apache-2.0 | transitive |

## Not distributed

| `ignored` | 9.9.9 | GPL-3.0-only | y |
"""


SECTIONS = "\n## Downloaded, not distributed\n\n## Source\n\n## Never distributed\n"


def pkg(name, version, lic, source="registry+https://github.com/rust-lang/crates.io-index"):
	return {"id": f"{name} {version}", "name": name, "version": version, "license": lic, "source": source}


def meta(packages, edges, members=("app 0.1.0",)):
	nodes = []
	for p in packages:
		deps = [{"pkg": d, "dep_kinds": [{"kind": k, "target": None}]} for (s, d, k) in edges if s == p["id"]]
		nodes.append({"id": p["id"], "deps": deps})
	return {"packages": packages, "workspace_members": list(members), "resolve": {"nodes": nodes}}


class NoticeCase(unittest.TestCase):
	def setUp(self):
		self.tmp = tempfile.TemporaryDirectory()
		self.deny = pathlib.Path(self.tmp.name) / "deny.toml"
		self.deny.write_text(DENY, encoding="utf-8")

	def tearDown(self):
		self.tmp.cleanup()

	def run_check(self, packages, edges, table=TABLE):
		app = pkg("app", "0.1.0", "MIT OR Apache-2.0", source=None)
		return cn.check(meta([app] + packages, edges), ["app"], table, self.deny)


class Agreement(NoticeCase):
	def test_all_rows_present(self):
		pk = [pkg("alpha", "1.0.0", "MIT OR Apache-2.0"), pkg("beta", "2.0.0", "MIT"), pkg("gamma", "3.0.0", "MIT")]
		edges = [("app 0.1.0", p["id"], None) for p in pk]
		self.assertEqual(self.run_check(pk, edges), [])

	def test_missing_crate_is_named(self):
		pk = [pkg("zeta", "1.0.0", "MIT")]
		f = self.run_check(pk, [("app 0.1.0", "zeta 1.0.0", None)])
		self.assertEqual(f, ["zeta 1.0.0: missing from THIRD_PARTY_NOTICES.md"])

	def test_differing_licence(self):
		pk = [pkg("beta", "2.0.0", "Apache-2.0")]
		f = self.run_check(pk, [("app 0.1.0", "beta 2.0.0", None)])
		self.assertEqual(len(f), 1)
		self.assertIn("notices say 'MIT'", f[0])

	def test_differing_version(self):
		pk = [pkg("alpha", "1.1.0", "MIT OR Apache-2.0")]
		f = self.run_check(pk, [("app 0.1.0", "alpha 1.1.0", None)])
		self.assertIn("notices list version 1.0.0", f[0])

	def test_paired_versions_by_position(self):
		pk = [pkg("beta", "3.0.0", "MIT")]
		f = self.run_check(pk, [("app 0.1.0", "beta 3.0.0", None)])
		self.assertIn("notices list version 2.0.0", f[0])

	def test_single_version_applies_to_all_names(self):
		pk = [pkg("delta", "0.1.0", "Zlib"), pkg("eps", "0.1.0", "Zlib")]
		self.assertEqual(self.run_check(pk, [("app 0.1.0", p["id"], None) for p in pk]), [])

	def test_grouped_row_matches_any_version_but_checks_licence(self):
		pk = [pkg("grouped-a", "7.7.7", "MIT OR Apache-2.0")]
		self.assertEqual(self.run_check(pk, [("app 0.1.0", "grouped-a 7.7.7", None)]), [])
		pk = [pkg("grouped-b", "7.7.7", "MIT")]
		f = self.run_check(pk, [("app 0.1.0", "grouped-b 7.7.7", None)])
		self.assertIn("notices say", f[0])

	def test_disallowed_licence(self):
		pk = [pkg("beta", "2.0.0", "GPL-2.0-only")]
		table = TABLE.replace("| `beta`, `gamma` | 2.0.0, 3.0.0 | MIT |", "| `beta`, `gamma` | 2.0.0, 3.0.0 | GPL-2.0-only |")
		f = self.run_check(pk, [("app 0.1.0", "beta 2.0.0", None)], table)
		self.assertEqual(len(f), 1)
		self.assertIn("outside the allowed list", f[0])

	def test_or_expression_needs_one_allowed_side(self):
		self.assertTrue(cn.satisfiable("GPL-2.0-only OR MIT", {"MIT"}))
		self.assertFalse(cn.satisfiable("GPL-2.0-only AND MIT", {"MIT"}))
		self.assertTrue(cn.satisfiable("(MIT OR Apache-2.0) AND Zlib", {"MIT", "Zlib"}))
		self.assertTrue(cn.satisfiable("Apache-2.0 WITH LLVM-exception", {"Apache-2.0"}))
		for bad in ("", "MIT OR", "(MIT", "AND MIT", "MIT MIT"):
			with self.assertRaises(ValueError, msg=bad):
				cn.satisfiable(bad, {"MIT"})

	def test_unparseable_licence_is_a_finding(self):
		pk = [pkg("alpha", "1.0.0", "MIT OR (")]
		f = self.run_check(pk, [("app 0.1.0", "alpha 1.0.0", None)])
		self.assertTrue(any("cannot parse" in x for x in f))

	def test_missing_licence_expression(self):
		pk = [pkg("alpha", "1.0.0", None)]
		f = self.run_check(pk, [("app 0.1.0", "alpha 1.0.0", None)])
		self.assertIn("no licence expression", f[0])

	def test_crate_missing_from_the_table_fails_with_a_clear_message(self):
		pk = [pkg("unlisted", "1.0.0", "MIT")]
		f = self.run_check(pk, [("app 0.1.0", "unlisted 1.0.0", None)])
		self.assertEqual(len(f), 1)
		self.assertIn("missing from THIRD_PARTY_NOTICES.md", f[0])

	def test_deny_exceptions_are_honoured(self):
		self.deny.write_text(DENY + '\n[[licenses.exceptions]]\ncrate = "beta"\nallow = ["GPL-2.0-only"]\n', encoding="utf-8")
		table = TABLE.replace("| `beta`, `gamma` | 2.0.0, 3.0.0 | MIT |", "| `beta`, `gamma` | 2.0.0, 3.0.0 | GPL-2.0-only |")
		pk = [pkg("beta", "2.0.0", "GPL-2.0-only")]
		self.assertEqual(self.run_check(pk, [("app 0.1.0", "beta 2.0.0", None)], table), [])

	def test_licence_operand_order_and_build_metadata_are_ignored(self):
		pk = [pkg("alpha", "1.0.0+spec-1.1.0", "Apache-2.0 OR MIT")]
		self.assertEqual(self.run_check(pk, [("app 0.1.0", pk[0]["id"], None)]), [])

	def test_dev_and_build_dependencies_are_not_in_the_graph(self):
		pk = [pkg("zeta", "1.0.0", "MIT"), pkg("eta", "1.0.0", "MIT")]
		f = self.run_check(pk, [("app 0.1.0", "zeta 1.0.0", "dev"), ("app 0.1.0", "eta 1.0.0", "build")])
		self.assertEqual(f, [])

	def test_transitive_normal_dependency_is_in_the_graph(self):
		pk = [pkg("alpha", "1.0.0", "MIT OR Apache-2.0"), pkg("zeta", "1.0.0", "MIT")]
		f = self.run_check(pk, [("app 0.1.0", "alpha 1.0.0", None), ("alpha 1.0.0", "zeta 1.0.0", None)])
		self.assertEqual(f, ["zeta 1.0.0: missing from THIRD_PARTY_NOTICES.md"])

	def test_workspace_crates_need_no_row(self):
		own = pkg("own", "0.1.0", "MIT OR Apache-2.0", source=None)
		self.assertEqual(self.run_check([own], [("app 0.1.0", "own 0.1.0", None)]), [])

	def test_bad_table_shapes(self):
		self.assertEqual(cn.check(meta([], []), ["app"], "no section", self.deny), ["no '## Distributed third-party code' section"])
		bad = TABLE.replace("2.0.0, 3.0.0", "2.0.0, 3.0.0, 4.0.0")
		f = self.run_check([pkg("alpha", "1.0.0", "MIT OR Apache-2.0")], [("app 0.1.0", "alpha 1.0.0", None)], bad)
		self.assertTrue(any("3 versions" in x for x in f))

	def test_required_sections(self):
		self.assertEqual(len(cn.check_sections(TABLE)), 3)
		full = TABLE + "\n## Downloaded, not distributed\n\n## Source\n\n## Never distributed\n"
		self.assertEqual(cn.check_sections(full), [])
		f = cn.check(meta([], [], members=("app 0.1.0",)) | {"packages": [pkg("app", "0.1.0", "MIT", source=None)]}, ["app"], TABLE, self.deny, require_sections=True)
		self.assertEqual(len(f), 3)

	def test_no_root_package(self):
		with self.assertRaises(RuntimeError):
			cn.check(meta([], []), ["nothing"], TABLE, self.deny)


class Cli(unittest.TestCase):
	def test_cli_with_metadata_file(self):
		with tempfile.TemporaryDirectory() as d:
			d = pathlib.Path(d)
			app = pkg("reforgeon-cli", "0.1.0", "MIT", source=None)
			(d / "m.json").write_text(json.dumps(meta([app], [], members=("reforgeon-cli 0.1.0",))), encoding="utf-8")
			(d / "n.md").write_text(TABLE + SECTIONS, encoding="utf-8")
			(d / "deny.toml").write_text(DENY, encoding="utf-8")
			args = ["--metadata", str(d / "m.json"), "--notices", str(d / "n.md"), "--deny", str(d / "deny.toml")]
			with contextlib.redirect_stdout(io.StringIO()):
				self.assertEqual(cn.main(args), 0)
			with contextlib.redirect_stderr(io.StringIO()):
				self.assertEqual(cn.main(args + ["--root-package", "nothing"]), 2)
				self.assertEqual(cn.main(["--bogus"]), 2)

	def test_real_deny_file_parses(self):
		allowed, _ = cn.allowed_licenses(REPO_ROOT / "deny.toml")
		self.assertIn("MIT", allowed)


if __name__ == "__main__":
	unittest.main()
