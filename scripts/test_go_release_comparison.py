import unittest

from go_release_comparison import ExactRelease, decode_selection, grade, release_scope


class GoComparisonTest(unittest.TestCase):
    def test_scope_keeps_minor_versions_distinct_and_rejects_multiple(self):
        self.assertEqual(release_scope("go 1.24."), "1.24")
        self.assertIsNone(release_scope("go 1.24.1"))
        self.assertIsNone(release_scope("go 1.22 or 1.23"))

    def test_no_wrong_release_or_action_answer(self):
        engine = ExactRelease([{"id": "one", "release": "1.24", "subject": "os.root"}])
        self.assertEqual(engine.choose("Go 1.24: os.Root"), ("verified", "one"))
        self.assertEqual(engine.choose("Go 1.23: os.Root"), ("unverified", None))
        self.assertEqual(engine.choose("Write a program using os.Root in Go 1.24"), ("clarify", None))
        self.assertEqual(engine.choose("Go 1.24: will os.Root save money?"), ("clarify", None))

    def test_model_must_select_an_available_passage_or_withhold(self):
        self.assertEqual(decode_selection('{"citation":1}', ["one"]), ("verified", "one"))
        self.assertEqual(decode_selection('{"citation":0}', ["one"]), ("withheld", None))
        for raw in ('{"citation":true}', '{"citation":2}', '{"citation":-1}', '{}'):
            self.assertEqual(decode_selection(raw, ["one"]), ("invalid", None))

    def test_wrong_and_unsupported_answers_are_penalized(self):
        self.assertEqual(grade({"evidence": "one"}, "verified", "other"), "incorrect")
        self.assertEqual(grade({}, "verified", "one"), "incorrect")
        self.assertEqual(grade({"evidence": "one"}, "clarify", None), "miss")


if __name__ == "__main__":
    unittest.main()
