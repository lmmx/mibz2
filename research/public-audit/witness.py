"""Separate oracle. No imports from the film, Lean or Rust implementation."""
import bz2, io, itertools, pathlib, re, tempfile, os, sys
import mibz2
from importlib.metadata import version
assert version('mibz2') == '0.5.39'
print(sys.version.split()[0], version('mibz2'))
root = pathlib.Path(__file__).resolve().parents[2]
def witness(text, threshold, show=False):
    rows = sorted(text[i:]+text[:i] for i in range(len(text)))
    p = rows.index(text)
    L = bytes(x[-1] for x in rows)
    F = bytes(sorted(L))
    psi = sorted(range(len(L)), key=L.__getitem__)
    lf = [F.index(x)+L[:i].count(x) for i,x in enumerate(L)]
    assert all(lf[j]==i for i,j in enumerate(psi))
    retained = {p}
    j = 0
    for _,g in itertools.groupby(L):
        w = len(list(g))
        if w < threshold: retained.update(range(j,j+w))
        j += w
    if show: print('L', L, 'primary',p,'thick from',threshold,'retain',sorted(retained))
    full = b''
    r = p
    hops = 0
    while len(full)<len(text):
        x = r
        word = b''
        path = []
        while True:
            path.append(r)
            word += F[r:r+1]
            r = psi[r]
            if r in retained: break
        y = r
        rev = b''
        for _ in word:
            rev += L[y:y+1]
            y = lf[y]
        assert y == x and word == rev[::-1]
        if show and threshold==3: print(path,'->',r,word)
        full += word
        hops += 1
    assert full == text
    return hops
mini = b'a banana, a banana, a banana!!!!\x02'
assert witness(mini,3,True)==6 and witness(mini,17,True)==33
assert witness(b'aaaa',3,True)==4
for n in range(1,10):
    for seq in itertools.product(b'ab', repeat=n):
        for t in (2,3,17): witness(bytes(seq),t)
print('1022 binary words x 3 cutoffs OK')
raw = mini[:-1]+b'!!'
enc = bz2.compress(raw)
assert mibz2.decompress(enc)==raw
for threads in [0,1,2,4]:
    for orig in [b'',raw,b'ab'*150000,bytes(range(256))*4000,b'x'*4200000]:
        c = bz2.compress(orig,1)+enc
        assert mibz2.decompress(c,threads)==bz2.decompress(c)==orig+raw
        with mibz2.open(io.BytesIO(c),threads=threads) as f:
            assert f.read(0)==b'' and not f.raw.verified
            assert f.read()==orig+raw and f.raw.verified
print('20 concatenated wheel cases incl empty stream, multi-block, periodic, handover OK')
bad = bytearray(enc)
bad[10] ^= 1
bits = ''.join(f'{x:08b}' for x in enc)
end = bits.rindex(f'{0x177245385090:048b}')+48
crc = bytearray(enc)
crc[end//8] ^= 128 >> (end%8)
for label,c in [('empty',b''),('garbage',b'abcde'),('block',bytes(bad)),('stream',bytes(crc)),('tail',enc+b'junk')]:
    for th in [1,4]:
        try: mibz2.decompress(c,th)
        except mibz2.DecodeError as e: print(label, th,str(e))
        else: raise AssertionError(label)
        with mibz2.open(io.BytesIO(c),threads=th) as f:
            prefix = bytearray()
            try:
                while (b:=f.read(1)): prefix+=b
            except mibz2.DecodeError: pass
            else: raise AssertionError(label)
            assert not f.raw.verified
            print('delivered',len(prefix))
            assert prefix==(raw if label in ('stream','tail') else b'')
with tempfile.TemporaryDirectory() as d:
    os.chdir(d)
    pathlib.Path('file.bz2').write_bytes(enc)
    body = re.search(r'```python\n(.*?)```',(root/'README.md').read_text(),re.S)[1]
    try: exec(body,{})
    except NameError as e: print('README original',e)
    else: print('README runnable')
