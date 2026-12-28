from mem4 import *
open(F+'pads-grow.bz2','wb').write(b''.join(stream(9,[lambda w,i=i: block(w,small,10+i*3,400_000)]) for i in range(40)))
open(F+'pads-same.bz2','wb').write(b''.join(stream(9,[lambda w,i=i: block(w,small,200,400_000)]) for i in range(40)))
open(F+'empties.bz2','wb').write(e*72000)
a=stream(9,[lambda w: block(w,bytes(range(256))+b'x'*3)]); b=stream(9,[lambda w: block(w,small)])
open(F+'turns-590.bz2','wb').write((a+e*590+b+e*590)*60)
open(F+'claims-turns.bz2','wb').write((a+stream(9,[lambda w: block(w,small,1000,66000)]))*60)
