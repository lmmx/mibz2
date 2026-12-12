"""Independent direct-rotation, binary-output, rectangle, and passes checks."""

from collections import Counter
from itertools import product
from math import log2
from random import Random

from circuits import base_tours, code, coded_rows, good_count, orbit_labels, repair, switched
from reader import MASK, crc, crc_byte_raw, run


def binary(g):
    xs = bytes([1])*len(g)
    return xs,bytes(h>1 for h in g),bytes(h>2 for h in g if h>1)+bytes(g.count(3))


def binary_oracle(last):
    order = [i for symbol in (0,1) for i,b in enumerate(last) if b==symbol]
    z = last.count(0)
    _,number = orbit_labels(order)
    if number != 1:
        return None
    text = bytearray()
    v = 0
    heights = bytearray(z)
    age = 0
    for _ in last:
        bit = v>=z
        text.append(bit)
        age += bit
        v = order[v]
        if v<z:
            heights[v] = age
            age = 0
    return heights,text


def unary(text):
    return b''.join(bytes([0])+bytes([1])*h for h in text)


def side_segment(side,n):
    v = side[1]
    result = bytearray()
    for _ in side:
        result.extend(code((v%n)//(n//6)))
        v = side[v]
    assert v == side[1]
    return bytes(result)


def checksum_at_minimum(red,blue,k):
    # Each party sends its first length-1 symbols across the one fixed splice.
    length = 6*(k+1)
    def minimum(own,other):
        window = own+other[:length-1]
        return min((window[i:i+length],i) for i in range(len(own)))
    (r,ri),(b,bi) = minimum(red,blue),minimum(blue,red)
    assert r != b
    pieces = (red[ri:],blue,red[:ri]) if r<b else (blue[bi:],red,blue[:bi])
    # Each summary can be made by the owner of that contiguous piece.
    summaries = [(len(chunk),crc(chunk,raw=True)) for chunk in map(unary,pieces)]
    state = MASK
    for length,word in summaries:
        for _ in range(length):
            state = crc_byte_raw(state,0)
        state ^= word
    return state^MASK, b''.join(map(unary,pieces))


def finite(k):
    rng = Random(73+k)
    n = 6**k
    red,blue = base_tours(k)
    m = len(red[1])
    card = [good_count(*side) for side in (red,blue)]
    def settings(side):
        if k<=3:
            valid = [v for v in range(1<<m) if orbit_labels(switched(*side,v))[1]==1]
            assert all(repair(*side,v) in valid for v in range(1<<m))
            return valid
        return sorted({0,repair(*side,rng.getrandbits(m))})
    as_,bs = settings(red),settings(blue)
    if k<=3:
        assert card == [len(as_),len(bs)]
    idx = {}
    first_world = True
    values, firsts, lasts = {},{},{}
    for x,y in product(as_,bs):
        r,b = switched(*red,x),switched(*blue,y)
        rows,joined = coded_rows(r,b,k)
        assert orbit_labels(joined)[1]==1
        g = bytes(h for key,phase,h in rows)
        xs,first,last = binary(g)
        assert len(g)==18*n and len(xs)+len(first)+len(last)==117*n//2
        assert first==firsts.setdefault(x,first) and last==lasts.setdefault(y,last)
        # Directly test the sorted interior cells, including those where red moves.
        for phase in range(1,6):
            group = [h for key,r,h in rows if r==phase]
            if phase==1:
                for i in range(0,len(group),6):
                    assert sorted(group[i:i+6]) == [1,1,1,2,2,2]
            else:
                assert set(group)=={3 if phase in (2,3,4) else 1}
        assert sorted(g)==[key[0] for key,phase,h in rows]
        actual = binary_oracle(xs+first+last)
        assert actual is not None and actual[0]==g
        ordinary,spelling = checksum_at_minimum(side_segment(r,n),side_segment(b,n),k)
        assert spelling == actual[1] and ordinary == crc(actual[1])
        flags = bytes(h>key[0] for key,phase,h in rows)
        values[x,y] = crc(flags)
        if first_world:
            first_world = False
            # First physical row at each product context, computed from actual words.
            for j in range(m):
                v = 3*(n//6)+6*j
                digits = []
                for _ in range(k):
                    digits.append(v%6)
                    v//=6
                idx[b''.join(code(d) for d in reversed(digits))] = j
            positions = {}
            for i,(key,phase,h) in enumerate(rows):
                start = key[:6*k]
                if phase==0 and start in idx:
                    positions.setdefault(idx[start],i)
            starts=[positions[j] for j in range(m)]
            assert all(v-u==18 for u,v in zip(starts,starts[1:]))
            delta = crc(bytes([1,0,1]))^crc(bytes(3))
            coeff = [0]*m
            j = m-1
            for pos in range(len(g)-3,-1,-1):
                if j>=0 and pos==starts[j]:
                    coeff[j]=delta
                    j-=1
                delta=crc_byte_raw(delta,0)
            assert j==-1
            hist = sorted(Counter(g).items())
            answer = crc(flags)
            for passes in (1,2,7):
                assert run(lambda:(iter(xs),iter(first+last)),hist,passes)==answer
    for (x,y),value in values.items():
        diff = value ^ values[x,0] ^ values[0,y] ^ values[0,0]
        for i,w in enumerate(coeff):
            if (x&y)>>i & 1:
                diff ^= w
        assert diff==0
    s = min(sum(w>>q & 1 for w in coeff) for q in range(32))
    exponent = (s+sum(log2(v) for v in card)-2*m)/2
    print(f'k={k}, N={n}, m={m}, binary={117*n//2}, tested={len(values)}, '
          f'good={card[0]} x {card[1]}, min_support={s}, '
          f'discrepancy_exponent={exponent:.3f}')


def all_small():
    trials = passes_used = 0
    for n in range(2,16):
        for word in product(range(2),repeat=n):
            col = bytes(word)
            oracle = binary_oracle(col)
            if oracle is None:
                continue
            g,_ = oracle
            hist = sorted(Counter(g).items())
            if sum(h>0 for h,k in hist)!=3:
                continue
            z=len(g)
            want=crc(int(h>t) for h,t in zip(g,sorted(g)))
            for p in {1,2,3,z,z+2}:
                got=run(lambda:(iter(col[:z]),iter(col[z:])),hist,p)
                assert got==want
                passes_used+=1
            trials+=1
    print(f'packed block reader: {trials} primitive three-height columns through 15 rows, '
          f'{passes_used} pass-budget checks')


if __name__=='__main__':
    all_small()
    for k in range(2,6):
        finite(k)
