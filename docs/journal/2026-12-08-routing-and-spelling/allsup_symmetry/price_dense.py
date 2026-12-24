#!/usr/bin/env python3
"""Cost of the recreated dense Hamming implementation only."""

import argparse
import csv
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess as sp
from price import here, reference, profile, save, events

original = here / "pair_transport"
steps = [
    "encode",
    "geometry",
    "refine",
    "phase",
    "scan",
    "permutations",
    "repair",
    "wire",
    "read",
    "release",
]


def generate(work):
    code = (original / "pair_transport.cpp").read_text().split("int main(")[0]

    def sub(before, after):
        nonlocal code
        assert code.count(before) == 1
        code = code.replace(before, after)

    sub(
        "Geometry geo(encode_runs(col),stats,mark);",
        """auto runs=encode_runs(col);
    END_PHASE("encode");
    Geometry geo(runs,stats,mark);
    vector<Run>().swap(runs);
    END_PHASE("geometry");""",
    )
    for token, name in [
        ("int chords=0", "refine"),
        ("auto expected=scan", "phase"),
        ("V p(n)", "scan"),
        ("auto bind=", "permutations"),
        ("V next(A.size())", "repair"),
        ("int root=anchor[mark]", "wire"),
    ]:
        sub(token, 'END_PHASE("' + name + '");\n    ' + token)
    sub("out.append(words[j],", "LOG(literal(words[j]));out.append(words[j],")
    sub(
        "int reference_period;check(out==direct(col,mark,reference_period) && period==reference_period);",
        'END_PHASE("read");',
    )
    sub("visits,period,out};", "visits,period,std::move(out)};")
    code += r"""
int main(int argc,char** argv) {
    check(argc==6 && string(argv[4])=="dense");
    string L;
    {
        ifstream f(argv[1],ios::binary);
        L.assign(istreambuf_iterator<char>(f),{});
        L.shrink_to_fit();
    }
    int mark=stoi(argv[2]),depth=stoi(argv[3]);
#ifdef PROFILE
    CALLGRIND_ZERO_STATS;
#else
    size_t base=live;
    peak=base;
#endif
    auto result=repair(L,mark,depth,"wide");
    END_PHASE("release");
    check(result.period==int(L.size()));
#ifndef PROFILE
    size_t extra=peak-base;
    check(literal_bytes==L.size());
    cout<<result.visits<<' '<<ranges<<' '<<external_bytes<<' '<<extra<<' '<<L.capacity()+1<<'\n';
#endif
    ofstream f(argv[5],ios::binary);
    f.write(result.output.data(),result.output.size());
    check(bool(f));
}
"""
    (work / "dense.cpp").write_text((here / "meter.hpp").read_text() + "\n" + code)
    for binary, flags in [("count", []), ("measure", ["-g", "-DPROFILE"])]:
        sp.run(
            ["g++", "-std=c++17", "-O3", *flags, "-I", original, "dense.cpp", "-o", binary],
            cwd=work,
            check=True,
        )


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("columns", type=Path)
    ap.add_argument("work", type=Path)
    ap.add_argument("--read", action="store_true")
    ap.add_argument("--workers", type=int, default=2)
    a = ap.parse_args()
    data, work = a.columns.resolve(), a.work.resolve()
    if not a.read:
        work.mkdir()
        (work / "profiles").mkdir()
        generate(work)
    blocks = json.loads((here / "manifest.json").read_text())["blocks"]
    blocks.sort(key=lambda x: x["provenance"]["large_block_index"])
    for info in blocks:
        raw = (data / info["file"]).read_bytes()
        assert sha256(raw).hexdigest() == info["sha256"]
        (work / Path(info["file"]).with_suffix(".raw")).write_bytes(
            reference(raw, info["primary_index"])
        )
    cases = [(b, d, "dense") for d in (3, 7) for b in blocks]
    if not a.read:
        with ThreadPoolExecutor(a.workers) as pool:
            list(pool.map(profile, [(trial, work, data) for trial in cases]))
    with (here / "reproduction/pair_transport_rerun.csv").open() as f:
        expected = {(r["file"], int(r["depth"])): int(r["visits"]) for r in csv.DictReader(f)}
    rows, detail = [], []
    for info, d, kind in cases:
        n = info["provenance"]["large_block_index"]
        pref = work / "profiles" / f"{n}-{d}-{kind}"
        assert pref.with_suffix(".raw").read_bytes() == (work / f"block-{n}.raw").read_bytes()
        v, x, b, peak, payload = map(int, pref.with_suffix(".txt").read_text().split())
        assert v == expected[info["file"], d]
        row = dict(
            block=n,
            depth=d,
            visits=v,
            external_ranges=x,
            external_word_bytes=b,
            peak_work_bytes=peak,
            input_bytes=payload,
            peak_with_input=peak + payload,
            logical_reads=6 * v + x,
            logical_dependent=6 * v + x - 1,
        )
        phases = {}
        for i, name in enumerate(steps, 1):
            text = Path(str(pref) + f".cg.{i}").read_text()
            assert "desc: Trigger: Client Request: " + name + "\n" in text
            assert "desc: LL cache: 262144 B, 64 B, 4-way associative" in text
            keys = re.search(r"^events: (.+)$", text, re.M)[1].split()
            nums = list(map(int, re.search(r"^totals: (.+)$", text, re.M)[1].split()))
            cost = dict(zip(keys, nums))
            phases[name] = {e: cost[e] for e in events}
            detail.append(dict(block=n, depth=d, phase=name, **phases[name]))
        for key, names in [
            ("encode", steps[:1]),
            ("build", steps[1:-2]),
            ("walk", ["read"]),
            ("release", ["release"]),
        ]:
            for ev in events:
                row[key + "_" + ev] = sum(phases[k][ev] for k in names)
        rows.append(row)
    save(work / "dense_prices.csv", rows)
    save(work / "dense_phases.csv", detail)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Assertions required")
    main()
