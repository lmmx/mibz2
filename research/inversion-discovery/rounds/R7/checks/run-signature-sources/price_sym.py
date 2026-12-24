"""Re-price Model C (exact, chase kept) and the Model F floor for the W=1 SYMMETRIC partner variant
(nearest earlier + nearest later equal window), inventor's prices and items (price.py), 8 inventor blocks."""
import json
rows=[json.loads(l) for l in open('dp_sym10.jsonl')][:8]
M_C,R_C=26_567_581,15_141_602
m=sum(d['m'] for d in rows); fm=M_C/m
SPELL,MEMCPY,BYTE,CMP,SEQB,WIRE,HOP,FUSED=1.729,1.02,0.017,0.2815,0.006,0.214,1.433,0.282
BPV=12.9  # bytes per copied visit, inventor W=1 (robust8 / greedy8); sym similar
for tag in ('prev','sym'):
    sk=sum(d[f'{tag}_greedy_strict']*d['m'] for d in rows)*fm; cp=sum(d[f'{tag}_copies_strict'] for d in rows)*fm
    chased=M_C-sk; q=1 if tag=='prev' else 2
    C=dict(gross=sk*SPELL,compare=-sk*(CMP+4*SEQB),copies=-(cp*MEMCPY+sk*BPV*BYTE),
           register_pull=-chased*WIRE, reverse=-R_C*WIRE if tag=='sym' else 0.0,
           table=-R_C*FUSED, store=-R_C*q*4*BYTE)
    C={k:v/1e6 for k,v in C.items()}; net=sum(C.values())
    skf=sum(d[f'{tag}_dp_free']*d['m'] for d in rows)*fm
    print(tag,'strict skip/m %.4f'%(sk/M_C),'DPfree skip/m %.4f'%(skf/M_C),{k:round(v,2) for k,v in C.items()},
          'net %.2f'%net,'net(no register,no reverse) %.2f'%(net-C['register_pull']-C['reverse']),
          'F gross ceiling(DP free) %.2f'%(skf*3.162/1e6))
