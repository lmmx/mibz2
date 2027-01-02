# slice.py ROUNDS SLICE_NS WORKERS FILE: faults past the output, arms random, threads time-shared in SLICE_NS slices (0 = kernel default)
import subprocess,random,re,statistics as T,sys,ctypes,struct,os
S='/tmp/claude-0/s/453378708451/scratchpad/';C='/home/user/mibz2/corpora/'
A=sys.argv[5].split(',') if len(sys.argv)>5 else ('stock','v2','fp'); sl=int(sys.argv[2]); W=sys.argv[3]
libc=ctypes.CDLL(None,use_errno=True)
def pre():
    if sl:
        b=struct.pack('IIQiIQQQII',56,0,0,0,0,sl,0,0,0,0)
        r=libc.syscall(314,0,b,0)
        if r: os.write(2,b'fail\n')
random.seed(5);R={}
for r in range(int(sys.argv[1])):
    for a in random.sample(A,len(A)):
        o=subprocess.run([f'{S}tgt-b-{a}/release/r_{a}',C+sys.argv[4]+'.bz2',W,'2','q'],capture_output=True,text=True,preexec_fn=pre).stdout
        for c,l in enumerate(o.splitlines()): R.setdefault((c+1,a),[]).append(int(re.search(r'beyond (-?\d+)',l)[1]))
for k in sorted(R):
    b=R.get((k[0],'stock')); t=''
    if b and k[1]!='stock': d=[y-x for x,y in zip(b,R[k])]; t='less stock %.0f +- %.0f'%(T.mean(d),T.stdev(d)/len(d)**.5)
    print(sl,'W',W,*k,'median',T.median(R[k]),min(R[k]),max(R[k]),t)
