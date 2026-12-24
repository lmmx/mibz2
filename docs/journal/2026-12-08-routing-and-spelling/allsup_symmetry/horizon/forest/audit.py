"""T122. Recompile forest and closed_open with per-block counters. No source writes."""

from pathlib import Path
from tempfile import TemporaryDirectory
from subprocess import run, PIPE
import csv, hashlib, io, os, sys

journal = Path("docs/journal/2026-12-08-routing-and-spelling")
leap = journal / "allsup_symmetry/leap"
forest = leap / "forest"
grammar = journal / "bwt_surface_and_output_cuts/grammar"
windows, closed = map(Path, sys.argv[1:])
inputs = []
for line in (leap / "windows.sha256").read_text().splitlines():
    digest, name = line.split()
    inputs.append(windows / name)
    assert hashlib.sha256(inputs[-1].read_bytes()).hexdigest() == digest


def build(name, source, edits):
    for anchor, change in edits:
        assert source.count(anchor) == 1, anchor
        source = source.replace(anchor, anchor + change)
    run(
        [
            os.environ.get("CXX", "g++"),
            "-std=c++17",
            "-O3",
            "-I",
            grammar,
            "-I",
            forest,
            "-x",
            "c++",
            "-",
            "-o",
            name,
        ],
        input=source.encode(),
        check=True,
    )

    def replay(*args):
        result = run([name, *args, *inputs], stdout=PIPE, stderr=PIPE, check=True)
        return result.stdout, [list(map(int, line.split())) for line in result.stderr.splitlines()]

    return replay


with TemporaryDirectory() as tmp:
    f = build(
        Path(tmp) / "forest",
        (forest / "forest.cpp").read_text(),
        [
            ("After after(sep);", "int inner=0;"),
            ("int i=locate(x);", "inner += depth>1 && !jump.at(i).terminal;"),
            ("dfs(dfs,first,last,0,0,1);", 'cerr<<block<<" "<<sep<<" "<<inner<<endl;'),
        ],
    )
    o = build(
        Path(tmp) / "closed",
        closed.read_text(),
        [
            ("++blocks;", "long long before=g_steps; auto keep=retained;"),
            (
                "joins += r.size() - 257;",
                'std::cerr<<(blocks-1)<<" "<<c.crc<<" "<<c.n<<" "<<c.runs.size()<<" "<<(g_steps-before)<<" "<<(retained-keep)<<std::endl;',
            ),
        ],
    )
    ref = {}
    for limit, totals in [
        (8, (4373604, 20390399)),
        (16, (2668970, 26567581)),
        (0, (27439989, 233)),
    ]:
        stdout, refs = o(str(limit))
        assert len(refs) == 233 and tuple(map(sum, list(zip(*refs))[4:])) == totals
        ref[limit] = refs
        print(stdout.decode().strip(), file=sys.stderr)
    stdout, trace = f()
    assert stdout == (forest / "forest.csv").read_bytes()
    saved = list(csv.DictReader(io.StringIO(stdout.decode())))
    assert len(saved) == len(trace) == 466

writer = csv.writer(sys.stdout, lineterminator="\n")
writer.writerow(
    "block crc sep n runs steps8 visits8 steps16 visits16 steps0 grow_pieces route_segments secondary translated_starts first_terminal first_interior edges_read reader_links lower_by_subtraction lower_counted maxgrow maxroute".split()
)
for src, (block, sep, inner) in zip(saved, trace):
    d = {k: int(v) for k, v in src.items()}
    assert block == d["block"] and sep == d["sep"]
    key = ref[8][block][:4]
    assert key == ref[16][block][:4] == ref[0][block][:4]
    assert key[:3] == [block, d["crc"], d["n"]]
    starts = d["lookups"] - 1
    assert starts == d["steps"] - d["terminals"]
    assert 0 <= starts - inner <= d["terminals"]
    reader = d["m"] - 2
    assert reader >= 0
    writer.writerow(
        [
            block,
            d["crc"],
            sep,
            d["n"],
            key[3],
            *ref[8][block][4:],
            *ref[16][block][4:],
            ref[0][block][4],
            d["r"],
            d["steps"],
            d["steps"] - d["lookups"],
            starts,
            starts - inner,
            inner,
            d["m"] - 1,
            reader,
            reader + max(0, starts - d["terminals"]),
            reader + inner,
            d["maxjump"],
            d["maxdepth"],
        ]
    )
