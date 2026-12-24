"""R9 f2-lite-in-frame: ledger for chain-end registration (CER) copies inside Open's frame, and the LZ77 F2-lite
allowance arithmetic. Build-free; inputs: c2_{mode}_t{theta}.jsonl (census2.py), census1.jsonl, the R6 frontier
floors (i9-floors.json via the same formulas as rounds/R6/RANKING/frontier.py) and the OPL copy pricer.
Every price is cited (map/prices.md row or principal note); estimates are labelled ESTIMATE / CONDITIONAL.
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, '..', '..', '..'))
CM = os.path.abspath(os.path.join(ROOT, '..', 'cost-map', 'results'))
sys.path.insert(0, os.path.join(ROOT, 'rounds', 'R1', 'oracle-price-list'))
import price as OPL  # noqa: E402

GHZ = 4.881
fl = {e['stage']: e for e in json.load(open(os.path.join(CM, 'i9-floors.json')))['headroom']}
F_CHASE = fl['chase_or_walk']['floor_10t_ns']
F_SPELL = fl['spell_settle_bundle']['floor_10t_ns']
F_WIRE = fl['wiring']['floor_10t_ns']
X1 = dict(m=26_567_581, out=209_691_304, long=1_707_792, n=209_697_662)
SHORT_F = 2.05 / GHZ
BYTE_F = 14 / 64 / GHZ
LONGX_F = (F_SPELL * X1['m'] - BYTE_F * X1['out'] - SHORT_F * X1['m']) / X1['long']
# stage pf (OPL ROUTE pf = prices.md s3 weights)
PF_CHASE = 1.4330623
PF_SPELL_M = 0.4934732 * 60.427 / 26.567581
PF_SPELL_LONG = 0.2665268 * 60.427 / 1.707792
BAR = 8.052
T2 = 92.51          # R6 frontier T2 (ms x1 at floors)
CAP = 119.16
# sheet primitives (map/prices.md s4/s5/s0)
MISS = 3.65          # branch_miss 10T, i9p:5146
MLP_L2 = 1.33        # rand_hop_mlp_open_l2, i9p:4961
MLP_L3 = 4.45        # rand_hop_mlp_open_l3, i9p:4968
STORE_B = 0.017      # output store floor ns/B, prices.md s0 (word_copy_chunk32 0.017/B, i9p:4989)
CMP8 = 0.282 / 8     # cmp32_avx2 0.282 per element batch (catalogue s5), / 8 lanes: DERIVED, labelled
REALISED = (10.0, 15.0, 20.0)  # P10.2 data-dependent control per event, VM, rejection direction only

ids8 = None


def load(mode, th, path=None):
    rs = [json.loads(l) for l in open(path or os.path.join(HERE, f'c2_{mode}_t{th}.jsonl'))]
    agg = dict(m=0, copies=0, skipped=0, skipped_long=0, registrations=0, walked=0, in64=0, skipped_in64=0,
               reversed=0, long_excess=0.0, hist=[[0] * 3 for _ in range(4)], skipped_bytes=0)
    for r in rs:
        for k in ('m', 'copies', 'skipped', 'skipped_long', 'registrations', 'walked', 'in64', 'skipped_in64',
                  'skipped_bytes'):
            agg[k] += r[k]
        agg['reversed'] += r['copies_reversed']
        agg['long_excess'] += r['long_excess']
        agg['hist'] = OPL.add_hist(agg['hist'], r['hist'])
    return agg


def ledger(a, tau, realised=None, scale=None):
    S = X1['m'] / a['m'] if scale is None else scale
    c = lambda k: a[k] * S
    hops = c('skipped') - c('copies')
    sav_f = hops * F_CHASE + c('skipped') * SHORT_F + c('skipped_long') * LONGX_F
    sav_s = hops * PF_CHASE + c('skipped') * PF_SPELL_M + c('skipped_long') * PF_SPELL_LONG
    cop = OPL.copy_ms(a['hist'], a['long_excess'], S) * 1e6       # ns total
    if realised is None:
        tgt = c('copies') * (MISS + MLP_L2)                        # flag via the sentinel branch + record load
        mark = c('copies') * MLP_L3                                # MARK store into the walker's code page
        spl = c('copies') * MISS                                   # spell-side MARK detection
        reg = c('registrations') * (MISS + MLP_L2 + 24 * STORE_B)  # registration branch + flag store + record
    else:
        tgt = c('copies') * realised
        mark = c('copies') * MLP_L3
        spl = c('copies') * realised
        reg = c('registrations') * realised
    rev = a['reversed'] * S * MLP_L3                               # reversed: remote read of the walker's page
    trk = c('walked') * tau                                        # per chased visit: row log + page scan
    wire = X1['m'] * CMP8                                          # twin bits packed in wiring (CONDITIONAL)
    cost = cop + tgt + mark + spl + reg + rev + trk + wire
    return dict(S=S, copies=c('copies'), skipped=c('skipped'), long=c('skipped_long'), regs=c('registrations'),
                walked=c('walked'), sav_f=sav_f / 1e6, sav_s=sav_s / 1e6, cop=cop / 1e6, tgt=tgt / 1e6,
                mark=mark / 1e6, spl=spl / 1e6, reg=reg / 1e6, rev=rev / 1e6, trk=trk / 1e6, wire=wire / 1e6,
                cost=cost / 1e6, V_f=(sav_f - cost) / 1e6, V_s=(sav_s - cost) / 1e6,
                acq_ns_per_l64=(cost - cop) / 582_015)


def tau_breakeven(a, target_f=0.0, target_s=BAR, realised=None):
    L0 = ledger(a, 0.0, realised)
    w = L0['walked']
    return (L0['V_f'] - target_f) * 1e6 / w, (L0['V_s'] - target_s) * 1e6 / w


def main():
    P = print
    P(f"floors: chase {F_CHASE:.4f}, spell short {SHORT_F:.4f}, long extra {LONGX_F:.3f}, byte {BYTE_F:.4f} ns; "
      f"stage pf: chase {PF_CHASE:.4f}, spell/visit {PF_SPELL_M:.4f}, long {PF_SPELL_LONG:.3f}")
    TAU = dict(low=0.068, central=0.068 + CMP8, high=2.0 / GHZ)
    P(f"tau (ns per chased visit): low {TAU['low']:.3f} (row-log store only, 4 B x 0.017), central {TAU['central']:.3f} "
      f"(+ page-scan cmp32_avx2/8), high {TAU['high']:.3f} (in-loop tracking ~10 uops = 2 cyc, ESTIMATE)")
    P("\n## CER ledger (x1 ms; scale by m; lanes mode = Open's 96-anchor/12-lane split, symmetric roles)")
    hdr = ("| mode | theta | copies | skipped | long | regs | saved F | saved S | copies | target | mark | spell | reg | rev | "
           "track | wire | cost | V floors | V stage | bars | acq ns/>=64B phrase |")
    P(hdr)
    rows = {}
    for mode in ('text', 'lanes'):
        for th in (2, 4, 8, 16, 32, 64):
            a = load(mode, th)
            L = ledger(a, TAU['central'])
            rows[(mode, th)] = (a, L)
            P(f"| {mode} | {th} | {L['copies']:,.0f} | {L['skipped'] / 1e6:.2f}M | {L['long'] / 1e6:.3f}M | {L['regs']:,.0f} | "
              f"{L['sav_f']:.2f} | {L['sav_s']:.2f} | {L['cop']:.2f} | {L['tgt']:.2f} | {L['mark']:.2f} | {L['spl']:.2f} | "
              f"{L['reg']:.2f} | {L['rev']:.2f} | {L['trk']:.2f} | {L['wire']:.2f} | {L['cost']:.2f} | {L['V_f']:.2f} | "
              f"{L['V_s']:.2f} | {L['V_s'] / BAR:.2f} | {L['acq_ns_per_l64']:.1f} |")
    P("\n## sensitivity (lanes mode): tau and realised control (P10.2 10/15/20 ns per data-dependent event)")
    P("| theta | tau | control | V floors | V stage | bars | T2 - V (floors) |")
    for th in (4, 8, 16, 32):
        a, _ = rows[('lanes', th)]
        for tn, tv in TAU.items():
            for rn, rv in (('sheet', None), ('real 10', 10.0), ('real 15', 15.0), ('real 20', 20.0)):
                L = ledger(a, tv, rv)
                P(f"| {th} | {tn} {tv:.3f} | {rn} | {L['V_f']:.2f} | {L['V_s']:.2f} | {L['V_s'] / BAR:.2f} | {T2 - L['V_f']:.2f} |")
    P("\n## the two implementable designs (lanes mode, Open's split)")
    P("CER-page: twin bits ride in the u16 codes, a SIMD page scan registers runs >= theta when the walker's 256-code "
      "page completes (registration delayed: census PAGE=256), tau central = row log + scan")
    P("CER-loop: in-loop branchless tracking, registration at the chain end, tau high (~10 uops/visit, ESTIMATE)")
    P("| design | theta | skipped/m | cov >=64 B set | V floors sheet | V stage sheet | bars sheet | V floors real15 | V stage real15 | bars real15 |")
    for nm, mode, tv in (('CER-page', 'lanesP', TAU['central']), ('CER-loop', 'lanes', TAU['high']),
                         ('CER-loop at central tau', 'lanes', TAU['central'])):
        for th in (8, 16, 32):
            a = load(mode, th)
            Ls, Lr = ledger(a, tv), ledger(a, tv, 15.0)
            P(f"| {nm} | {th} | {a['skipped'] / a['m']:.3f} | {a['skipped_in64'] / a['in64']:.3f} | {Ls['V_f']:.2f} | "
              f"{Ls['V_s']:.2f} | {Ls['V_s'] / BAR:.2f} | {Lr['V_f']:.2f} | {Lr['V_s']:.2f} | {Lr['V_s'] / BAR:.2f} |")
    P("\n## CER-page refined: registration found by the page scan's bitmask loop (stores only; one loop-exit event per "
      "256-code page), events per copy = target flag + spell boundary (2) + page loop exits amortised over copies (kill line: <= 2 per phrase)")
    P("| theta | events/copy | events/>=64 B phrase | V floors sheet | V stage sheet | bars | V floors real10 | V stage real10 | "
      "bars real10 | V floors real15 | V stage real15 | bars real15 |")
    for th in (8, 16, 32):
        a = load('lanesP', th)
        out = []
        for rv in (None, 10.0, 15.0):
            L = ledger(a, TAU['central'], rv)
            pages = L['walked'] / 256
            if rv is not None:   # replace per-registration events by store prices + one event per page
                fix = (L['regs'] * (MISS * 0 + MLP_L2 + 24 * STORE_B) + pages * rv) / 1e6 - L['reg']
            else:
                fix = (L['regs'] * (MLP_L2 + 24 * STORE_B) + pages * MISS) / 1e6 - L['reg']
            out.append((L['V_f'] - fix, L['V_s'] - fix))
        L = ledger(a, TAU['central'])
        ev = 2 * L['copies'] + L['walked'] / 256
        P(f"| {th} | {ev / L['copies']:.2f} | {ev / 582_015:.2f} | {out[0][0]:.2f} | {out[0][1]:.2f} | {out[0][1] / BAR:.2f} | "
          f"{out[1][0]:.2f} | {out[1][1]:.2f} | {out[1][1] / BAR:.2f} | {out[2][0]:.2f} | {out[2][1]:.2f} | {out[2][1] / BAR:.2f} |")
    P("\n## cable-aware CER (walker registers partners at offsets <= D inside an unbroken twin run; cable.py, single lane "
      "in text order = readiness upper bound). tau_cable = row log 0.068 + in-loop twin-run cap extraction from the "
      "loaded link line ~2 cyc (0.410, ESTIMATE) = 0.478; tau* = break-even")
    P("| theta | D | skipped/m | cov >=64 B | copies | V floors (tau_cable, sheet) | V stage | bars | V stage real15 tau=0 | "
      "tau* floors=0 sheet | tau* stage=bar sheet | tau* stage=bar real10 | free ceiling floors / stage |")
    TC = 0.068 + 2.0 / GHZ
    for th in (8, 16):
        for D in (1, 2, 4, 15):
            a = load(None, None, os.path.join(HERE, f'cable_t{th}_D{D}.jsonl'))
            L = ledger(a, TC)
            Lr0 = ledger(a, 0.0, 15.0)
            bf, bs = tau_breakeven(a)
            _, bs10 = tau_breakeven(a, realised=10.0)
            P(f"| {th} | {D} | {a['skipped'] / a['m']:.3f} | {a['skipped_in64'] / a['in64']:.3f} | {L['copies']:,.0f} | "
              f"{L['V_f']:.2f} | {L['V_s']:.2f} | {L['V_s'] / BAR:.2f} | {Lr0['V_s']:.2f} | {bf:.3f} | {bs:.3f} | {bs10:.3f} | "
              f"{L['sav_f'] - L['cop']:.2f} / {L['sav_s'] - L['cop']:.2f} |")
    P("cap changes per walked visit (cable.py): 0.31 (D=1) .. 0.43 (D=15); a data-dependent branch per change at "
      "branch_miss 3.65 would add up to ~1.1-1.6 ns per walked visit; branchless SIMD tracking avoids it at ~20 uops/visit")
    P("\n## cable variants that fit the link word (cable.py): LINE=16 caps read from the walker's own link line only; "
      "UPONLY 2-bit up-cap (the 2 spare bits) -- compare D=1")
    P("| file | skipped/m | cov >=64 B | V floors (tau central, sheet) | V stage | bars |")
    for f in ('cable_t8_D1', 'cable_t8_D15_line', 'cable_t8_D3_uponly', 'cable_t16_D1', 'cable_t16_D15_line',
              'cable_t16_D3_uponly'):
        a = load(None, None, os.path.join(HERE, f + '.jsonl'))
        L = ledger(a, TAU['central'])
        P(f"| {f} | {a['skipped'] / a['m']:.3f} | {a['skipped_in64'] / a['in64']:.3f} | {L['V_f']:.2f} | {L['V_s']:.2f} | "
          f"{L['V_s'] / BAR:.2f} |")
    P("\n## CER-loop with tracking fully hidden in the chase's 10T slack (tau = 0; CONDITIONAL typed hole), lanes mode")
    P("| theta | control | V floors | V stage | bars |")
    for th in (8, 16, 32):
        a = load('lanes', th)
        for rn, rv in (('sheet', None), ('real 10', 10.0), ('real 15', 15.0)):
            L = ledger(a, 0.0, rv)
            P(f"| {th} | {rn} | {L['V_f']:.2f} | {L['V_s']:.2f} | {L['V_s'] / BAR:.2f} |")
    P("\n## break-even tracking price tau* (ns per chased visit), lanes mode")
    P("| theta | control | tau* for V floors = 0 | tau* for V stage = bar 8.05 |")
    for th in (4, 8, 16, 32):
        a, _ = rows[('lanes', th)]
        for rn, rv in (('sheet', None), ('real 15', 15.0)):
            bf, bs = tau_breakeven(a, realised=rv)
            P(f"| {th} | {rn} | {bf:.3f} | {bs:.3f} |")
    P("\n## free-acquisition ceiling of CER (everything except copies free), lanes mode")
    for th in (4, 8, 16, 32):
        a, L = rows[('lanes', th)]
        P(f"  theta {th}: saved F {L['sav_f']:.2f} - copies {L['cop']:.2f} = {L['sav_f'] - L['cop']:.2f} ms at floors "
          f"(frontier T3 lever 11.75); stage {L['sav_s'] - L['cop']:.2f}")
    # alternative scale through the >= 64 B visit set (x1 10.51M visits in set, frontier)
    a, _ = rows[('lanes', 8)]
    S2 = 10_509_763 / a['in64']
    L2 = ledger(a, TAU['central'], None, S2)
    P(f"\nscale via the >= 64 B set (x1 10,509,763 in-set visits / {a['in64']:,} here = {S2:.2f} vs m-scale "
      f"{X1['m'] / a['m']:.2f}): theta 8 V floors {L2['V_f']:.2f}, V stage {L2['V_s']:.2f}")
    # LZ77 F2-lite allowance arithmetic (task item 3): readiness from census1
    c1 = [json.loads(l) for l in open(os.path.join(HERE, 'census1.jsonl'))]
    z = sum(r['z_ge64'] for r in c1)
    re = sum(r['ready_exec'] for r in c1) / z
    rf = sum(r['ready_fin'] for r in c1) / z
    P(f"\nLZ77 >= 64 B readiness under Open's split (8 blocks, {z:,} phrases): source executed before the target's "
      f"decision {re:.3f} (penalty {1 - re:.3f}); in finished segments {rf:.3f} (penalty {1 - rf:.3f}); kill line 0.15")
    V64 = 11.75
    P(f"frontier lever with only ready phrases (chase-time acquisition that needs the source's chase): "
      f"<= {V64 * re:.2f} ms (exec) / {V64 * rf:.2f} ms (finished) at (S, Len) free")


if __name__ == '__main__':
    main()
