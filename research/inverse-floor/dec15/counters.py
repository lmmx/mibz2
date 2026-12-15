"""Can we use the PMU for user cycles on this VM? x86-64 Linux self only."""
import ctypes as c,os,platform
assert platform.machine()=='x86_64'
class Perf(c.Structure):
    _fields_=[('typ',c.c_uint32),('size',c.c_uint32),('config',c.c_uint64),('period',c.c_uint64),('sample',c.c_uint64),('format',c.c_uint64),('flags',c.c_uint64),('pad',c.c_uint64*2)]
p=Perf(0,c.sizeof(Perf),0,0,0,0,(1<<5)|(1<<6))
r=c.CDLL(None,use_errno=True).syscall(298,c.byref(p),0,-1,-1,0)
print('perf_event_open USER CPU_CYCLES',r,os.strerror(c.get_errno()))
if r>=0:os.close(r)
