"""Sum inclusive arcs at explicit procedure boundaries. Reconcile the whole interval."""
import argparse
import csv
import hashlib
from pathlib import Path
import re

# One row per entry into the actual path. Disentangle nesting after reading.
LABEL = {
    "worker": "contiguous::Decoder>::plan",
    "emit": "contiguous::Buffer>::finish",
    "front": "ranks::try_front",
    "middle": ">::try_program_ranks",
    "construct": ">::construct_ranks",
    "reduce": ">::induced_out_scratch_flat_with::<mibz2::open::endpoint::Narrow>",
    "nodes": "::rank_nodes_from_edges",
    "eliminate": ">::eliminate_narrow_bm8_avx2",
    "bottom": ">::assign_bottom",
    "wire": "::wire_fwd_edges::<1008, 1024>",
    "wire-aa": "::wire_fwd_edges_aa::<1008, 1024>",
    "capture": "Program>::capture",
    "edit": "interval_rle::edited_length",
    "chase": "Program>::record",
}


def arcs(file):
    data = file.read_text().splitlines()
    for k, size in [("D1", 32768), ("I1", 32768), ("LL", 262144)]:
        assert f"desc: {k} cache: {size} B, 64 B, 8-way associative" in data
    names = next(line for line in data if line.startswith("events: ")).split()[1:]
    assert names == "Ir Dr Dw I1mr D1mr D1mw ILmr DLmr DLmw Bc Bcm Bi Bim".split()
    totals = {k: [0] * (len(names) + 1) for k in LABEL}
    found = {}
    for i, line in enumerate(data):
        if not line.startswith("cfn=") or "mibz2::" not in line:
            continue
        for k, suffix in LABEL.items():
            if line.endswith(suffix):
                assert found.setdefault(k, line) == line
                assert data[i + 1].startswith("calls=")
                row = [int(data[i + 1].split()[0][6:])] + list(map(int, data[i + 2].split()[2:]))
                for j, v in enumerate(row):
                    totals[k][j] += v
    return ["calls"] + names, totals


def subtract(source, *children):
    return [v - sum(subs) for v, *subs in zip(source, *children)]


def stages(raw, blocks, calls=None):
    for k in LABEL:
        if k not in ("worker", "emit", "front"):
            want = (calls or {}).get(k, blocks)
            assert raw[k][0] == want, (k, raw[k][0], want)
    out = {
        "coordinates": subtract(raw["construct"], raw["reduce"], raw["wire"]),
        "nodes": raw["nodes"],
        "eliminate": raw["eliminate"],
        "bottom": raw["bottom"],
        "seal": subtract(raw["reduce"], raw["nodes"], raw["eliminate"], raw["bottom"]),
        "wire": raw["wire"],
        "edit": raw["edit"],
        "chase": raw["chase"],
        "other": subtract(raw["middle"], raw["construct"], raw["edit"], raw["chase"]),
    }
    for name, values in out.items():
        assert min(values[1:]) >= 0, (name, values)
    assert [sum(col) for col in zip(*out.values())][1:] == raw["middle"][1:]
    return out


def sha(data):
    return hashlib.sha256(data).hexdigest()


def code(work, name, label, plain=False, builder="rank_nodes_from_edges"):
    text = (work / (name + ".asm")).read_text()
    groups = re.split(r"\n(?=[0-9a-f]{16} <)", text)
    hot = []
    wire = ("wire_fwd_edges_plain_avx2::<1008, 1024>" if plain else
            "wire_fwd_edges_aa::<1008, 1024>")
    for fn, keys in {
        "ranks::front": ["%ymm", "vpshufb", "tzcnt"],
        "eliminate_narrow_bm8_avx2": ["%ymm"],
        wire: ["%ymm"] if plain else ["%xmm"],
        builder: [],
        "run_out_u16_const_bits::<17, 12>": [],
        "run_out_u16_const_bits::<18, 12>": [],
    }.items():
        found = [s for s in groups if s.partition("\n")[0].endswith("::" + fn + ">:")]
        assert len(found) == 1, fn
        s = found[0]
        assert all(k in s for k in keys), fn
        hot.append([label, fn, sha(s.encode()), len(s.splitlines()) - 1, s.count("%ymm"),
                    s.count("%xmm"), s.count("vpshufb"), s.count("tzcnt")])
    return hot


def save(path, header, rows):
    with path.open("x") as f:
        w = csv.writer(f, delimiter="\t", lineterminator="\n")
        w.writerow(header)
        w.writerows(rows)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("work", type=Path)
    p.add_argument("arm")
    p.add_argument("end", type=int)
    p.add_argument("captures", type=int)
    p.add_argument("out", type=Path)
    p.add_argument("--input", default="wiki")
    p.add_argument("--layouts", default="DJ")
    a = p.parse_args()
    raw, parts, audit, hashes = [], [], [], []
    local = a.arm in ("l14", "l17", "l2", "f01", "f03", "x72", "c71", "h81", "k84", "v91", "v92")
    plain = local or a.arm in ("w1", "q3", "b4", "s10")
    if plain:
        LABEL["capture"] += "::<true>"
        LABEL["edit"] += "::<true>"
        del LABEL["wire-aa"]
        LABEL["wire-plain"] = "::wire_fwd_edges_plain_avx2::<1008, 1024>"
    builder = "rank_nodes_from_edges"
    if local:
        LABEL["original"] = LABEL["nodes"]
        builder = "position_nodes" if a.arm in ("f01","f03","x72","c71","h81","k84","v91","v92") else "local_nodes"
        LABEL["nodes"] = "::" + builder
    if a.arm == "b4":
        builder += "::<false>"
        LABEL["nodes"] = "::" + builder
    for layout in a.layouts:
        name = f"{a.arm}-sim-{layout}"
        stem = f"{name}-{a.input}-{a.end}"
        check = (a.work / f"{stem}.check").read_text()
        assert f"{a.end} blocks, " in check, check
        audit += code(a.work, name, layout, plain=plain, builder=builder)
        cg = a.work / f"{stem}.cg"
        names, totals = arcs(cg)
        hashes.append([layout, sha((a.work / "bin" / name).read_bytes()),
                       sha(cg.read_bytes()), check.strip()])
        raw += [[layout, k] + v for k, v in totals.items()]
        stage = stages(totals, a.captures, {"original":0} if local else None)
        parts += [[layout, k] + v[1:] for k, v in stage.items()]
    a.out.mkdir(parents=True, exist_ok=True)
    save(a.out / "arcs.tsv", ["layout", "arc"] + names, raw)
    save(a.out / "parts.tsv", ["layout", "stage"] + names[1:], parts)
    save(a.out / "machine.tsv", ["layout", "fn", "objdump_sha256", "lines",
                                "ymm", "xmm", "vpshufb", "tzcnt"], audit)
    save(a.out / "inputs.tsv", ["layout", "binary_sha256", "simulation_sha256", "check"], hashes)


if __name__ == "__main__":
    main()
