"""Z3. Charge a hot block copy for the REP adjustment as in Z3.md."""
from collections import Counter
import csv
import sys
from pathlib import Path
from profile import LABEL, arcs, save, sha, stages, code
from e7_results import SCORE, SPLITS
import score

HERE = Path(__file__).resolve().parent


def coverage(work,out):
    seen = Counter()
    report = []
    for src, reference in (("wiki","stock"),("h06","distinct")):
        path = HERE/"results"/(reference+".tsv")
        expected = []
        with path.open() as f:
            for raw in csv.DictReader(f,delimiter="\t"):
                r = {k:int(v) for k,v in raw.items()}
                if r["captured"]:
                    split = "distinct" if src=="h06" else "train" if r["block"]<217 else "held"
                    expected.append(f'Z3 {r["strips"]} {r["n"]} {r["m"]}')
                    seen[split] += r["strips"]
        for layout in "DJ":
            root = work/f"z3-{layout}-{src}"
            assert path.read_bytes() == root.with_suffix(".tsv").read_bytes()
            lines = root.with_suffix(".path").read_text().splitlines()
            assert lines[:-1] == expected
            report.append([src, layout, len(expected), sha(path.read_bytes()), lines[-1]])
            print(*report[-1])
    assert seen == dict(train=375526,held=378927,distinct=435712)
    save(out/"paths.tsv",["src","layout","z3","census_sha256","check"],report)


def training(work,out,credit):
    LABEL["nodes"] = "::provisional_nodes"
    LABEL["original"] = "::rank_nodes_from_edges"
    raw,parts,audit,hashes = [],[],[],[]
    for l in "DJ":
        name = f"z3-sim-{l}"
        stem = name+"-wiki-217"
        check = (work/f"{stem}.check").read_text().strip()
        assert check == (work/f"stock-sim-{l}-wiki-217.check").read_text().strip()
        audit += code(work,name,l,builder="provisional_nodes")
        cg = work/f"{stem}.cg"
        names,t = arcs(cg)
        hashes.append([l,sha((work/"bin"/name).read_bytes()),sha(cg.read_bytes()),check])
        raw += [[l,k]+v for k,v in t.items()]
        groups=stages(t,117,{"original":0})
        parts += [[l,k]+v[1:] for k,v in groups.items()]
    save(out/"arcs.tsv",["layout","arc"]+names,raw)
    save(out/"parts.tsv",["layout","stage"]+names[1:],parts)
    save(out/"machine.tsv",["layout","fn","objdump_sha256","lines","ymm","xmm","vpshufb","tzcnt"],audit)
    save(out/"inputs.tsv",["layout","binary_sha256","simulation_sha256","check"],hashes)
    save(out/"score.tsv",SCORE,score.training(out,"DJ",credit))


def main(work, out, mode):
    out.mkdir(exist_ok=True,parents=True)
    credit = dict(zip(SPLITS,[(3-12*.022*4.881)*s for s in (375526,378927,435712)]))
    if mode=="census":
        coverage(work,out)
    elif mode=="training":
        training(work,out,credit["train"])
    elif mode=="workers":
        save(out/"worker_score.tsv",SCORE,score.workers(out,work,"z3","DJ",SPLITS,credit))
    else:
        raise ValueError(mode)


if __name__=="__main__":
    main(Path(sys.argv[1]),Path(sys.argv[2]),sys.argv[3])
