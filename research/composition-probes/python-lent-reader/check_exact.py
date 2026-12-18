"""Check decompress_exact with the 10-thread dispatch forced only in an isolated test build."""

import bz2
from pathlib import Path

import _lent
import measure
import mibz2


def check():
    """Use the libbzip2 oracle, both sizing errors and the previous pool error observations."""
    module = Path(_lent.__file__)
    if module.parent != measure.ROOT / "target/python-pool-test":
        raise ValueError("use the separate forced-pool test build described in vm/README.md")
    measure.emit(dict(threads=10, workers=9, module_sha256=measure.sha(module.read_bytes())))
    root = Path(__file__).parent
    samples = list(measure.records(root / "vm/pool.jsonl"))
    cases = ("clean", "stream-crc", "truncated")
    if [(r["corpus"], r["case"]) for r in samples] != [
        (name, case) for name in measure.INPUTS for case in cases
    ]:
        raise ValueError("incomplete pool observations")
    for sample in samples:
        name, case = sample["corpus"], sample["case"]
        original, size = measure.source(name)
        if case == "clean":
            out = _lent.decompress_exact(original, size, 10)
            if not (
                len(out) == size
                and measure.sha(out) == sample["output_sha256"]
                and out == bz2.decompress(original)
            ):
                raise ValueError("forced pool mismatch")
            del out
            for n in (size - 1, size + 1):
                try:
                    _lent.decompress_exact(original, n, 10)
                except ValueError as exc:
                    if (
                        type(exc) is not ValueError
                        or str(exc) != "decoded size does not match size"
                    ):
                        raise
                else:
                    raise ValueError("wrong length accepted")
        else:
            data = original[:-3]
            if case == "stream-crc":
                data += bytes([original[-3] ^ 1]) + original[-2:]
            for n in (size - 1, size):
                try:
                    _lent.decompress_exact(data, n, 10)
                except mibz2.DecodeError as exc:
                    if str(exc) != sample["error"]:
                        raise
                else:
                    raise ValueError("malformed input accepted")
        measure.emit(dict(corpus=name, case=case, error=sample["error"], verified=True))


if __name__ == "__main__":
    check()
