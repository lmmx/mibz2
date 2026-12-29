"""Every real block as a standalone bzip2 file. Check block CRCs and the concatenated plaintext pin."""
import bz2, hashlib, sys
from pathlib import Path
here = Path(__file__).resolve().parent
sys.path.insert(0, str(here.parent / "compressed-front-end/fused/results/review/memory"))
sys.dont_write_bytecode=True
from bz import BM, EM, bits, stream

w = Path(sys.argv[1])
out = w / 'singles'
out.mkdir(exist_ok=True)
print('file\tbit\tlevel\trows\tcompressed\tdecoded\tsha256\tdecoded_sha256')
for s, src in [('wikidata','corpora/wikidata.bz2'), ('h06','target/cfe-join/in/h06.bz2')]:
    pin = next(row.split() for row in (w/'results/corpora.txt').read_text().splitlines() if row.startswith(s+' '))
    d = Path(src).read_bytes()
    assert hashlib.sha256(d).hexdigest()==pin[2]
    rows=[list(map(int,row.split())) for row in (w/f'results/{s}.blocks').read_text().splitlines()]
    plain=hashlib.sha256()
    for (i,level,start,_,_,n,_), stop in zip(rows, [r[2] for r in rows[1:]]+[8*len(d)], strict=True):
        b = bits(d[start//8:(stop+7)//8])[start%8:][:stop-start]
        assert b.startswith(f'{BM:048b}')
        # The last block of each source stream ends before its footer.
        footer=b.rfind(f'{EM:048b}')
        if footer>=0:
            assert 80<=len(b)-footer<=119, (s,i,footer,len(b))
            b=b[:footer]
        one=stream([b],level)
        raw=bz2.decompress(one)
        plain.update(raw)
        name=f'{s}-{i:03}.bz2'
        (out/name).write_bytes(one)
        print(name,start,level,n,len(one),len(raw),hashlib.sha256(one).hexdigest(),hashlib.sha256(raw).hexdigest(),sep='\t')
    assert plain.hexdigest()==pin[4]
