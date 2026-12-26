"""Verify a source-level W1 application after #4027. No guest run or clock."""
from pathlib import Path
import sys
from profile import save, sha

HERE = Path(__file__).resolve().parent


def main(work,out):
    rows = []
    for l in "DJ":
        for mode in ["census","whole"]:
            original = work/"src"/f"r4027-{mode}-{l}"/"src"
            candidate = work/"src"/f"w14027-{mode}-{l}"/"src"
            def files(root):
                return {str(f.relative_to(root)):sha(f.read_bytes()) for f in root.rglob("*") if f.is_file()}
            x,y = files(original),files(candidate)
            changed = ["open.rs", "open/interval_rle.rs","open/out_tail_tour/program.rs"]
            assert x.keys() == y.keys()
            assert sorted(k for k in x if x[k]!=y[k])==changed
            digest = sha((work/"bin"/f"w14027-{mode}-{l}").read_bytes())
            for s in (["wiki","h06"] if mode=="census" else ["wiki","x4","h06"]):
                a,b = [work/f"{arm}-{l}-{s}" for arm in ("r4027","w14027")]
                ext = ".path" if mode=="census" else ".whole"
                expected = a.with_suffix(ext).read_text()
                assert expected == b.with_suffix(ext).read_text()
                if mode=="census":
                    assert a.with_suffix(".tsv").read_bytes() == b.with_suffix(".tsv").read_bytes()
                rows.append([l,mode,s,digest,expected.strip(),*[y[k] for k in changed]])
    save(out/"forward.tsv", ["layout","mode","src","binary_sha256","check",*changed],rows)


if __name__ == "__main__":
    main(*map(Path,sys.argv[1:]))
