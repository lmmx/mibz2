"""Untimed private-output parity check, with no dependency on an installed wheel."""

import bz2
from concurrent.futures import ThreadPoolExecutor
import random
import unittest

import _placed


class PlacedPython(unittest.TestCase):
    def test_literal_column_runs_empty_and_multiple_streams(self):
        a = random.Random(78).randbytes(250_003)
        b = b"X" * 1_200_003 + b"\n"
        inputs = bz2.compress(a, compresslevel=1) + bz2.compress(b"") + bz2.compress(b)
        expected = bz2.decompress(inputs)
        for threads in (0, 1, 3, 10, 2000):
            result, direct = _placed.decompress_exact(inputs, len(expected), threads)
            self.assertTrue(direct)
            self.assertIs(type(result), bytes)
            self.assertEqual(result, a + b)
        self.assertEqual(_placed.decompress_exact(bz2.compress(b""), 0), (b"", True))

    def test_wrong_length(self):
        raw = b"mibz2" * 80_000
        payload = bz2.compress(raw, compresslevel=1)
        for size in (0, 1, len(raw) - 1, len(raw) + 1):
            with self.assertRaises(ValueError):
                _placed.decompress_exact(payload, size, 4)
        for size in (-1, 2**63):
            with self.assertRaises(OverflowError):
                _placed.decompress_exact(payload, size, 4)

    def test_late_error_precedes_size_mismatch(self):
        raw = b"correct prefix" * 12_000
        stream = bz2.compress(raw, compresslevel=1)
        damaged = bytearray(stream)
        damaged[-2] ^= 0x40
        payload = stream + bytes(damaged)
        messages = set()
        for size in (0, 1, len(raw), 2 * len(raw), 2 * len(raw) + 1):
            with self.assertRaises(OSError) as ctx:
                _placed.decompress_exact(payload, size, 3)
            messages.add(str(ctx.exception))
        self.assertEqual(len(messages), 1)
        for invalid in (b"", stream[:-3], stream + b"trailing"):
            with self.assertRaises(OSError):
                _placed.decompress_exact(invalid, len(raw), 2)

    def test_input_snapshot_and_immutable_output(self):
        raw = b"A" * 1_300_000
        payload = bytearray(bz2.compress(raw))
        out, placed = _placed.decompress_exact(payload, len(raw), 2)
        payload.clear()
        self.assertTrue(placed)
        self.assertEqual(out, raw)
        with self.assertRaises(TypeError):
            out[0] = 2

    def test_concurrent_calls_keep_results_private(self):
        inputs = [(bytes([i]) * (400_000 + i)) for i in range(4)]
        with ThreadPoolExecutor(max_workers=2) as pool:
            jobs = [pool.submit(_placed.decompress_exact, bz2.compress(raw), len(raw), 2) for raw in inputs]
            for raw, job in zip(inputs, jobs):
                self.assertEqual(job.result(), (raw, True))

    def test_metadata_limit_replays_valid_input(self):
        # One more real marker than the speculative limit. Production must
        # supply the exact private output without a partial result escaping.
        raw = b"X" * 16_385
        payload = bz2.compress(b"X") * len(raw)
        self.assertEqual(_placed.decompress_exact(payload, len(raw), 3), (raw, False))


if __name__ == "__main__":
    unittest.main()
