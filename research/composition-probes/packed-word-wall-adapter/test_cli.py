#!/usr/bin/env python3
"""Exercise the real adapter. Smoke durations check rows only, never performance."""

import bz2
import hashlib
import pathlib
import subprocess
import sys
import tempfile

ARMS = ["ship", "pw:par:C2_co12_s16_s8", "pw:par:P1_full_k8_s32_w8"]


def main():
    """Check real decoders, sample-row ordering and fail-closed CLI inputs."""
    binary = pathlib.Path(sys.argv[1]).resolve()
    fixtures = {}
    raw = b'{"id":"Q123456789","description":"paired output delivery"}\n' * 55000
    fixtures["text"] = (raw, bz2.compress(raw))
    raw = b"AAAABBBBBCCCCCCCCCDDDDDDDDDDDDDDDD0123456789\n" * 70000
    fixtures["rle"] = (raw, bz2.compress(raw))
    parts = [
        bytes((i * 37 + i // 31 + level) & 255 for i in range(1_100_000)) for level in [1, 2, 9]
    ]
    fixtures["mixed_levels"] = (
        b"".join(parts),
        b"".join(bz2.compress(part, compresslevel=level) for part, level in zip(parts, [1, 2, 9])),
    )
    total = 0
    with tempfile.TemporaryDirectory() as directory:
        root = pathlib.Path(directory)
        for name, (raw, compressed) in fixtures.items():
            path = root / f"{name}.bz2"
            path.write_bytes(compressed)
            sha = hashlib.sha256(raw).hexdigest()
            for threads in [1, 4, 8, 12]:
                args = [
                    str(binary),
                    "--corpus",
                    name,
                    "--file",
                    str(path),
                    "--sha256",
                    sha,
                    "--raw-bytes",
                    str(len(raw)),
                    "--threads",
                    str(threads),
                    "--rounds",
                    "0",
                    "--offset",
                    "0",
                    "--arms",
                    ",".join(ARMS),
                ]
                run = subprocess.run(args, capture_output=True, text=True, timeout=90, check=True)
                rows = [line.split("\t") for line in run.stdout.splitlines()]
                assert len(rows) == 3, run.stdout
                assert all(
                    row[0] == "PARITY" and row[4:] == ["OK", str(len(raw)), sha] for row in rows
                )
                total += len(rows)
                print(f"PARITY_OK\t{name}\t{threads}\t3\t{len(raw)}\t{sha}")
            # One small mechanistic smoke per input, not a performance comparison.
            args[args.index("--rounds") + 1] = "2"
            args[args.index("--offset") + 1] = "2"
            run = subprocess.run(args, capture_output=True, text=True, timeout=90, check=True)
            rows = [
                line.split("\t") for line in run.stdout.splitlines() if line.startswith("RUN\t")
            ]
            assert len(rows) == 6
            for i, row in enumerate(rows):
                round_, step = divmod(i, 3)
                assert row[2] == ARMS[(round_ + step + 2) % 3]
                assert row[4:6] == [str(round_), str(step)] and int(row[6]) > 0
                assert int(row[7]) == len(raw)
            print(f"SMOKE_ROWS_OK\t{name}\t6\tUNINTERPRETED_VM_TIMING")
            print(run.stdout, end="")

        # Errors must fail before emitting any sample, including malformed streams.
        def refuses(label, altered):
            run = subprocess.run(altered, capture_output=True, text=True, timeout=30)
            assert run.returncode != 0 and "RUN\t" not in run.stdout, (
                label,
                run.stdout,
                run.stderr,
            )
            print(f"REFUSED\t{label}")

        for key, value in [
            ("--sha256", "0" * 64),
            ("--sha256", "x" * 64),
            ("--raw-bytes", str(2**64 - 1)),
            ("--threads", "0"),
            ("--threads", "21"),
            ("--rounds", "101"),
            ("--arms", ""),
            ("--arms", "ship,ship"),
            ("--arms", "pw:par:P3_full_k12_s32_w16"),
        ]:
            altered = args.copy()
            altered[altered.index(key) + 1] = value
            refuses(f"{key}={value}", altered)
        refuses("unknown flag", args + ["--unknown", "1"])
        refuses("duplicate flag", args + ["--threads", "1"])
        refuses("unpaired argument", args + ["--rounds"])
        truncated = root / "truncated.bz2"
        truncated.write_bytes(compressed[: len(compressed) // 2])
        altered = args.copy()
        altered[altered.index("--file") + 1] = str(truncated)
        refuses("truncated stream", altered)
    print(f"PASS: {total} complete-output parity checks; 18 smoke rows; 13 refusals")


if __name__ == "__main__":
    main()
