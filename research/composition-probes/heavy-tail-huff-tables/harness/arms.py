import sys


def l1(s):
    old = """                } else {
                    cold();
                    slow!(e, ck + $bk, $batch[$bk & 15]);
                    $bk += 1;
                }"""
    assert old in s
    new = """                } else {
                    cold();
                    let mut done = false;
                    if (e & SUB_PTR) != 0 {
                        r.refill(data);
                        let d_w = (e >> 16) & 15;
                        let i = ((r.buf >> (54 - d_w)) as usize) & ((1usize << d_w) - 1);
                        let se = self.sub_lut[((e & 0xffff) as usize + i) & (SUB_CAP - 1)];
                        let s = se >> 6;
                        if s < 256 && s != eob {
                            r.skip_short((se & 31) as u32);
                            r.refill(data);
                            $batch[$bk & 15] = s as u8;
                            done = true;
                        }
                    }
                    if !done {
                        slow!(e, ck + $bk, $batch[$bk & 15]);
                    }
                    $bk += 1;
                }"""
    return s.replace(old, new)


def pm(s):
    old = "        self.multi = build_pairs && 2 * min_l <= LUT_BITS as usize;\n"
    assert old in s
    new = """        // pair mass: the probability a root lookup starts with two whole codes
        let mut pair = 0i64;
        for a in min_l..=(LUT_BITS as usize).saturating_sub(min_l) {
            let mut b_mass = 0i64;
            for b in min_l..=LUT_BITS as usize - a {
                b_mass += (counts[b] as i64) << (LUT_BITS as usize - a - b);
            }
            pair += counts[a] as i64 * b_mass;
        }
        self.multi = build_pairs && pair >= PAIR_MASS;
        let (build_pairs, build_triples) = (self.multi, build_triples && self.multi);
"""
    s = s.replace(old, new)
    return s.replace("const SUB_CAP: usize", "const PAIR_MASS: i64 = 256;\nconst SUB_CAP: usize", 1)


for a, fs in dict(l1=[l1], pm=[pm], l1pm=[l1, pm]).items():
    p = f"/tmp/h/src/{a}/huff.rs"
    s = open(p).read()
    for f in fs:
        s = f(s)
    open(p, "w").write(s)
