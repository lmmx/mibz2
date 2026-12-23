"""Generate exact symbolic fixtures. Inputs contain no column or decoded output."""
from pathlib import Path
import hashlib
import struct
import subprocess
import sys

root = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(root / "research/explorations/ground-up-decoder"))
import bz

path = Path(sys.argv[1])
path.mkdir(exist_ok=True)


def write(name, tokens, used, orig, n, crc):
    data = (struct.pack("<IIII", len(used), orig, n, crc) + bytes(used)
            + struct.pack(f"<{len(tokens)}H", *tokens))
    (path / name).write_bytes(data)
    print(name, hashlib.sha256(data).hexdigest(), n, len(tokens), hex(crc))


def synthetic(n, a, b):
    L = bytearray(n)
    for x in range(n):
        d, y = divmod(a * x + b, n)
        L[y] = d
    # Compute MTF independently from the full column. No adjacent repeats.
    seq = list(range(a))
    tokens = []
    for i, c in enumerate(L):
        r = seq.index(c)
        assert i == 0 or r > 0
        tokens.append(r + 1 if r else 0)
        seq.insert(0, seq.pop(r))
    plain, psi = bz.inv_bwt(bz.np.frombuffer(bytes(L), dtype=bz.np.uint8), 0)
    x = 0
    for i in range(n):
        x = psi[x]
        assert x or i == n - 1
    write(f"a{a}", tokens, range(a), 0, n, bz.crc32_bz(bz.rle1_expand(bytes(plain))))


def real(name, source):
    for pos in bz.find_blocks(source)[:-1]:
        block = bz.decode_block(source, pos)
        L = block["L"]
        if len(L) < 800_000:
            continue
        plain, _ = bz.inv_bwt(L, block["orig"])
        assert bz.crc32_bz(bz.rle1_expand(bytes(plain))) == block["crc"]
        print(name, 'bit', pos, 'runs', 1 + int((L[1:] != L[:-1]).sum()))
        return write(name, block["tokens"], block["used"], block["orig"], len(L), block["crc"])
    raise ValueError(name)


for w in ["w00", "w11"]:
    data = subprocess.check_output(["git", "show",
        f"21f17ee6f953542e4b5af5fb3642739f47c90245:windows/wikidata-20261019/{w}.bin"])
    real(w, data)
real("text", (root / "research/composition-probes/zero-memset-u9u10-i9/corpora/text.bz2").read_bytes())
synthetic(531441, 4, 1)
synthetic(390625, 6, 1)
