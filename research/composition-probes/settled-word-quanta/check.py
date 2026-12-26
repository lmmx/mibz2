"""Exactness and event replay, without any clock calls."""
import argparse
import csv
import subprocess

from lab import FLAGS, HOME, RAW, WIKI, digest, run
from stage import NAMES, compile_arm, prepare, tree

C07 = "4c9a583a46d444cba4863f01dcf06827298c60642269f24091cf87c1aa2a3927"
C07_RAW = "25433ebc9130df4fd74c53a92248940a4a008e944ee844866b8dec39c911e4e3"
X4 = "0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e"


def streams(exe, name, extra=()):
    root = HOME / name
    root.mkdir(exist_ok=True)
    transcripts = []
    def verify(*args):
        data = run(exe, *args, stdout=subprocess.PIPE).stdout.decode()
        print(name, args[0], data.strip(), flush=True)
        transcripts.append(data.rstrip())
    verify("edges")
    for key, raw, repeat, source, expected in (
        ("wikidata", "wikidata", 1, WIKI, RAW),
        ("c07", "c07", 1, C07, C07_RAW),
        *extra,
        ("wikidata-x4", "wikidata", 4, X4, RAW),
    ):
        stream = HOME / (key + ".bz2")
        out = HOME / (raw + ".raw")
        assert digest(stream) == source and digest(out) == expected
        results = root / (key + ".tsv")
        verify("stream", stream, out, results, str(repeat))
        with results.open() as f:
            rows = list(csv.DictReader(f, delimiter="\t"))
        with (HOME / f"trace-{raw}-D/rows.tsv").open() as f:
            ref = list(csv.DictReader(f, delimiter="\t"))
        assert len(rows) == len(ref)*repeat
        for i, row in enumerate(rows):
            turn, j = divmod(i, len(ref))
            want = ref[j]
            for field in ("bytes", "crc", "bit", "end_bit", "start", "open"):
                off = 0
                if field in ("bit", "end_bit"):
                    off = stream.stat().st_size*8//repeat
                elif field == "start":
                    off = out.stat().st_size
                elif field == "open" and int(want[field]):
                    off = 233
                assert int(row[field]) == int(want[field])+turn*off, (key, i, field, row, want)
        transcripts.append(f"{key}: {digest(results)}")
    (root/"exact.txt").write_text("\n".join(transcripts)+"\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--arm", nargs="+", choices=NAMES, default=["J129", "W65", "control"])
    parser.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    parser.add_argument("--portable", action="store_true")
    parser.add_argument("--existing", action="store_true")
    parser.add_argument("--prepared", action="store_true")
    args = parser.parse_args()
    pair = "portable" if args.portable else "aot"
    for arm in args.arm:
        if args.existing or args.prepared:
            src = tree(arm, "verify", args.portable)
        else:
            src = prepare(arm, "verify", args.portable)
        for layout in args.layout:
            name = f"check-{arm}-{pair}-{layout}"
            if not args.existing:
                exe = compile_arm(src, layout, not args.portable, True)
            else:
                exe = src / f"target-{pair}-{layout}/release/sq_driver"
            streams(exe, name)


if __name__ == "__main__":
    main()
