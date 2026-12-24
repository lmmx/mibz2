"""Charged budget for the forward interval tower (FT) and the serial rigid-chain simulation (V1), x1 pf, 10T prices
from map/prices.md s4 (row cited per line).  Counts: exact x1 where known (BRIEF s2, R2 cut-orbit-bands census, P9
native), otherwise 40-block ratio projections (agg_ft40.txt, agg_kern40.txt).  usage: python3 price.py"""
EV, EV_LO, EV_HI = 2.553e6, 2.534e6, 2.647e6        # tower events (ratio to exact steps / Open steps / m)
SUPER = 5.055e6                                     # serial rigid-chain super-steps
STRIPS, PIECES, RBLK = 755021, 1299633, 544612
RIGID = 0.766 * STRIPS
DGAPS = (1802974 - STRIPS - RBLK) * 1.0267       # nonempty domain gaps: derived count x measured ratio 1.0267 (40 blocks: 94,464 / 92,010; domain_gaps40.txt)
SEGS = 0.645e6
N = 209697662
EXTRA_CH, SPLITS = 0.174e6, 0.118e6
BANDS, SHORT_NL, LONG, LIT = 827858, 262001, 106866, 458991
NONLIT = SHORT_NL + LONG
LONG_B = 10244526
DRAIN = 0.038                                       # K=8, roots in row order, round model c=3.5 L=10 (ftlanes 16 blocks: +3.8..9.5%, smaller at larger c); ideal stealing 0
P = dict(radix8=4.1, le16=0.52, le64=1.02, l1mlp=0.67, l2mlp=1.33, l2hop=3.91, bm=3.65, seq=0.006, crc=0.0624,
         chunk=0.017, elim_prod=6.19, elim_v6=4.5, elim_stage=11.00, seal=9.3, seal_long=18.5, strip_floor=7.79,
         seal_floor=5.92, elim_floor=5.33)
SRC = dict(radix8='radix_pass_8b i9p:5111-5118', le16='word_copy_le16 i9p:4975', le64='word_copy_le64_avx2 i9p:4996-5004',
           l1mlp='rand_hop_mlp_open_l1 i9p:4954 (+ rand_hop_mlp_open_l2 i9p:4961 where 2.00)', l2mlp='rand_hop_mlp_open_l2 i9p:4961', l2hop='rand_hop_l2_128k i9p:4912',
           bm='branch_miss i9p:5146', seq='seq_read_l1l2_byte i9p:4874', crc='crc_pclmul s5 (1T only) [A6]',
           chunk='word_copy_chunk32_byte i9p:4989', elim_prod='elim_step_l2_prod i9p:5012 [A-ev]', elim_v6='elim_step_l2_v6 i9p:5019 [A-ev]',
           elim_stage='elimination stage per step incl. puts pf i9f:162', seal='elim_seal_band i9p:5061',
           seal_long='long band i9p:5068')


def setup():
    L = [("strips bucketed by byte (F order of images)", STRIPS, P['radix8'], 'radix8'),
         ("F-piece records (strip images + R-blocks: delta / I-base, byte) [A5]", PIECES, P['le16'], 'le16'),
         ("idx6 fill loop, one per piece [A5]", PIECES, P['le16'], 'le16'),
         ("idx6 entries n/64 x 2 B (sequential bytes)", N / 64 * 2, P['seq'], 'seq'),
         ("rigid test: lookup(pos) = idx6 entry + pend window; rigid iff pend[q] >= pos+w", STRIPS, P['l1mlp'] + P['l2mlp'], 'l1mlp'),
         ("rigid-chain precomposition (memo hop + chain string)", RIGID, P['l2hop'] + P['le64'], 'l2hop')]
    return L


ROOT_SPLIT_CH = SEGS - DGAPS                        # extra children at the root (segment) level
EVT_ALL = EV + EXTRA_CH + DGAPS + ROOT_SPLIT_CH     # all kernel events (remainders re-looked-up)


def walk(ev, c_ev, tag='elim_prod'):
    allev = ev + EXTRA_CH + DGAPS + ROOT_SPLIT_CH
    return [(f"tower events below the roots (lookups + chain-into-R, conservative) at {c_ev} ns", ev, c_ev, tag),
            (f"split remainders below the roots, re-looked-up as full events at {c_ev} ns", EXTRA_CH, c_ev, tag),
            (f"root events: domain gaps through the same kernel at {c_ev} ns", DGAPS, c_ev, tag),
            (f"root-level remainders (segments - domain gaps) as full events at {c_ev} ns", ROOT_SPLIT_CH, c_ev, tag),
            ("chain-string pushes onto the DFS word stack (one blind 16-B copy per event)", allev, P['le16'], 'le16'),
            ("mispredicts: every band end (827,858) + every split [A4']", BANDS + SPLITS + ROOT_SPLIT_CH, P['bm'], 'bm'),
            (f"lane drain +{DRAIN*100:.1f}% of events (ftlanes, K=8, roots in row order)", allev * DRAIN, c_ev, tag)]


def bands_b():
    return [("band records (D order) + inline16 words", BANDS + SHORT_NL, P['le16'], 'le16'),
            ("LONG: hash bytes", LONG_B, P['crc'], 'crc'), ("LONG: probe", LONG, P['l1mlp'], 'l1mlp'),
            ("LONG: compare+copy bytes", LONG_B, P['chunk'], 'chunk')]


def bands_c():
    return [("bands at Open's seal price (short)", BANDS - LONG, P['seal'], 'seal'),
            ("bands at Open's seal price (long)", LONG, P['seal_long'], 'seal_long')]


def show(title, groups):
    tot = 0.0
    print(f"\n== {title}")
    for gname, lines in groups:
        g = 0.0
        for name, cnt, ns, src in lines:
            ms = cnt * ns / 1e6; g += ms
            print(f"  {name:<86} {cnt:>12,.0f} x {ns:>6.3f} = {ms:6.2f} ms  [{SRC.get(src, src)}]")
        print(f"  -- {gname}: {g:.2f} ms"); tot += g
    print(f"  TOTAL {tot:.2f} ms   vs Strips->Bands 39.79 pf: margin {39.79 - tot:+.2f} ms ({(39.79 - tot) / 8.05:+.2f} bar); "
          f"vs Open 47.84: saving {47.84 - tot:+.2f}")
    return tot


tb = show("FT Tier B (event priced as one Open elimination step excl. put: allowance A-ev)",
          [("setup", setup()), ("walk", walk(EV, P['elim_prod'])), ("bands", bands_b())])
EVT = EV + EXTRA_CH + DGAPS + ROOT_SPLIT_CH
fixed = tb - EVT * (1 + DRAIN) * P['elim_prod'] / 1e6
print(f"\nFT break-even event price ({EVT/1e6:.3f}M events incl. roots): budget 39.79 -> {(39.79 - fixed) / (EVT * (1 + DRAIN)) * 1e6:.2f} ns/event; "
      f"Open parity 47.84 -> {(47.84 - fixed) / (EVT * (1 + DRAIN)) * 1e6:.2f} ns/event (fixed part {fixed:.2f} ms)")
for e in (EV_LO, EV_HI):
    t = fixed + (e + EXTRA_CH + DGAPS + ROOT_SPLIT_CH) * (1 + DRAIN) * P['elim_prod'] / 1e6
    print(f"  events {e/1e6:.3f}M (+ roots) -> Tier B {t:.2f} ms")
show("FT Tier B' (event at elim_step_l2_v6 4.5 ns i9p:5019)", [("setup", setup()), ("walk", walk(EV, P['elim_v6'], 'elim_v6')), ("bands", bands_b())])
show("FT Tier C (event at Open's full elimination step incl. puts pf 11.00; bands at Open's seal prices)",
     [("setup", setup()), ("walk", walk(EV, P['elim_stage'], 'elim_stage')), ("bands", bands_c())])
ta = (EV + EXTRA_CH + DGAPS + ROOT_SPLIT_CH) * P['l2mlp'] / 1e6 + STRIPS * P['strip_floor'] / 1e6 + BANDS * P['seal_floor'] / 1e6
print(f"\n== FT Tier A (P8/R2 convention: one MLP hop per event + table at strip floor + finish at seal floor): {ta:.2f} ms "
      f"(R2 tower 23.77; P8 exact 25.74; P8 rigid super-steps {SUPER*P['l2mlp']/1e6 + STRIPS*P['strip_floor']/1e6 + BANDS*P['seal_floor']/1e6:.2f}); "
      f"ranking only (P9 addendum: one-hop allowances realised at 10-16x in scalar code)")
fl = 5.88 + EVT_ALL * P['elim_floor'] / 1e6 + 4.90 + (0.68 + 0.04 + 1.51 + 2.85) + EVT_ALL * P['le16'] / 1e6
print(f"== FT at Open's floors (arena->strip floor 5.88, events at elimination floor 5.33, seal floor 4.90, + idx/rigid/chain/root extras): "
      f"{fl:.2f} ms vs Open floors 25.01")
# V1: serial simulation with rigid super-steps (P8 formalised + chain compression), same event allowance
v1_walk = [("serial super-steps at elim_step_l2_prod", SUPER, P['elim_prod'], 'elim_prod'),
           ("band-start piece lookups + resolve (same kernel)", BANDS, P['elim_prod'], 'elim_prod'),
           ("chain-string copies", SUPER, P['le16'], 'le16'),
           ("mispredicts: every band end", BANDS, P['bm'], 'bm'),
           ("lane drain +10% (row-order segment tasks, lanes2/lanes3)", (SUPER + BANDS) * 0.10, P['elim_prod'], 'elim_prod')]
tv = show("V1 serial rigid-chain simulation, Tier B (same allowance)", [("setup", setup()), ("walk", v1_walk), ("bands", bands_b())])
fixed1 = tv - (SUPER + BANDS) * 1.10 * P['elim_prod'] / 1e6
print(f"V1 break-even price per dependent event (super-steps + band starts): {(39.79 - fixed1) / ((SUPER + BANDS) * 1.10) * 1e6:.2f} ns")
