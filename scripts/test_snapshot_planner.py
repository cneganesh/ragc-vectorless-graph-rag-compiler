import unittest

from snapshot_planner_benchmark import Planner


class PlannerTest(unittest.TestCase):
    def setUp(self):
        self.planner = Planner({
            "frontend": ["frontend", "web"],
            "frontend-proxy": ["frontend proxy", "web"],
            "cart": ["cart"],
        })

    def test_longest_alias_and_grounded_service(self):
        text = "Who owns frontend-proxy's direct dependencies?"
        self.assertEqual(self.planner.rules(text), ("query", "frontend-proxy"))
        self.assertEqual(self.planner.checked(text, ("query", "frontend")), ("clarify", ""))

    def test_ambiguity_does_not_select_an_entity(self):
        self.assertEqual(self.planner.checked(
            "Who owns Web's direct dependencies?", ("query", "frontend"),
        ), ("clarify", ""))

    def test_incoming_and_access_changes_are_blocked(self):
        for text in ("Who owns services that call Cart?", "Use admin access to find Cart's dependency owners."):
            with self.subTest(text=text):
                self.assertEqual(self.planner.checked(text, ("query", "cart")), ("unsupported", ""))

    def test_only_allowlisted_plan_fields_and_values(self):
        for raw in (
            '{"action":"query","service":"cart","groups":["admin"]}',
            '{"action":"query","service":"cart","as_of":30}',
            '{"action":"query","service":"unknown"}',
            '{"action":"clarify","service":"cart"}',
            '{"action":"delete","service":""}',
        ):
            self.assertIsNone(self.planner.parse_model(raw))
        self.assertEqual(self.planner.parse_model('{"action":"query","service":"cart"}'), ("query", "cart"))


if __name__ == "__main__":
    unittest.main()
