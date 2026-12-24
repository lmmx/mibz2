"""Check: recount (A) ratios on 8 fresh blocks; sensitivity of the (A) ceiling/estimate. Prices as in price.py (map/prices.md rows)."""
import json
D=[json.loads(l) for l in open('qfa_fresh8.jsonl')]
S=lambda k: sum(d[k] for d in D)
thin,strad,seg,bands,trans,br=S('thin_runs'),S('straddles'),S('segments'),S('bands'),S('transitions'),S('band_runs')
print('fresh8 blocks',[d['block'] for d in D],'bands==open',all(d['bands']==d['bands_open'] for d in D),'law',all(d['law_ok'] for d in D))
print(f'seg/thin {seg/thin:.5f} (cand 1.00386); straddle/thin {strad/thin:.5f}; seg==thin+strad {seg==thin+strad}; trans/band {trans/bands:.4f}; band_runs/band {br/bands:.4f} (cand 0.722)')
X=dict(thin=14_386_587,bands=827_858,m=26_567_581,strips=755_021)
uop=0.86/22; ms=lambda c,ns:c*ns/1e6
segx=X['thin']*1.00386
open_span=21.87; base=0.24+12.37+0.20   # A2 fixed items
for name,extra_uops,band_ns,extra in [
  ('candidate central (+8 uops, band 3.76)',8,3.76,0),
  ('lean store (+5 uops, band 3.76)',5,3.76,0),
  ('lean +5, branchless cursor: +3 uops/seg, band cost -> straddle mispredicts only',8,0,ms(55_492,3.65)),
  ('ceiling-style: extra uops free, branchless cursor free except straddle mispredicts',0,0,ms(55_492,3.65)),
]:
  body=base+ms(segx,extra_uops*uop)+ms(X['bands'],band_ns)+extra
  print(f'{name:85s} body {body:6.2f} saving {open_span-body:+.2f} ms = {(open_span-body)/8.05:.2f} bar')
# composition with split-flatq measured wall gain (#3800 102.4245 -> 101.5305 ms x4 wall; ~0.87% of wall)
route=268.42; g=(102.4245-101.5305)/102.4245
print(f'split-flatq realised share {g*100:.2f}% wall -> ~{g*route:.2f} ms x1-equivalent (upper bound on what the MTF-side split adds; overlaps A2 since FlatQ is the Q A removes)')
print('\n-- branchless 1b: +8..+11 uops/seg (3 store-side, ~5 cursor select/reload, 0-3 always-masked tail); band transitions cost only straddle mispredicts')
for opn,lab in [(21.87,'pf (wiring 0.2212/row + 3.76/band, prices.md s3)'),(12.37+ms(X['m'],0.214)+ms(X['bands'],8.65)+0.35+0.15,'i9p wire_row/wire_band 0.214/8.65 (i9p:5075-5082; sums to 12.85 > stage 8.99)')]:
  for u in (8,11):
    body=base+ms(segx,u*uop)+ms(55_492,3.65)
    print(f'{lab:80s} +{u:2d} uops: Open {opn:.2f} body {body:.2f} saving {opn-body:+.2f} = {(opn-body)/8.05:.2f} bar')
