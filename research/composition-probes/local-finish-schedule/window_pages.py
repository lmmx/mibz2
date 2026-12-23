import subprocess,re,ctypes,statistics as S
ctypes.CDLL(None).prctl(41,1,0,0,0)
for f in ('c/x4.bz2','c/distinct.bz2','c/text.bz2'):
  for win in ('4','2','1'):
    v=[]
    for _ in range(3):
      o=subprocess.run(['tgt/release/examples/lfs_calls',f,'10','0','1',win],capture_output=True,text=True).stdout
      v.append([float(x) for x in re.search(r'bufs (\d+).*rest ([\d.]+) ([\d.]+) ms.*beyond-output (-?\d+)',o).groups()])
    print(f,'w10 window/worker',win,'bufs, post-join ms, call ms, pages beyond output:',[S.median(c) for c in zip(*v)])
