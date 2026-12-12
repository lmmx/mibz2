from pathlib import Path
import sys
d=Path(__file__).resolve().parent
w=Path(sys.argv[1])
s=(w/'proof.hpp').read_text()
s=s[s.index('    void walk(u tail)'):s.index('    void audit(')]
def sub(a,b):
    global s
    assert s.count(a)==1,(a,s.count(a))
    s=s.replace(a,b)
sub('memo(m,algebra.norm(C::diff(s,frames.back()),z.top));','''if constexpr(Audit)obs.closed(z.id,z.top,m.length);
                close(m,z.top,algebra.norm(C::diff(s,frames.back()),z.top)[0]);''')
sub('for(auto&b:books)b.seg','book.seg')
sub('assert(t.donor!=active);','assert(t.mass||t.donor!=active);')
sub('if(t.donor!=inf){','if(t.mass){')
sub('t.donor+t.length<=h&&','')
sub('assert(extra.size()==(K>1?env.c.frames:0));','')
sub('books[0].seg','book.seg')
(w/'local.hpp').write_text('#include <bit>\n'+(d/'close.hpp').read_text()+s+(d/'audit.inc').read_text())
