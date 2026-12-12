from pathlib import Path
import sys
# D's assignment logic is unchanged. The source of the desired addresses is now variable.
p=Path(sys.argv[1]);w=Path(sys.argv[2])
def patch(t,x,y):
    assert t.count(x)==1,(x,t.count(x))
    return t.replace(x,y)
s=(p/'rebind.hpp').read_text()
s=patch(s,'u bind(const Delivery& d, u k)','u bind(const Delivery& d, const V<u>& owner)')
s=patch(s,'d.cursor[(i+k)%d.m]','d.cursor[(owner[i]+1)%d.m]')
(w/'shift.hpp').write_text(s)
(w/'dispatch.hpp').write_text(patch((p/'model.hpp').read_text(),'#include "rebind.hpp"','#include "shift.hpp"'))
