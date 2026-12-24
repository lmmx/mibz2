import json
m=26567581; r=15141602; cap=28.92; crc=10.09; st=3.56; room=cap-crc-st
ms=lambda ns: ns*m/1e6
print(f"room {room:.2f} ms = {room*1e6/m:.4f} ns/row")
for nm,p in (("mlp_l1 10T",0.67),("mlp_l1 1T",0.60),("chase_k4 1T",0.450),("chase_k4 x(0.67/0.60)",0.450*0.67/0.60)):
    print(f"zero-miss m x {nm} {p:.4f}: {ms(p):.2f} ms, margin {room-ms(p):+.2f}")
def chase(f1,f2,p1,s=1.0): f1/=s; f2/=s; return (1-f1)*p1+(f1-f2)*1.33+f2*4.45
D=[json.loads(l) for l in open('chk.jsonl')]
for K in (1,4,12):
  for e in (2.0,1.0,0.5):
    f=max(d[f'opt32_K{K}_e{e}'] for d in D); g=min(d[f'opt32_K{K}_e{e}'] for d in D)
    for p1 in (0.450,0.450*0.67/0.60):
      b=ms(chase(g,0.0,p1,2.316))
      print(f"K{K} e{e} OPT32 f1 {g:.3f}-{f:.3f}; p1 {p1:.3f}, CAL, f2=0, spell free: chase {b:.2f} ms, left for decode {room-b:+.2f} = {(room-b)*1e6/m:+.4f} ns/row")
print("1 B/row all-blocks-fit compulsory per run:", m/64/r)
