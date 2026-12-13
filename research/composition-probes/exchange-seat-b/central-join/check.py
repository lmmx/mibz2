"""Physical CRC checks, independent split-list reconstruction and advice-size receipts."""

from itertools import product
from random import Random
from local import Local, SEAT, linear_word, original
from join import Coefficients, Online, mul, scalar
from residual import LocalPolynomial
from family import Family, crc, inverse


def from_words(b, words):
    """Literal root-to-leaf ranks. This oracle can afford the full data."""
    perm = []
    for y in range(1 << b):
        a,t = 0,y
        for r in range(b):
            bits = words[r,a]
            bit = bits[t]
            t = sum(z == bit for z in bits[:t])
            a |= bit << r
        perm.append(a)
    assert len(set(perm)) == 1 << b
    return perm


def actual_words(p):
    b = len(p).bit_length()-1
    return {(r,a):[(x >> r) & 1 for x in p if x % (1 << r) == a]
            for r in range(b) for a in range(1 << r)}


def packed(word, width):
    for start in range(0,len(word),width):
        yield sum(int(bit) << i for i,bit in enumerate(word[start:start+width]))


def independent_affine(b, rng):
    words = {}
    for r in range(b):
        for a in range(1 << r):
            slope = rng.randrange(1,1 << (b-r))
            c = rng.randrange(2)
            words[r,a] = [linear_word(c,slope,t) for t in range(1 << (b-r))]
    return words


def canonical(b, rng, identity):
    base = Local(b)
    words = {}
    for r in range(b):
        j = b-r
        for a in range(1 << r):
            slope = 1
            bias = 0
            if not identity and j > 1 and rng.randrange(2):
                slope = 2*rng.randrange(1,1 << (j-1))
                bias = rng.randrange(2)
            word = [linear_word(bias,slope,t) for t in range(1 << j)]
            base.learn(r,a,iter(word))
            words[r,a] = word
    return base, words


def make_matchings(b, rng, identity):
    base, words = canonical(b,rng,identity)
    candidates = [[] for _ in range(4)]
    for (r,a), word in words.items():
        chart = base.chart(r,a)
        for t in range(0,len(word),2):
            if word[t:t+2] == [0,1]:
                candidates[4*r//b].append((r,a,t,original(chart,t),original(chart,t+1)))
    index_map = list(range(1 << b))
    count = 0
    for group in candidates:
        rng.shuffle(group)
        occupied = set()
        swaps = {}
        for r,a,t,x,y in group:
            if x in occupied or y in occupied or rng.randrange(5) == 0:
                continue
            occupied.update((x,y))
            words[r,a][t:t+2] = [1,0]
            swaps[x],swaps[y] = y,x
            count += 1
        index_map = [swaps.get(x,x) for x in index_map]
    base_map = [None]*base.m
    for label,x in base.leaves():
        base_map[x] = label
    result = from_words(b,words)
    assert result == [base_map[x] for x in index_map]
    return result, count


def private(perms, owner=None):
    data = {}
    for j, perm in enumerate(perms):
        if owner is None or owner == ("B" if j%2 else "A"):
            data["f",j], data["b",j] = perm, inverse(perm)
    return data


def family_maps(model, centre, v, u):
    m = model.m
    direction,_ = model.terminal_change()
    first = 2 if direction == 1 else 1
    second = first ^ direction
    def switches(mask, low):
        result = []
        for x in range(m):
            i, s = divmod(x,4)
            if (mask >> i)&1 and low <= s <= low+1:
                s = 2*low+1-s
            result.append(4*i+s)
        return result
    end = [(x & ~3) ^ (first if x&1 else 0) ^ (second if x&2 else 0) for x in range(m)]
    return [list(range(m)), switches(v,0), [4*centre[i//4]+i%4 for i in range(m)],
            switches(u,1), end]


def exact_scalar(model, centre, v, u):
    _, beta = model.terminal_change()
    result = 0
    for i,x in enumerate(centre):
        if (v >> i) & (u >> x) & 1:
            result ^= mul(beta,model.weight(4*i)^model.weight(4*i+1))
    return result


def physical(b, identity):
    rng = Random(2001 + 2*b + identity)
    f = Family(4 << b,2)
    model = Coefficients(b+2,2)
    centre, count = make_matchings(b,rng,identity)
    rows = 1 << b
    for trial in range(4):
        masks = [sum(1 << k for k in rng.sample(range(rows),rows//2)) for _ in range(2)]
        v,u = masks
        maps = family_maps(model,centre,v,u)
        zeros = {"v":0,"u":0}
        a = f.owned("A",private(maps,"A"),{})
        y = a + f.owned("B",private(maps,"B"),zeros)
        xs = bytes([1])*len(a)
        got, scans, payload, active = scalar(f,lambda:(iter(xs),iter(y)))
        want = 0
        for left,right in ((v,u),(v,0),(0,u),(0,0)):
            full = family_maps(model,centre,left,right)
            want ^= crc(f.spelling(private(full),zeros))
        assert want == exact_scalar(model,centre,v,u) == got
        assert scans == 3 and sum(active) == count
    print(f"five-layer physical M={rows}, n={f.n}, reference={'identity' if identity else 'local'}, "
          f"dense settings=4, joint scans=3, reference bits={payload}, active swaps={active}")


def check_words():
    rng = Random(1197)
    comparisons = 0
    for b in (2,3,4,5,8):
        m = 1 << b
        for _ in range(4):
            words = independent_affine(b,rng)
            p = from_words(b,words)
            box = Local(b)
            width = 1 << (b.bit_length()-1)
            for (r,a),word in words.items():
                box.learn_packed(r,a,packed(word,width),width)
            assert sorted(box.leaves()) == list(enumerate(inverse(p)))
            comparisons += m
    print(f"independently affine node filters, exact input/leaf pairs={comparisons}")


def check_residual():
    rng = Random(1445)
    for b in (3,5,7):
        m = 1 << b
        p = rng.sample(range(m),m)
        words = actual_words(p)
        # Terminated variable-length strings interleave levels.
        key = lambda r,a: tuple((a >> j)&1 for j in reversed(range(r))) + (2,)
        order = sorted(words,key=lambda k:key(*k))
        v = [rng.getrandbits(32) for _ in range(m)]
        u = [rng.randrange(2) for _ in range(m)]
        want = 0
        for i,x in enumerate(p):
            if u[x]:
                want ^= v[i]
        for degree in (1,2,4):
            bank = LocalPolynomial(b,degree,key)
            for r,a in order:
                bank.absorb(r,a,iter(words[r,a]))
            assert bank.scalar(v,u) == want
            assert all(list(bank.word(r,a)) == words[r,a] for r,a in order)
            print(f"local degree M={m}, d={degree}, interpolant bits={bank.coefficients.size}, "
                  f"residuals={bank.errors}, gap bits={bank.gaps.bits}, raw mask bits={m*b}")


def sparse_residuals():
    b = 8
    m = 1 << b
    key = lambda r,a: (r,a)
    bank = LocalPolynomial(b,1,key)
    rng = Random(783)
    words = {}
    defects = 0
    for r in range(b):
        for a in range(1 << r):
            n = m >> r
            phase = int(r > 0 and a == (1 << r)-1)
            word = [(i&1)^phase for i in range(n)]
            for q in range(n//2):
                if q.bit_count() > 1 and rng.randrange(64) == 0:
                    word[2*q], word[2*q+1] = word[2*q+1], word[2*q]
                    defects += 2
            words[r,a] = word
            bank.absorb(r,a,iter(word))
    assert bank.errors == defects
    assert all(list(bank.word(r,a)) == bits for (r,a),bits in words.items())
    print(f"sparse local residual M={m}, fitted bits={bank.coefficients.size}, "
          f"changed bits={defects}, gap bits={bank.gaps.bits}, raw mask bits={b*m}")


def exhaustive():
    # All balanced words up to length 8: the packed membership test agrees with
    # the independent truth-table interpolation, including non-affine rejection.
    tested = 0
    for b in (1,2,3):
        n = 1 << b
        for bits in product((0,1), repeat=n):
            if sum(bits) != n//2:
                continue
            c = bits[0]
            s = sum((c^bits[1 << j]) << j for j in range(b))
            good = all(bit == linear_word(c,s,t) for t,bit in enumerate(bits))
            try:
                Local(b).learn_packed(0,0,packed(bits,2),2)
                accepted = True
            except ValueError:
                accepted = False
            assert good == accepted
            tested += 1
    print(f"balanced split words, exact affinity membership decisions={tested}")


def guards_and_inner_product():
    rng = Random(515)
    b = 5
    m = 1 << b
    base, words = canonical(b,rng,True)
    stage = Online(base, [0]*m, [0]*m, 0,3)
    for r in (0,1):
        word = list(words[r,0])
        word[:2] = [1,0]  # both gates touch the all-zero input
        try:
            stage.absorb(r,0,iter(word))
        except ValueError:
            assert r == 1
            break
    else:
        raise AssertionError("overlapping switches in the same band should be rejected")
    model = Coefficients(b+2,2)
    _,beta = model.terminal_change()
    eta = [mul(beta,model.weight(4*i)^model.weight(4*i+1)) for i in range(m)]
    c = 0
    for i in range(2,m,4):
        c ^= eta[i]
    for _ in range(500):
        p = list(range(m))
        v = u = 0
        want = c
        for i in range(0,m,4):
            x,y = rng.randrange(2),rng.randrange(2)
            if x:
                p[i],p[i+1] = p[i+1],p[i]
            v |= 5 << i
            u |= (4 + 2*y + 8*(1-y)) << i
            if x and y:
                want ^= eta[i]
        assert v.bit_count() == u.bit_count() == m//2
        assert exact_scalar(model,p,v,u) == want
    print("overlapping band rejected; balanced inner-product reduction: 500 exact field checks")


if __name__ == "__main__":
    guards_and_inner_product()
    check_words()
    exhaustive()
    check_residual()
    sparse_residuals()
    for b in (3,4,5):
        for identity in (True,False):
            physical(b, identity)
