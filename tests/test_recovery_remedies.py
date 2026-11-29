"""Name-independent remedy selection; hermetic, no network or live mutations."""
import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "frontier" / "tools"))
from recovery_remedies import (  # noqa: E402
    Obstruction, integration_obstruction, remedy_ids, validate_remedy_declaration,
)


def card(cid, status="open", **kwargs):
    return {"id": cid, "status": status, **kwargs}


class RemedyDiscoveryTests(unittest.TestCase):
    def test_condition_from_structure_not_claim_name_or_message(self):
        self.assertEqual(integration_obstruction(card("any", "idea"), None),
                         Obstruction("integration-admission", "any"))
        self.assertEqual(integration_obstruction(card("any", "review"), None),
                         Obstruction("integration-reservation", "any"))
        self.assertIsNone(integration_obstruction(card("any"), {"phase": "parked"}))
        self.assertIsNone(integration_obstruction(card("any", "done"), None))
        self.assertIsNone(integration_obstruction(None, None))

    def test_rename_every_claim_and_replace_remedy(self):
        for blocked, remedy in (("old", "repair-a"), ("new", "different-id")):
            claims = {blocked: card(blocked, "idea"),
                      remedy: card(remedy, remedies=["integration-admission"]),
                      "pressure-relief-enablement": card("pressure-relief-enablement")}
            sensed = integration_obstruction(claims[blocked], None)
            self.assertEqual(remedy_ids(sensed, claims), (remedy,))

    def test_multiple_independent_candidates_and_no_self_edge(self):
        claims = {name: card(name, remedies=["integration-reservation"])
                  for name in ("target", "one", "two")}
        claims["three"] = card("three", remedies=["integration-admission"])
        self.assertEqual(remedy_ids(Obstruction("integration-reservation", "target"), claims),
                         ("one", "two"))
        self.assertEqual(remedy_ids(Obstruction("integration-reservation", "target"),
                                    dict(reversed(list(claims.items())))), ("one", "two"))

    def test_unknown_missing_and_terminal_do_not_invent_work(self):
        claims = {"done": card("done", "done", remedies=["integration-admission"]),
                  "bad": card("bad", remedies="integration-admission"),
                  "wrong": card("wrong", remedies=["not-a-condition"]),
                  "unrelated": card("unrelated")}
        self.assertEqual(remedy_ids(Obstruction("integration-admission", "target"), claims), ())
        self.assertEqual(remedy_ids(None, claims), ())
        self.assertEqual(remedy_ids(Obstruction("unknown", "target"), claims), ())

    def test_candidates_are_not_admission_authority(self):
        claims = {"held": card("held", remedies=["integration-reservation"]),
                  "owner": card("owner", needs_louis="decision", remedies=["integration-reservation"]),
                  "idea": card("idea", "idea", remedies=["integration-reservation"])}
        self.assertEqual(remedy_ids(Obstruction("integration-reservation", "target"), claims),
                         ("held", "idea", "owner"))

    def test_invalid_declarations(self):
        for bad in ([], "integration-admission", ["unknown"], [None],
                    ["integration-admission", "integration-admission"]):
            self.assertTrue(validate_remedy_declaration(card("a", remedies=bad)))
        self.assertFalse(validate_remedy_declaration(card("a")))
        self.assertFalse(validate_remedy_declaration(card("a", remedies=["integration-admission"])))


if __name__ == "__main__":
    unittest.main()
