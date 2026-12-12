from pathlib import Path
import sys
p=Path(sys.argv[1])
s=(p/'lazy.hpp').read_text().replace('#include "joined.hpp"', '#include "queue.hpp"').replace('namespace lazy','namespace holes')
s=s.replace('template<u Mode,bool Count>struct Sweep{','template<u Method,bool Count>struct Direct{ static constexpr u Mode=2;')
s=s.replace('Encode env;Late late;', 'Encode env;Loan<Method,Count> late;')
s=s[:s.index('        u first=late.seed')]+'''        while(until>at){
            auto n=std::min(until-at,8u);
            wide v=late.read(at,n);
'''+s[s.index('            s.z[0]=plus'):]
s=s.replace('            first+=n;\n','')
s=s.replace('late.add(v.a,v.times);', 'late.add(h,v.a,v.times);')
s=s.replace('late.recent(len)','len?late.read(h-len,len):0')
s=s.replace('late.recent(v.length)','v.length?late.read(h-v.length,v.length):0')
s=s.replace('late.request(fields(v),v.length);','late.request(h,fields(v),v.length);')
s=s.replace('assert(!ready);flush();', 'assert(!ready);flush();late.flush();')
s=s[:s.index('    void audit(')]+'''};
}
'''
assert 'late.seed' not in s and 'recent(' not in s
(p/'direct.hpp').write_text(s)
