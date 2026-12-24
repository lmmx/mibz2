import sys, time, resource
sys.path.insert(0,'.')
import stair as S, blocks as B
t=time.time(); b=B.load(1); print('load',time.time()-t, resource.getrusage(resource.RUSAGE_SELF).ru_maxrss//1024,'MB', flush=True)
c,e,a,l=S.build(b); print('build',time.time()-t,len(c),len(e), resource.getrusage(resource.RUSAGE_SELF).ru_maxrss//1024,'MB',flush=True)
st,o=S.sim(c,e,a,l,exact_cache=True); print('p10',time.time()-t,st, resource.getrusage(resource.RUSAGE_SELF).ru_maxrss//1024,'MB',flush=True)
