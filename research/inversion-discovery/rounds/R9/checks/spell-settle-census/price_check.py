"""Independent re-arithmetic of the candidate's bound and decision table from cited prices.md rows."""
G=4.881; m=26567581; lg=1707792; sh=m-lg; N=209691304
ms=lambda c,ns: c*ns/1e6
cyc=lambda x: x*1e6/m*G  # ms -> cyc/visit
T2=ms(m,1.5259); T1=ms(m,1.3854)
spH=ms(sh,0.52)+ms(lg,9.43)+0.28          # word_copy_le16 i9p:4975, long visit release-prices:43, evac
spP=(sh*2.98+lg*46.8)/G/1e6+0.28          # PMU in-situ [LABEL]
spA=ms(sh,2.05/G)+ms(m-sh,2.05/G)+ms(lg,6.385)  # frontier floor A (short 0.42 every visit + long extra)
settle=dict(floor=0.04482,crc10t=0.0608,pf=0.06916,atlas=0.095)
L5=2.13; lev=2.69
print(f"T2 {T2:.2f} ms  T1 {T1:.2f} ms; spelling H {spH:.2f} PMU {spP:.2f} floorA {spA:.2f}")
for nm,sp in (('H',spH),('PMU',spP)):
    for k,v in settle.items():
        s=ms(N,v); se=min(s,ms(N,0.0608)+L5)
        tot=sp+se-lev
        print(f"{nm:3s} {k:6s} settle_eff {se/N*1e6:.4f} ns/B  total {tot:6.2f} ms = {cyc(tot):.2f} cyc  T2 gap {tot-T2:+.2f}  T1 gap {tot-T1:+.2f}")
    thr=(T2-sp+lev)/N*1e6; print(f"   T2 settle threshold with levers {thr:.4f} ns/B; without {(T2-sp)/N*1e6:.4f}")
# needed lever saving at H, pf model settle
need=spH+ms(N,0.06916)-T2; print(f"lever saving needed at H/pf model {need:.2f} ms = {cyc(need):.3f} cyc vs central {lev} ({cyc(lev):.3f} cyc)")
# VW bound
st=0.1191+0.1200+0.2283; ld=0.1200+0.2283+1/16; up=st+ld+5/16+1/16
sp_b=max(st,ld/2,up/4); crc=14/64*N/m
print(f"VW: stores {st:.4f} loads {ld:.4f} uops {up:.4f} -> spell {sp_b:.3f}; crc {crc:.3f}; VW {sp_b+crc+0.25:.3f} cyc = {(sp_b+crc+0.25)/G*m/1e6:.2f} ms")
byte=(N/32)/m; print(f"absolute floor (byte stores + crc, no control) {byte+crc:.3f} cyc; with cross-class register assembly the V2 store term falls to {byte:.4f}")
# prices.md s3 1T column cross-check of 'today'
print(f"prices.md s3 spell_settle 1T 1.418 ns @5.294 GHz = {1.418*5.294:.2f} cyc/visit; at 10T clock {ms(m,1.418*5.294/G):.2f} ms vs T2 {T2:.2f}")
print(f"pf/1T ratio spell {2.275/1.418:.3f}; chase {1.433/1.251:.3f}; pass1 {2.046/1.817:.3f}; elim {11.00/9.73:.3f}; clock {5.294/G:.3f}")
