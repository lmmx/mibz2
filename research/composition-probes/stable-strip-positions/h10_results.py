"""Compare actual H10 output, coverage and guest counts with the pinned predictions."""
import csv
from pathlib import Path
import sys

import score
from profile import LABEL, arcs, code, save, sha, stages
from e7_results import SCORE, SPLITS

P = Path(__file__).resolve().parent


def rows(file):
    with file.open() as f:
        return list(csv.DictReader(f, delimiter="\t"))


def coverage(work, out):
    training = {int(d["block"]):d for d in rows(P/"results/P7/counts.tsv") if d["rule"] == "D"}
    keep = "out attempt captured program n m strips spirals strip_cap edge_cap".split()
    names = "strips n m hits removed_rows direct_bytes widest long_chains max_length".split()
    extra = ["stop", "nodes", "steps", "bands", "old_bands", "edits","aa_changed","old_aa","new_aa","aa_rows"]
    blocks = []
    identities = []
    for src, prior in (("wiki","stock"), ("h06","distinct")):
        stock = rows(P/"results"/(prior+".tsv"))
        seen = None
        for l in "DJ":
            stem = work/f"h10aa-{l}-{src}"
            checked = stem.with_suffix(".tsv").read_bytes()
            diagnostics = stem.with_suffix(".path").read_bytes()
            if seen is not None:
                assert seen == (checked, diagnostics)
            seen = checked, diagnostics
            data = rows(stem.with_suffix(".tsv"))
            lines = diagnostics.decode().splitlines()
            paths = iter(lines[:-1])
            identities.append([l,src,sha((work/"bin"/f"h10aa-census-{l}").read_bytes()),sha(checked),
                               sha(diagnostics),lines[-1]])
            capture = 0
            smaller = 0
            for old, d in zip(stock, data, strict=True):
                k = int(old["block"])
                assert int(d["block"]) == k
                assert all(old[t] == d[t] for t in keep), (old, d)
                assert int(d["band_cap"]) <= int(old["band_cap"]), (old,d)
                smaller += int(d["band_cap"] != old["band_cap"])
                if not int(d["captured"]):
                    assert d == old or all(old[t] == d[t] for t in old if t != "band_cap")
                    continue
                capture += 1
                kind, *vals = next(paths).split()
                assert kind == "H10" and len(vals) == len(names), (k,kind,vals)
                fields = dict(zip(names, vals))
                assert all(d[x] == fields[x] for x in ("n","m","strips"))
                kind, stop = next(paths).split()
                assert kind == "SEALED"
                key, changed, old_aa, new_aa, aa_rows = next(paths).split()
                assert key == "COVER"
                kind, m, prev, bands, end, edits = next(paths).split()
                assert (kind,m,prev,bands,end) == ("CHECK",d["m"],old["bands"],d["bands"],d["out"])
                fields.update(stop=stop,nodes=d["nodes"],steps=d["steps"],bands=bands,
                              old_bands=prev,edits=edits,aa_changed=changed,old_aa=old_aa,new_aa=new_aa,aa_rows=aa_rows)
                split = "distinct" if src=="h06" else "train" if k<217 else "held"
                if split == "train":
                    for field, val in fields.items():
                        if field == "stop":
                            r = training[k]
                            assert int(val) == int(r["stop"])-int(r["initial_bytes"])+int(r["direct_bytes"])
                        elif field in training[k]:
                            assert training[k][field] == val, (k,field,training[k][field],val)
                if l=="D":
                    blocks.append([split,k]+[int(fields[x]) for x in names+extra])
            assert next(paths,None) is None
            print(l,src,"checked",capture,"smaller band capacity",smaller,lines[-1])
    save(out/"paths.tsv", ["split","block"]+names+extra, blocks)
    save(out/"identity.tsv", ["layout","src","binary_sha256","census_sha256","diagnostics_sha256","check"], identities)
    for s in SPLITS:
        pool = [b for b in blocks if b[0]==s]
        totals = {k:(max if k in ("widest","max_length") else sum)(b[i] for b in pool)
                  for i,k in enumerate(names+extra,2)}
        print(s,len(pool),totals)


def training(work,out,credit):
    LABEL["nodes"] = "::build_hints"
    LABEL["old"] = LABEL["reduce"]
    LABEL["reduce"] = ">::induced_hints"
    raw,parts,audit,hashes = [],[],[],[]
    for l in "DJ":
        name = f"h10-sim-{l}"
        stem = name+"-wiki-217"
        check = (work/f"{stem}.check").read_text().strip()
        assert check == (work/f"stock-sim-{l}-wiki-217.check").read_text().strip()
        audit += code(work,name,l,builder="build_hints")
        cg = work/f"{stem}.cg"
        names,t = arcs(cg)
        hashes.append([l,sha((work/"bin"/name).read_bytes()),sha(cg.read_bytes()),check])
        raw += [[l,k]+v for k,v in t.items()]
        groups=stages(t,117,{"old":0})
        parts += [[l,k]+v[1:] for k,v in groups.items()]
    save(out/"arcs.tsv",["layout","arc"]+names,raw)
    save(out/"parts.tsv",["layout","stage"]+names[1:],parts)
    save(out/"machine.tsv",["layout","fn","objdump_sha256","lines","ymm","xmm","vpshufb","tzcnt"],audit)
    save(out/"inputs.tsv",["layout","binary_sha256","simulation_sha256","check"],hashes)
    save(out/"score.tsv",SCORE,score.training(out,"DJ",credit))


def main(work, out, mode):
    out.mkdir(exist_ok=True,parents=True)
    if mode=="census":
        coverage(work,out)
        return
    data = rows(out/"paths.tsv")
    credit = {s:(3-12*.022*4.881)*sum(int(r["strips"]) for r in data if r["split"]==s)
              for s in SPLITS}
    if mode=="training":
        training(work,out,credit["train"])
    elif mode=="workers":
        save(out/"worker_score.tsv",SCORE,score.workers(out,work,"h10","DJ",SPLITS,credit))
    else:
        raise ValueError(mode)


if __name__=="__main__":
    main(Path(sys.argv[1]),Path(sys.argv[2]),sys.argv[3])
