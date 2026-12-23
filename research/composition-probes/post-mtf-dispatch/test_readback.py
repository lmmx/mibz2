"""Read-only archive checks. Fetch origin/evidence and the v5 source commit first."""
import json
import unittest
from unittest.mock import patch

import readback as rb


def example():
    return rb.read(rb.V5, rb.V5_HEAD)


class Receipts(unittest.TestCase):
    def test_four_bundles(self):
        result = example()
        self.assertEqual((result["sample_count"], result["batches"]), (6144, 4))
        self.assertNotIn("result", result)

    def test_changed_metadata(self):
        real = rb.git
        for event, field, value, why in [
            ("ended", "pin", "f" * 40, "ended pin"),
            ("ended", "exit", 1, "attempt failed"),
            ("started", "lane", "exploratory", "lane"),
            ("started", "roles", {}, "wrong roles"),
            ("started", "budget_seconds", 1, "budget_seconds"),
            ("evidence", "completeness", "partial", "incomplete"),
            ("evidence", "registration", "f" * 64, "wrong plan"),
            ("batch-0000", "index", 1, "batch"),
            ("batch-0000", "sha256", "0" * 64, "bundle digest"),
            ("batch-0000", "size", 0, "bundle length"),
            ("batch-0001", "effort_seconds", 0, "inner receipt"),
            ("evidence", "sha256", "f" * 64, "final vs last"),
        ]:
            def changed(*args):
                data = real(*args)
                if args[0] == "show" and args[1].endswith(f"/{event}.json") and ":receipts/" in args[1]:
                    return json.dumps({**json.loads(data), field: value}).encode()
                return data

            with self.subTest(event=event, field=field), patch.object(rb, "git", changed):
                with self.assertRaisesRegex(ValueError, why):
                    example()

    def test_changed_partial(self):
        original = rb.verify_batch

        def mismatch(*args):
            data = original(*args)
            # Same JSON value, different bytes from the full archive.
            return data + b"\n" if args[1]["index"] == 1 else data

        with patch.object(rb, "verify_batch", mismatch), self.assertRaisesRegex(ValueError, "changed batch"):
            example()


if __name__ == "__main__":
    unittest.main()
