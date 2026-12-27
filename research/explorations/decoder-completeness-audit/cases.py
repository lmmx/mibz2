"""Small independent bzip2 fixture writer. Only equal-length canonical codes."""
import bz2
import itertools
import subprocess
import sys

def psi(L):
    return sorted(range(len(L)), key=L.__getitem__)

def walk(L, o):
    p = psi(L)
    out = bytearray()
    for _ in L:
        o = p[o]
        out.append(L[o])
    return bytes(out)

def crc(s):
    r = 0xffffffff
    for x in s:
        r ^= x << 24
        for _ in range(8):
            r = ((r << 1) & 0xffffffff) ^ (0x04c11db7 if r >> 31 else 0)
    return r ^ 0xffffffff

def bits(x,n):
    assert 0 <= x < 1<<n
    return f'{x:0{n}b}'

def pack(s):
    return int(s+'0'*(-len(s)%8),2).to_bytes((len(s)+7)//8,'big')

def block(L,o,plain,random=False,check=None,alphabet=None):
    alphabet = alphabet or sorted(set(L))
    a = alphabet.copy()
    codes = []
    run = 0
    for x in [*L,None]:
        if x == a[0]:
            run += 1
            continue
        while run:
            run -= 1
            codes.append(run%2)
            run //= 2
        if x is not None:
            j = a.index(x)
            codes.append(j+1)
            a.insert(0,a.pop(j))
    codes.append(len(a)+1)
    width = (len(a)+1).bit_length()
    used = [''.join(str(int(i in a)) for i in range(k,k+16)) for k in range(0,256,16)]
    flags = ''.join(str(int('1' in s)) for s in used)
    mapping = flags + ''.join(s for s in used if '1' in s)
    count = (len(codes)+49)//50
    check = crc(plain) if check is None else check
    return (bits(0x314159265359,48)+bits(check,32)+bits(int(random),1)+bits(o,24)+mapping+
            bits(2,3)+bits(count,15)+'0'*count+(bits(width,5)+'0'*(len(a)+2))*2+
            ''.join(bits(c,width) for c in codes)), check

def stream(*blocks, footer=None):
    value = 0
    s = bits(0x425a6831,32)
    for body,c in blocks:
        s += body
        value = ((value<<1)&0xffffffff) ^ (value>>31) ^ c
    return pack(s+bits(0x177245385090,48)+bits(value if footer is None else footer,32))

def nested():
    # A complete CRC-valid one-letter block lives *inside* outer Huffman data.
    inner = block(b'A',0,b'A')[0]
    alphabet = list(range(254))
    for pad in range(8):
        body = '1'*pad+inner
        body += '0'*(-len(body)%8)
        codes = list(pack(body))
        if 255 in codes:
            continue
        a = alphabet.copy()
        L = bytearray()
        weight = 1
        for code in codes:
            if code < 2:
                L.extend([a[0]]*((code+1)*weight))
                weight *= 2
            else:
                weight = 1
                a.insert(0,a.pop(code-1))
                L.append(a[0])
        for o in range(len(L)):
            plain = walk(L,o)
            if any(len(list(g)) >= 4 for _,g in itertools.groupby(plain)):
                continue
            outer = block(L,o,plain,alphabet=alphabet)
            at = 32+len(outer[0])-8-len(body)+pad
            data = stream(outer)
            assert bits(int.from_bytes(data,'big'),8*len(data))[at:at+len(inner)]==inner
            return data,at,at+len(inner),plain
    raise AssertionError('no embedding')

def encoded(t):
    rots = sorted(t[i:]+t[:i] for i in range(len(t)))
    return stream(block(bytes(r[-1] for r in rots),rots.index(t),t))

def fixtures():
    A = block(b'A',0,b'A')
    B = block(b'B',0,b'B')
    yield 'empty',stream()
    yield 'single',stream(A)
    yield 'periodic-tie',stream(block(b'AA',1,b'AA'))
    yield 'periodic',stream(block(b'BBAA',1,b'ABAB'))
    yield 'nonimage',stream(block(b'AB',0,b'AA'))
    yield 'miss',stream(block(b'AB',1,b'BB'))
    yield 'partial-cycle',stream(block(b'ABA',1,b'ABA'))
    yield 'four-eof',stream(block(b'AAAA',0,b'AAAA'))
    yield 'four-wrap',stream(block(b'AAAA',0,b'A'*69))
    for k in [0,65,255]:
        t = b'A'*4+bytes([k])
        rots = sorted(t[i:]+t[:i] for i in range(len(t)))
        yield 'count-'+str(k),stream(block(bytes(r[-1] for r in rots),rots.index(t),b'A'*(4+k)))
    yield 'random-flag',stream(block(b'A',0,b'A',True))
    yield 'bad-orig',stream(block(b'A',1,b'A'))
    yield 'bad-block',stream(block(b'A',0,b'A',check=crc(b'B')))
    yield 'bad-footer',stream(A,footer=0)
    yield 'two',stream(A,B)
    yield 'swapped-fold',stream(A,B,footer=(((crc(b'B')<<1)&0xffffffff) ^ (crc(b'B')>>31) ^ crc(b'A')))
    yield 'concat',stream(A)+stream(B)
    yield 'truncated',stream(A)[:-1]
    yield 'junk',stream(A)+b'x'
    yield "nested",nested()[0]
    yield "crc-left",encoded(b"ABCDE")
    yield "crc-right",encoded(bytes(x^y for x,y in zip(b"ABCDE",bytes.fromhex("0104c11db7"))))

def rust(exe, mode, data):
    r = subprocess.run([exe,mode],input=data,capture_output=True,timeout=20)
    assert r.returncode in (0,1), r.stderr
    return r.stdout if not r.returncode else r.stderr.decode().strip()

def lib(data):
    try:
        return bz2.decompress(data)
    except (OSError,EOFError,ValueError) as e:
        return type(e).__name__

def label(x):
    if isinstance(x,bytes):
        return f'{len(x)}:{x[:8].hex()}:{crc(x):08x}'
    return x

if __name__=='__main__':
    print('case\tsize\tpython-bz2\tserial\tparallel2')
    for name,data in fixtures():
        outputs = [lib(data)] + [rust(sys.argv[1],mode,data) for mode in ('serial','parallel')]
        print(name,len(data),*map(label,outputs),sep='\t')
    data,start,end,plain = nested()
    assert subprocess.check_output([sys.argv[1],"range",str(start),str(end)],input=data)==b'A'
    assert lib(data)==plain
    print(f"nested block [{start},{end}) -> A")
