"""Checks run outside timing. Compare all returned bytes independently."""
import argparse
import hashlib
import subprocess as sp
import tempfile

from geometry import ROOT, TMP
from fixtures import DATA, GUARDS, EXTRA, LEGACY, path, ref, damaged

OLD = ROOT / "target/legacy/target/worker-survival/bins"


def digest(label):
    file, times = ref(label)
    h = hashlib.sha256()
    for _ in range(times):
        with file.open("rb") as f:
            for chunk in iter(lambda: f.read(1 << 20), b""):
                h.update(chunk)
    return h.hexdigest()


def legacy(arms):
    for label in [*damaged(), *LEGACY, "half", "one_mid"]:
        valid = label not in damaged()
        args = list(map(str, ref(label))) if valid else []
        common = None
        for arm in arms:
            exe = OLD / f"gate-{arm}"
            lines = sp.check_output([exe, path(label), *args], text=True).splitlines()
            assert len(lines) == 4 + valid, lines
            for row in lines:
                value = row.split(" ", 1)[1]
                if common is None:
                    common = value
                assert common == value, (label, arm, common, lines)
        print(label, common, digest(label) if valid else "-", sep="\t", flush=True)


def exact(exe, route, name, audit=False):
    file, times = ref(name)
    h = hashlib.sha256()
    error = TMP / f"log-{exe.parent.name}-{route}-{name}"
    # Large verification dumps can otherwise require over 100,000
    # context switches through a small pipe on a CPU-limited VM.
    with error.open("wb") as log, tempfile.TemporaryFile(dir=TMP) as actual:
        sp.run([exe, route, path(name), "dump"], stdout=actual, stderr=log, check=True)
        actual.seek(0)
        n = 0
        for _ in range(times):
            with file.open("rb") as f:
                for chunk in iter(lambda: f.read(1 << 20), b""):
                    data = actual.read(len(chunk))
                    if chunk != data:
                        raise ValueError(f"{exe} {route} {name} mismatch after {n} bytes, see {error}")
                    h.update(data)
                    n += len(data)
        assert not actual.read(1)
    print(exe.parent.name, route, name, n, h.hexdigest(), sep="\t", flush=True)
    if audit:
        lines = [line.split() for line in error.read_text().splitlines()]
        for kind in ["direct", "open", "address", "scalar", "evac", "move", "tape", "copy"]:
            selected = [row for row in lines if row[0] == kind]
            if kind in ("tape", "copy"):
                selected = [row for row in selected if int(row[2]) >= 65536]
            summary = [sum(map(int, column)) for column in list(zip(*selected))[1:]]
            print(exe.parent.name, route, name, kind, len(selected), *summary,
                  sep="\t", flush=True)


def cases(arms):
    baseline = None
    for arm in dict.fromkeys(["S-base", *arms]):
        exe = TMP / arm / "worker"
        data = sp.check_output([exe, "cases", DATA / "cases"])
        if baseline is None:
            baseline = data
        if data != baseline:
            (TMP / f"{arm}-cases").write_bytes(data)
            (TMP / "S-base-cases").write_bytes(baseline)
            raise RuntimeError(f"mismatch for {arm}, see target/wide/*-cases")
        assert len(data.splitlines()) % 4 == 0
        print(arm, "cases", len(data.splitlines()) // 4,
              hashlib.sha256(data).hexdigest(), sep="\t", flush=True)


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("mode", choices=["legacy", "cases", "exact", "audit"])
    p.add_argument("arms", nargs="*")
    p.add_argument("--routes", nargs="+", default=["direct"])
    p.add_argument("--data", nargs="+", default=["train", *GUARDS, *EXTRA])
    args = p.parse_args()
    if args.mode == "legacy":
        legacy(args.arms or ["stock", "wspell"])
    elif args.mode == "cases":
        cases(args.arms)
    else:
        for name in args.data:
            for arm in args.arms:
                for route in args.routes:
                    exact(TMP / arm / "worker", route, name, args.mode == "audit")
