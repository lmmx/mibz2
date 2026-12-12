from pathlib import Path
import sys
s=Path('../width_choice/price.cpp').read_text().replace('#include "local.hpp"','#include "bare.hpp"\n#include "lazy.hpp"').replace('using namespace local;','using namespace lazy;')
s=s[:s.index('    Early<1>')]+'''    Compiler<true> four;
    Sweep<0,false> eight;
    Sweep<1,false> short8;
    Sweep<2,false> sixteen;
    NoCheck short16;
'''+s[s.index('    std::array<Bytes'):]
s=s.replace('d.construct(false);','d.build(false);')
s=s.replace('assert(d.verify(side,z.crc));','if constexpr(!std::is_same_v<T,NoCheck>){assert(d.verify(side,z.crc));}else assert(arm==4);')
s=s[:s.index('        auto&b=')]+'''        auto&b=d.late;
'''+s[s.index('        auto t=Clock'):]
s=s.replace('fold[arm]+=observe(b,loans[arm],side,l.decoded);','''Program q;q.seg=b.seg;
        fold[arm]+=observe(q,loans[arm],side,l.decoded);''')
s=s.replace('178432','2042772')
Path(sys.argv[1]+'/price.cpp').write_text(s)
