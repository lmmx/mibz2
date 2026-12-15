"""Exact strict CRC on three positive heights in at most p joint forward passes."""

POLY = 0x04c11db7
MASK = 0xffffffff


def crc_byte_raw(r,b):
    return ((r<<8)&MASK) ^ TABLE[(r>>24)^b]


def table_entry(i):
    r = i<<24
    for _ in range(8):
        r = ((r<<1)&MASK) ^ (POLY if r & (1<<31) else 0)
    return r


TABLE = [table_entry(i) for i in range(256)]


def crc(data,raw=False):
    r = 0 if raw else MASK
    for b in data:
        r = crc_byte_raw(r,b)
    return r if raw else r^MASK


def run(open_heads, hist, passes):
    assert passes >= 1
    (a,ca),(b,cb),(c,cc) = [(h,k) for h,k in hist if h]
    z = sum(k for h,k in hist)
    width = (z+passes-1)//passes
    state = MASK
    for lo in range(0,z,width):
        hi = min(z,lo+width)
        tape = bytearray((2*(hi-lo)+7)//8)
        xs,ys = open_heads()
        for _ in range((a-1)*(ca+cb+cc)):
            next(ys)
        before = 0
        for i in range(z):
            active = next(xs)
            survived = next(ys) if active else 0
            if i < lo:
                before += survived
            elif i < hi:
                j = i-lo
                tape[j//4] |= (active+survived) << (2*(j%4))
        for _ in range((b-a-1)*(cb+cc)+before):
            next(ys)
        start = 0
        for h,k in hist:
            for i in range(max(start,lo),min(start+k,hi)):
                j = i-lo
                token = (tape[j//4] >> (2*(j%4))) & 3
                high = next(ys) if token == 2 else 0
                flag = (h == 0 and token > 0) or (h == a and token == 2) or (h == b and high)
                state = crc_byte_raw(state, int(flag))
            start += k
        for _ in ys:
            pass
    return state^MASK
