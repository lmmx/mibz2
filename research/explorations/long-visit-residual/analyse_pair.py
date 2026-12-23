import sys, glob, collections, numpy as np
sys.path.insert(0,'.')
from analyse_warm import load
def tot(d,k): return sum(v[0] for v in d[k].values())/1e6
for tag in sys.argv[1:]:
    runs=[load(f) for f in sorted(glob.glob(f'/tmp/claude-0/s/981742047983/scratchpad/res/p_{tag}_*.tsv'))]
    print('==',tag,len(runs),'runs; ms over 233 blocks; fresh-warm = first-touch of the stream output')
    L=sum(v[2] for v in runs[0]['real'].values())
    for k in ['real','short','long','sorted','per','hot','clamp16','fix64','per64','sorted64']:
        w=np.array([tot(d,k) for d in runs]); f=np.array([tot(d,k+'@fresh') for d in runs]); out=sum(v[3] for v in runs[0][k].values())/1e6
        print(f'  {k:9s} out {out:6.1f} MB  warm {np.median(w):6.2f}  fresh {np.median(f):6.2f}  fresh-warm {np.median(f-w):6.2f} ms = {np.median(f-w)/out:5.3f} ns/B')
    # transfer of a control-flow change real->sorted (same bytes)
    g_w=np.array([tot(d,'real')-tot(d,'sorted') for d in runs]); g_f=np.array([tot(d,'real@fresh')-tot(d,'sorted@fresh') for d in runs])
    print(f'  real->sorted (same bytes): warm gain {np.median(g_w):.2f} ms, fresh gain {np.median(g_f):.2f} ms, fresh/warm {np.median(g_f/g_w):.2f} (min {np.min(g_f/g_w):.2f} max {np.max(g_f/g_w):.2f})')
    g_w=np.array([tot(d,'real')-tot(d,'per') for d in runs]); g_f=np.array([tot(d,'real@fresh')-tot(d,'per@fresh') for d in runs])
    print(f'  real->per    (same bytes): warm gain {np.median(g_w):.2f} ms, fresh gain {np.median(g_f):.2f} ms, fresh/warm {np.median(g_f/g_w):.2f}')
