"""Make exact independent differential fixtures. Paths never enter the decoder."""
import bz2
from hashlib import sha256
import json
from pathlib import Path
import sys

root=Path(__file__).resolve().parents[3]
dest=Path(sys.argv[1])
whole=(dest/"wiki.bz2").read_bytes()
spec=json.loads((root/"bench/wikidata.json").read_text())
assert sha256(whole).hexdigest()==spec["corpus_sha256"]
w00=whole[:spec["windows"][0]["stream_bytes"]]
raw=bz2.decompress(w00)
assert len(raw)>0
(dest/"tiny.bz2").write_bytes(w00)
(dest/"tiny.raw").write_bytes(raw)

# Many rotations tie. Also include literal streams, concatenation, more than
# one compressor block, long RLE1 runs and quartets around 32 and 8192.
pieces=[b"ab"*220000,b"abc"*140000,bytes(range(17))*17333,b"Z"*4250000,
        b"short",b"\0\0\0\0"*193, b"1234567"*180000]
for offset in range(-5,5):
    head=(b"abcde"*1640)[:8192+offset]
    s=head+b"Z"*4+b"Q"*85+b"\0"*255+b"\x01"*5+b"\x04"*8+b"f"*106+b"00123456789"
    pieces.append(s*14)
pieces += [(b"\x00"*4+b"\x01"*5+b"\xff"*255+b"\x06"*10)*8500]
stream=b"".join(bz2.compress(x,compresslevel=9) for x in pieces)
expected=b"".join(pieces)
assert bz2.decompress(stream)==expected
(dest/"seams.raw").write_bytes(expected)
(dest/"seams.bz2").write_bytes(stream)
for name in ("tiny.bz2","tiny.raw","seams.bz2","seams.raw"):
    content=(dest/name).read_bytes()
    print(name,len(content),sha256(content).hexdigest())
