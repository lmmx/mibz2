"""Compare each compact record, output byte and error, before timing."""

import csv
import hashlib
import json
import subprocess
import sys
import tempfile
from pathlib import Path

from build import WORK
from fixtures import malformed, synthetic

DATA = Path("target/fixtures")
EXPECTED = {
    "wikidata": (
        "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915",
        "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf",
        209700196,
    ),
    "wikidata_x4": (
        "0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e",
        "02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf",
        838800784,
    ),
}
GUARDS = ["text", "random", "records", "runs", "pattern", "onebyte"]


def exe(arm: str) -> Path:
    return WORK / arm / "probe"


def compare(arm: str, op: str, path: Path) -> tuple[list[int], str]:
    # Serialize the stock process. The second process compares byte for byte
    # without retaining both x4 results in memory.
    with tempfile.TemporaryFile(dir=WORK) as reference:
        meta = subprocess.run(
            [exe("stock"), op, path], check=True, stdout=reference, stderr=subprocess.PIPE
        ).stderr
        reference.seek(0)
        digest = hashlib.sha256()
        with subprocess.Popen(
            [exe(arm), op, path], stdout=subprocess.PIPE, stderr=subprocess.PIPE
        ) as candidate:
            assert candidate.stdout is not None and candidate.stderr is not None
            for piece in iter(lambda: candidate.stdout.read(1 << 20), b""):
                assert reference.read(len(piece)) == piece, (op, path, reference.tell())
                digest.update(piece)
            notes = candidate.stderr.read()
            assert candidate.wait() == 0 and notes == meta and not reference.read(1), (op, path, notes, meta)
    return list(map(int, meta.split(b","))), digest.hexdigest()


def main(arm: str) -> None:
    assert __debug__ and arm != "stock"
    cases = [*EXPECTED, *GUARDS]
    validated = {}
    for flag, name in [(False, "short256"), (True, "long256")]:
        wire, plain, _ = synthetic(flag)
        (DATA / f"{name}.bz2").write_bytes(wire)
        EXPECTED[name] = (hashlib.sha256(wire).hexdigest(), hashlib.sha256(plain).hexdigest(), len(plain))
        cases.append(name)
    write = csv.writer(sys.stdout, lineterminator="\n")
    write.writerow(["fixture", "input_sha256", "blocks", "symbols", "compact_sha256", "direct_capacity", "workers", "output_size", "output_capacity", "sum64", "output_sha256"])
    for name in cases:
        path = DATA / f"{name}.bz2"
        with path.open("rb") as f:
            source = hashlib.file_digest(f, "sha256").hexdigest()
        walk, compact = compare(arm, "compact", path)
        delivered, output = compare(arm, "emit", path)
        if name in EXPECTED:
            assert EXPECTED[name] == (source, output, delivered[2]), (name, source, output, delivered)
        if name in ("wikidata", "wikidata_x4"):
            assert delivered[1] == 10
        validated[name] = [source, walk, delivered]
        write.writerow([name, source, *walk, compact, *delivered, output])
        sys.stdout.flush()
    # Compare the entire public error, including bit, block and both CRCs.
    with (WORK / f"errors-{arm}.csv").open("w") as f:
        errors = csv.writer(f, lineterminator="\n")
        errors.writerow(["case", "public_result"])
        for name, buf in malformed().items():
            path = WORK / "bad.bz2"
            path.write_bytes(buf)
            results = [subprocess.check_output([exe(a), "bad", path]).decode().strip() for a in ("stock", arm)]
            assert results[0] == results[1] and "Internal(" not in results[0], (name, results)
            if not name.startswith("symbol_mutation_"):
                assert results[0].startswith("Error {"), (name, results)
            errors.writerow([name, results[0]])
    hashes = {a: hashlib.sha256(exe(a).read_bytes()).hexdigest() for a in ("stock", arm)}
    (WORK / f"verified-{arm}.json").write_text(
        json.dumps({"executables": hashes, "datasets": validated}, indent=2) + "\n"
    )


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("enable Python assertions")
    main(sys.argv[1])
