"""Common-front drift and whole/default identity checks for #4027."""
import csv
from pathlib import Path
import sys
import score
from profile import save, sha

P = Path(__file__).resolve().parent


def main(work, path):
    def read(a):
        source = path if a == "P9" else P/"results"/a
        with (source/"arcs.tsv").open() as f:
            return {r["layout"]: r for r in csv.DictReader(f, delimiter="\t") if r["arc"] == "front"}
    before, after = map(read, ["P0","P9"])
    identities = []
    with (path/"score.tsv").open() as f:
        scores = list(csv.reader(f, delimiter="\t"))
        assert all(r[0] != "front" for r in scores)
    lines = []
    for l in "DJ":
        assert before[l]["calls"] == after[l]["calls"]
        lines.append(score.compare(score.addition([before[l]]), score.addition([after[l]]), "front", l))
        for src, ref in (("wiki", "stock"), ("h06", "distinct")):
            data = (work/f"r4027-{l}-{src}.tsv").read_bytes()
            assert data == (P/"results"/(ref+".tsv")).read_bytes()
            identities.append([l,src,sha((work/"bin"/f"r4027-census-{l}").read_bytes()),sha(data),
                    (work/f"r4027-{l}-{src}.path").read_text().strip()])
        for src, size in (("wiki",209700196), ("x4",838800784), ("h06",122400000)):
            result = (work/f"r4027-{l}-{src}.whole").read_text().strip()
            assert result == f"whole: {size} bytes OK, 10 threads", result
            identities.append([l,src,sha((work/"bin"/f"r4027-whole-{l}").read_bytes()),
                               sha((work/f"{src}.raw").read_bytes()),result])
    save(path/"identity.tsv", ["layout","src","binary_sha256","census_or_raw_sha256","check"],identities)
    with (path/"score.tsv").open("a") as f:
        csv.writer(f,delimiter="\t",lineterminator="\n").writerows(lines)


if __name__ == "__main__":
    main(*map(Path,sys.argv[1:]))
