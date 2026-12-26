"""Reconciler's full-constructor ledger and floors for SPI(','), x1 ms. Pure arithmetic on cited E1/E0 figures and
frozen MODEL prices (sources in RECONCILE.md s4). usage: python3 -I ledger.py"""
REM, REM_LO, REM_HI = 110.42, 106.22, 131.32          # removed, rule-4 basis (spi-consumer, E1)
CON, CON_LO, CON_HI = 23.57, 18.29, 35.55             # checked consumer (E1)
BAR, M = 9.80, 1.3
RX1, EX1 = 15.549, 28.583                              # runs, forward events x1 (M)
def net(c, lo=None, hi=None):
    n1 = REM - CON - c; nc = REM - M * (CON + c)
    s = f"ctor {c:8.2f}  net1.0x {n1:8.2f}  checked {nc:8.2f}"
    if lo is not None:
        s += f"  [{REM_LO - M * (CON_HI + hi):8.2f}, {REM_HI - CON_LO - lo:8.2f}]"
    return s
print("admission line (checked)", round((REM - BAR) / M - CON, 2), " 1.0x line", round(REM - CON - BAR, 2),
      " free ceiling checked", round(REM - M * CON, 2), " 1.0x", round(REM - CON, 2))
# W2 B1 terms (spi--check s3.3), central [lo, hi]
T = dict(front=(3.10, 0.00, 7.10), merge3=(63.80, 44.41, 94.13), roots=(0.42, 0.42, 0.84), dfs2=(316.39, 173.21, 438.44),
         dict=(0.92, 0.35, 3.67), meta=(0.86, 0.43, 1.73), wiring=(1.05, 0.00, 2.10), cap_guard=(6.62, 0.83, 9.93))
c, lo, hi = (round(sum(v[k] for v in T.values()), 2) for k in range(3))
print("B1 guarded (complete, exact, malformed-safe):", net(c, lo, hi))
# substitute spi-math-basis measured merge proper (pass 3 unchecked, W2 conventions); lo/hi scaled by merge3's ratios
m3 = 29.82; m3lo, m3hi = m3 * 44.41 / 63.80, m3 * 94.13 / 63.80
c2, lo2, hi2 = c - 63.80 + m3, lo - 44.41 + m3lo, hi - 94.13 + m3hi
print("B1 guarded with the measured merge proper (interface unverified):", net(round(c2, 2), lo2, hi2), f"(merge [{m3lo:.2f}, {m3hi:.2f}])")
print("front hi if fusion fails (measured standalone count+scatter 13.2):", net(round(c - 3.10 + 13.2, 2)))
print("radix ordering instead of order-free wiring (4.49):", net(round(c - 1.05 + 4.49, 2)))
# floors
iss = 73.6 / 4 * 0.2048                                 # dfs2 issue an event, ns (spi--check: 3.767)
fixed_nofront = 0.42 + 0.92 + 0.86 + 1.05
print(f"dfs2 issue/event {iss:.3f} ns; walk issue at r {RX1*iss:.2f}; at 1.838r {EX1*iss:.2f}")
f1 = RX1 * iss + fixed_nofront + 0.83
print("F1 proved count r x dfs2 issue + fixed(no front) + cheapest guard:", net(round(f1, 2)))
f2 = f1 + m3
print("F2 = F1 + measured merge proper:", net(round(f2, 2)))
print("F3 r x dfs2 all-in 11.07 [6.06, 15.34]:", round(RX1 * 11.07, 2), round(RX1 * 6.06, 2), round(RX1 * 15.34, 2))
ch = 1.10
f4 = EX1 * ch + m3 + 6.35 + 0.83
print("F4 measured count at Open chase-hop price 1.10 + merge proper + fixed + guard:", net(round(f4, 2)))
f5 = RX1 * ch + m3 + 6.35 + 0.83
print("F5 proved count r at chase-hop price + merge proper + fixed + guard:", net(round(f5, 2)))
print("walk budget/event: assumed 22-Ir merge", round((53.83 - 6.35 - 17.51 - 0.83) / EX1, 3), " measured merge", round((53.83 - 6.35 - m3 - 0.83) / EX1, 3),
      " at r events", round((53.83 - 6.35 - m3 - 0.83) / RX1, 3), " 1.0x measured merge", round((77.05 - 6.35 - m3 - 0.83) / EX1, 3))
print("condition (3) events/r at 11.3 ns: stated terms", round((53.83 - 6.35 - 17.51 - 0.83) / 11.3 / RX1, 3),
      " fixed terms subtracted twice", round((53.83 - 2 * 6.35 - 17.51 - 0.83) / 11.3 / RX1, 3), " measured merge", round((53.83 - 6.35 - m3 - 0.83) / 11.3 / RX1, 3))
print("rescue replay walk memory at 1.838r:", [round(EX1 * x, 2) for x in (0.589, 0.258, 0.983)])
# Reduction B/C at cheapest measured prices (hop = smf chase_chains_12 issue+Bcm only; core event = dfs2 issue or all-in)
hop = 22.491 / 4 * 0.2048 + 0.3575 * 3.65
for name, hops, ev in (("1->1 contraction (B)", 13.755, 11.235), ("out_deg==1 core (C)", 14.03, 9.30)):
    print(f"{name}: hop {hop:.3f} ns; issue-only events", round(m3 + hops * hop + ev * iss + 7.18, 1), " all-in events", round(m3 + hops * hop + ev * 11.07 + 7.18, 1))
# elimination and dictionary floors
print("WordIET elimination 15.44 M x BM8 6.8-9.2:", round(15.44 * 6.8, 1), round(15.44 * 9.2, 1))
print("hash-intern dictionary 0.8625 M words x 65-75 ns:", round(0.8625 * 65, 1), round(0.8625 * 75, 1), " per piece 1.553 M:", round(1.553 * 65, 1), round(1.553 * 75, 1))
print("per-byte LF spelling 37.39 M B x 6.65 (gallop, ckpt conv) / 12.01 (W2 conv):", round(37.39 * 6.65, 1), round(37.39 * 12.01, 1), " per word ns", round(6.65 * 37.39 / 0.8625, 0))
# s4 cliff ceiling: 963.5 MB x4 write misses (+ similar refetch reads) at ~3 cycles a line (0.6144 ns)
lines = 963.5e6 / 4 / 64
print("whole 2-16 MiB cliff at the frozen line value: writes", round(lines * 0.6144e-6, 2), "ms x1; with equal refetch reads", round(2 * lines * 0.6144e-6, 2))
print("s4 line beside 0.88 MiB output (KiB):", 2048 - 901)
