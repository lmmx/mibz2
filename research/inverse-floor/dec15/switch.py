"""Build legal single-block streams from deterministic binary Euler circuits."""
import bz2, hashlib, random, sys
from pathlib import Path


def word(k, seed):
    """Each directed edge is the integer spelling of a k-bit window."""
    n = 1 << k
    m = n // 2
    rng = random.Random(seed)
    order = [rng.getrandbits(1) for _ in range(m)]
    left = [2] * m
    path = []
    stack = [0]
    while stack:
        u = stack[-1] & (m-1)
        if left[u]:
            left[u] -= 1
            stack.append(2*u + (left[u] ^ order[u]))
        else:
            path.append(stack.pop())
    path = path[::-1][1:]
    i = path.index(1)
    path = path[i:] + path[:i]
    assert sorted(path) == list(range(n))
    L = bytearray(n)
    for x, y in zip(path, path[1:]+path[:1]):
        assert x % m == y//2
        L[y] = x//m
    return bytes(x//m for x in path), L


def unrle(raw):
    out = bytearray()
    run = 0
    prev = None
    for c in raw:
        if run == 4:
            out.extend(bytes([prev])*c)
            run = 0
        else:
            out.append(c)
            run = run+1 if c==prev else 1
            prev = c
    assert run < 4
    return bytes(out)


def crc(data):
    x = 0xffffffff
    for c in data:
        x ^= c << 24
        for _ in range(8):
            x = ((x<<1) & 0xffffffff) ^ (0x04c11db7 if x>>31 else 0)
    return x ^ 0xffffffff


def encode(L, output):
    # MTF and RLE2 coded independently of the parity formula.
    prev = 0
    last_zero = False
    syms = bytearray()
    for c in L:
        assert c != prev or not last_zero
        last_zero = c == prev
        syms.append(0 if last_zero else 2)
        prev = c
    syms.append(3)
    count = (len(syms)+49)//50
    fields = []
    def put(x, n):
        assert x < 1<<n
        fields.append(format(x, f'0{n}b'))
    check = crc(output)
    put(0x314159265359, 48)
    put(check, 32)
    put(0, 1)
    put(1, 24)
    put(0x8000, 16)
    put(0xc000, 16)
    put(2, 3)
    put(count, 15)
    put(0, count)
    for _ in range(2):
        put(2, 5)
        put(0, 4)
    fields.append(''.join(('00','01','10','11')[x] for x in syms))
    put(0x177245385090, 48)
    put(check, 32)
    bits=''.join(fields)
    bits+='0'*(-len(bits)%8)
    return b'BZh9'+int(bits,2).to_bytes(len(bits)//8,'big')


def main(dest):
    dest.mkdir(parents=True,exist_ok=True)
    print('k seed compressed decoded crc decoded_sha256 file_sha256')
    for k in range(3,20):
        for seed in ([13,71,2026] if k<=13 else [2026]):
            raw,L=word(k,seed)
            out=unrle(raw)
            data=encode(L,out)
            assert bz2.decompress(data)==out
            p=dest/f'{k:02}-{seed:04}.bz2'
            p.write_bytes(data)
            p.with_suffix('.out').write_bytes(out)
            print(k,seed,len(data),len(out),format(crc(out),'08x'),hashlib.sha256(out).hexdigest(),hashlib.sha256(data).hexdigest())


if __name__=='__main__':
    main(Path(sys.argv[1]))
