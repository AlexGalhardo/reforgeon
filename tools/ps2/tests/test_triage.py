import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))

import triage  # noqa: E402

REPORT = """title.iso
  frames=3 secs=1.0 fps=3.0 halt=false idle=false pc=0x00100008 last_rpc=0x80000001#4 rpc=9 disc_reads=2 prims=1
"""


class Triage(unittest.TestCase):
	def test_parses_the_report_line(self):
		fields = triage.parse(REPORT)
		self.assertEqual(fields["pc"], "0x00100008")
		self.assertEqual(fields["last_rpc"], "0x80000001#4")

	def test_classifies_how_far_a_title_got(self):
		fields = triage.parse(REPORT)
		self.assertEqual(triage.classify(fields), "busy")
		self.assertEqual(triage.classify(fields | {"idle": "true"}), "idle")
		self.assertEqual(triage.classify(fields | {"prims": "500"}), "draws")
		self.assertEqual(triage.classify(fields | {"pc": "0x97B65274"}), "crash")
		self.assertEqual(triage.classify(fields | {"halt": "true"}), "crash")
		self.assertEqual(triage.classify({}), "error")

	def test_a_kernel_segment_address_is_not_a_crash(self):
		fields = triage.parse(REPORT) | {"pc": "0x80100008"}
		self.assertEqual(triage.classify(fields), "busy")


if __name__ == "__main__":
	unittest.main()
