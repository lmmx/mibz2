"""Same weighted family for both views: private flag and 32 parallel public residue bits."""

from pathlib import Path
import sys

SEAT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(SEAT / "central-join"))
from check import Coefficients, Family, crc, family_maps, private
from join import Centre, IndexSwitch, Tapes
from coefficients import mul, power


ORDER = (1 << 32)-1
LANES = 256


def weight_parameters(model):
    _, beta = model.terminal_change()
    return mul(beta,model.weight(0)^model.weight(1)), power(256,(-4*model.stride) % ORDER)


def representation(columns, target):
    pivots = {}
    for j, col in enumerate(columns):
        witness = 1 << j
        while col:
            k = col.bit_length()-1
            if k not in pivots:
                pivots[k] = col,witness
                break
            c,w = pivots[k]
            col ^= c
            witness ^= w
    assert len(pivots) == 32
    choice = 0
    while target:
        c,w = pivots[target.bit_length()-1]
        target ^= c
        choice ^= w
    return choice


def basis_choice(i, param, target):
    base, ratio = param
    first = mul(base,power(ratio,256*i+1))
    step = power(ratio,8)
    columns = []
    for _ in range(32):
        columns.append(first)
        first = mul(first,step)
    choice = representation(columns,target)
    check = 0
    for l,col in enumerate(columns):
        if (choice >> l) & 1:
            check ^= col
    assert check == target
    return choice


def mapping(high, private_left, params, target):
    out = []
    for i,j in enumerate(high):
        chosen = basis_choice(i,params,target)
        for low in range(LANES):
            if low & 1:
                l = low >> 3
                shifted = low ^ (4*((i % ORDER >> l) & 1))
                if low & 4 == 0 and (chosen >> l) & (private_left >> i) & 1:
                    shifted ^= 2
                out.append(LANES*j+shifted)
            else:
                out.append(LANES*i+low)
    assert sorted(out) == list(range(LANES*len(high)))
    return out


def masks(n, private_right):
    m = LANES*n
    v = sum(1 << x for x in range(m) if x & 2 == 0)
    active = [x for x in range(m) if x & 3 == 3 and (private_right >> (x//LANES)) & 1]
    pad = m//2-len(active)
    u = sum(1 << x for x in active) | sum(1 << (2*k) for k in range(pad))
    assert v.bit_count() == u.bit_count() == m//2
    return v,u


class SourceLowBits:
    """Decode the source's g,t,h at each ordered output using three inverse levels."""
    def __init__(self):
        self.groups = {}

    def absorb(self,r,a,stream):
        if r < 3:
            self.groups[r,a] = bytes(stream)
        else:
            for _ in stream:
                pass

    def labels(self,m):
        cursors = [[0]*(1 << r) for r in range(3)]
        out = bytearray(m)
        for y in range(m):
            a = 0
            for r,level in enumerate(cursors):
                bit = self.groups[r,a][level[a]]
                level[a] += 1
                a |= bit << r
            out[y] = a
        return out


def weights_at_output(source_low, params):
    base,ratio = params
    n = len(source_low)//LANES
    result = []
    powers = [1]
    for _ in range(LANES-1):
        powers.append(mul(powers[-1],ratio))
    for j in range(n):
        # h'=0,t'=0,g=1 probes a different bit of i mod ORDER in every lane.
        i_mod = sum(((source_low[LANES*j+8*l+1] >> 2) & 1) << l for l in range(32))
        high_weight = mul(base, power(ratio,LANES*i_mod))
        dummy_weight = mul(base, power(ratio,LANES*j))
        for low_y in range(LANES):
            src_low = source_low[LANES*j+low_y]
            assert (src_low ^ low_y) & 1 == 0
            weight = high_weight if low_y & 1 else dummy_weight
            low_x = (low_y & ~7) | src_low
            result.append(0 if src_low & 2 else mul(weight,powers[low_x]))
    return result


def intersection(weights, right):
    result = 0
    for j,val in enumerate(weights):
        if (right >> j) & 1:
            result ^= val
    return result


def raw_reader(f, inputs, theoretical):
    a = f.owned("A",private(inputs,"A"),{})
    y = a + f.owned("B",private(inputs,"B"),{"v":0,"u":0})
    xs = bytes([1])*len(a)
    tapes = Tapes(f,lambda:(iter(xs),iter(y)))
    low = SourceLowBits()
    right = IndexSwitch(f.m//4,right=True)
    head = tapes.pass_heads()
    tapes.sweep(head,"A",{("f",2): Centre(low.absorb)})
    tapes.sweep(head,"B",{("b",3): right})
    tapes.finish(head)
    weights = weights_at_output(low.labels(f.m//4),theoretical)
    answer = 0
    for weight,flag in zip(weights,right.bits,strict=True):
        if flag:
            answer ^= weight
    return answer,tapes.passes,weights
