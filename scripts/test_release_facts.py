"""Regression tests for release evidence and the chatbot entry point."""

import json
from pathlib import Path
import subprocess
import sys
import unittest

from release_facts import FACTS, ReleaseFacts


class ReleaseFactsTest(unittest.TestCase):
    def setUp(self):
        self.engine = ReleaseFacts.load()

    def test_release_changes_answer(self):
        before = self.engine.answer("What changed for distutils in Python 3.10?")
        after = self.engine.answer("Python 3.12: `distutils`")
        self.assertEqual((before["event"], after["event"]), ("deprecated", "removed"))
        self.assertNotEqual(before["evidence"], after["evidence"])

    def test_missing_scope_and_missing_fact_do_not_emit_evidence(self):
        for question, status in (
            ("Python: distutils", "clarify"),
            ("Kubernetes 1.22: Ingress", "clarify"),
            ("Kubernetes 1.22: networking.k8s.io/v1 Ingress", "unverified"),
            ("Python 3.13: distutils", "unverified"),
            ("Python 3.12 or 3.13: distutils", "clarify"),
        ):
            with self.subTest(question=question):
                result = self.engine.answer(question)
                self.assertEqual(result["status"], status)
                self.assertNotIn("evidence", result)
                self.assertNotIn("citations", result)

    def test_conflicting_fact_load_fails_closed(self):
        first = json.loads(FACTS.read_bytes())[0]
        conflict = {**first, "id": "conflict", "event": "removed"}
        with self.assertRaisesRegex(ValueError, "Duplicate release fact"):
            ReleaseFacts([first, conflict])

    def test_chatbot_json_response(self):
        script = Path(__file__).with_name("release_chat.py")
        raw = subprocess.check_output([
            sys.executable, "-B", str(script), "--question", "Kubernetes v1.25: batch/v1beta1 CronJob"
        ])
        actual = json.loads(raw)
        self.assertEqual(actual["event"], "removed")
        self.assertEqual(actual["evidence"], "k-cronjob-old")
        self.assertEqual(len(actual["citations"]), 1)


if __name__ == "__main__":
    unittest.main()
