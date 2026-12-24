"""RANKING-2 arithmetic checks (build-free). Every price is a map/prices.md row (cited) or a checked file's number."""
# x1 counts (prices.md s1)
n=209_697_662; m=26_567_581; r=15_141_602; recs=16_320_934; strips=755_021; steps=2_668_970; bands=827_858
I_id=11_467_407  # identifier visits (census-tour 2.2)
ms=lambda cnt,ns: cnt*ns/1e6
print("== A. Open at its own 10T floors (prices.md s3 floor column, i9f:80-264) vs 10 GB/s caps (prices.md s2)")
fl=dict(pass1=ms(recs,1.065),arena=ms(strips,7.79),elim=ms(steps,5.33),seal=ms(bands,5.92),
        wire=ms(m,0.215),chase=ms(m,0.933),spell_settle=ms(m,1.184))
for k,v in fl.items(): print(f"  {k:13s} {v:7.2f}")
RO=sum(fl.values()); TS=RO-fl['pass1']; TB=TS-fl['arena']-fl['elim']-fl['seal']; LO=TB-fl['wire']
print(f"  Runs->Output at floors {RO:.2f} vs cap 119.16 (stage 188.90)  headroom {119.16-RO:+.2f}")
print(f"  ThinQ+Strips->Output   {TS:.2f} vs cap 85.76  headroom {85.76-TS:+.2f}")
print(f"  ThinQ+Bands->Output    {TB:.2f} vs cap 37.91  headroom {37.91-TB:+.2f}")
print(f"  Links->Output          {LO:.2f} vs cap 28.92  headroom {28.92-LO:+.2f}")
print("== B. Links->Output 10 GB/s floor for ANY body that keeps Open's frame")
D1=13.85  # visit-lower-bound D1 floor pf (no decoder below)
for nm,p in (("rand_hop_mlp_open_l2 1T 1.15 (i9p:4961)",1.15),("10T 1.33",1.33)):
    f=D1+ms(I_id,p); print(f"  D1 {D1} + identifier visits x {nm} = {f:.2f} vs cap 28.92 -> room {28.92-f:+.2f} ms for 15.1M other visits")
print("  oracle-price-list row 1c: free LZ77 oracle in Open's frame A_10 = -5.17 (never 10 GB/s)")
print("== C. Shipped-elimination repricing (elim_step_l2_prod 6.19 vs elim_step_l2_v6 4.5, 10T excl. put; i9p:5012-5019)")
stage_elim=29.351; prod=ms(steps,6.19); puts=stage_elim-prod; v6=ms(steps,4.5)+puts
print(f"  stage elim {stage_elim}: prod steps {prod:.2f} + implied puts {puts:.2f} ({puts*1e6/1_647_746:.2f} ns/put)")
print(f"  shipped V6b estimate {v6:.2f} ms  (delta {v6-stage_elim:+.2f})")
rep_stale=47.84; rep_v6=rep_stale+(v6-stage_elim); bud_stale=rep_stale-8.05; bud_v6=rep_v6-8.05
print(f"  Strips->Bands replaced: stale {rep_stale} / V6-repriced {rep_v6:.2f}; bar budget {bud_stale:.2f} / {bud_v6:.2f}")
print("== D. cut-orbit-bands bodies (x1 ms pf)")
RS=3_774_053; E=6_040_140
cand=33.86; chk_lo,chk_mid,chk_hi=37.84,38.59,39.34
p93=cand-ms(E,1.33)+ms(RS,2.85)+0.51+0.51  # P9.3 realised AVX2 price per root/search event; fused chains; C1 pushes + C3 drain
p93lo,p93hi=p93+0.94,p93+2.44              # + C2 exits
band2=ms(bands,3.65)                       # second data-dependent exit per band (P10: 1-2 per band)
rows=[("candidate Tier B (A1-A4)",cand),("check fused+C4 central",chk_mid),("check range high",42.74),
      ("P9.3 2.85 ns/RS event (+C1,C2,C3) lo",p93lo),("P9.3 hi",p93hi),("check central + 2nd per-band exit",chk_mid+band2),
      ("P9.3 hi + 2nd per-band exit",p93hi+band2)]
for nm,b in rows:
    print(f"  {nm:40s} {b:6.2f}  vs stale budget {bud_stale:.2f}: {bud_stale-b:+6.2f} | vs V6 budget {bud_v6:.2f}: {bud_v6-b:+6.2f} | saving vs V6-repriced Open {rep_v6-b:+6.2f}")
print(f"  Open at its floors (arena+elim+seal) {fl['arena']+fl['elim']+fl['seal']:.2f}")
print("== E. literal-streaks re-credit (literal spell 0.48 word_copy_le16 i9p:4975 / 0.67 C6 VM+icpt, reject-only)")
for s in (0.48,0.67,1.121):
    sav=ms(5_980_130,1.433+s); print(f"  spell {s}: saved {sav:.2f} - construction 10.36 = net {sav-10.36:+.2f} (bar 8.05)")
print("== F. lyndon C-thin removed-visit credit (class mix measured by cthin_class.py: lit .801 inl .166 long .033)")
for nm,(sl,si) in (("low",(0.48,0.52)),("high",(0.67,2.75))):
    c=1.433+0.22+0.801*sl+0.166*si+0.033*9.43; print(f"  {nm}: credit {c:.2f} ns/removed visit (vs 3.38 average)")
print("== G. Composition of R1/R2 levers (ms x1 pf)")
up=dict(tower_stale=47.84-32.81, settle_atlas=7.44, identifier_D2_opt=6.89, literal_streaks_stale=4.91,
        lyndon_cthin_oracle_3p38=12.02, orbit_lazy_free_ct=13.5, group_motion_A1_pf=7.59, cut_orbit_copy_floor=6.1,
        periodicity_Q2=0.975)
print("  candidate-level upper ends (oracle allowances free, no overlap haircut):",round(sum(up.values()),2),"vs 69.74")
cen=dict(tower=rep_v6-chk_mid, identifier_D2_meas=2.18, lyndon_cthin=2.0, group_motion_pf=2.0, settle=1.28, literal_streaks=1.08)
print("  skeptical centrals:",{k:round(v,2) for k,v in cen.items()},"sum",round(sum(cen.values()),2),"(+ arena fusion 3.77 only without the tower)")
print("== H. literal-visit price lambda that flips each literal-sensitive verdict to the bar")
print("  identifier-core D2: lambda >= 0.563 (opt) / ~0.82 (meas)  [checks/identifier-core.md]")
# C-thin: break-even credit 2.70 ns (greedy4 s=5.5, 8 blocks, cthin_recredit.out); class mix at VV 2.70 (cthin_class.out)
lit,inl,lng=0.819,0.152,0.029; hw=1.433+0.22
lam=(2.70-(lit*hw+inl*(hw+0.52)+lng*(hw+9.43)))/(lit+lng)
print(f"  lyndon C-thin (oracle selection, no predictor): lambda >= {lam:.3f}")
print(f"  literal-streaks: lambda >= {(8.05+10.36)/5.980130-1.433:.3f} (stale split 1.121 -> never)")
print("  evidence: word_copy_le16 0.48/0.52 (i9p:4975, H); VM band 0.466-0.667 (reject-only); model split 1.121 (stale)")
print("== I. ThinQ+Bands->Output residual after the floors that any decoder in that hole pays")
for p in (1.15,1.33):
    print(f"  cap 37.91 - D1 13.85 - identifier {ms(I_id,p):.2f} = {37.91-13.85-ms(I_id,p):.2f} ms for wiring/bands + {m-I_id:,} other visits")
print("== J. arrival-law Pass-1 tables (streaming-induction spin-off, CONDITIONAL proxy rand_hop_mlp_open_l1 0.67 i9p:4954)")
arr=ms(strips,0.67); print(f"  per-byte cursor writes {arr:.2f} ms; tower setup radix 3.10 -> {arr:.2f} (-{3.10-arr:.2f}); P8 F-piece table 5.9 -> {arr:.2f} (-{5.9-arr:.2f})")
b=chk_mid-(3.10-arr); print(f"  tower check central with arrival law {b:.2f}: vs stale budget {bud_stale:.2f} {bud_stale-b:+.2f}; vs V6 budget {bud_v6:.2f} {bud_v6-b:+.2f}")
