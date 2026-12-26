"""Observe stock paths, stock AA list and stock hit sources before extending the ledger."""
import csv
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
HEAD = ("m bands aa capacity suffix interior tested ge8 lt4 queues chunks j1 qbound "
        "envelope ebound aa_bytes abound j2 j3 searched bands_hit cmp2 cmp3 aa_cuts "
        "aa_hit suffix_hit interior_hit").split()


def diagnose(src, change, append):
    change(src, "src/open.rs",
           "        Some((stats, r.mark, bits))",
           "        count_ordered(self, r, &cursors, bits);\n        Some((stats, r.mark, bits))")
    append(src, "src/open.rs", "ordered.rs")
    path = "src/open/interval_rle.rs"

    def before(needle, obs):
        change(src, path, needle, obs + "\n" + needle)

    before("let mut j2_bounds = ", "let mut costs = [0usize; 10];")
    for num in (2, 3):
        s = "if cmp%d_single_hop(" % num
        p = src / path
        t = p.read_text()
        assert t.count(s) == 2
        p.write_text(t.replace(s, "costs[%d] += 1;\n                    " % (num+2) + s))
    before("// Fast negative certificate:", "costs[0] += 1;")
    before("// Find J(a, 3)", "costs[1] += 1;")
    before("// Intersect aa_bands", "costs[2] += 1;")
    before("let b = aa_bands[bl];", "costs[3] += 1;")
    before("if aa_bands[mid].y_last", "costs[6] += 1;")
    before("// 3. Suffix doublet", "costs[7] = hits.len();")
    before("// 4. Interior bands", "costs[8] = hits.len() - costs[7];")
    before("// 5. Sort & Sound Guard", r'''costs[9] = hits.len() - costs[7] - costs[8];
            for v in costs { print!("\t{v}"); }
            println!();''')


def main(source, output):
    totals = [0]*len(HEAD)
    rows = [list(map(int, line.split())) for line in source.read_text().splitlines()]
    with (HERE/"results/stock.tsv").open() as f:
        expected = [x for x in csv.DictReader(f, delimiter="\t")
                    if int(x["block"]) < 217 and int(x["captured"])]
    assert len(rows) == len(expected) == 117
    with output.open("w") as f:
        print("block", *HEAD, file=f, sep="\t")
        for x, row in zip(expected, rows):
            assert len(row) == len(HEAD), (row, HEAD)
            assert row[:2] == [int(x["m"]), int(x["bands"])]
            print(x["block"], *row, file=f, sep="\t")
            totals = [x+y for x, y in zip(totals, row)]
        print("total", *totals, file=f, sep="\t")
    print(dict(zip(HEAD, totals)))


if __name__ == "__main__":
    main(*map(Path, sys.argv[1:]))
