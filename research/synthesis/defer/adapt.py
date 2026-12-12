from pathlib import Path
import sys
p=Path(sys.argv[1])
s=(p/'joined.hpp').read_text()
s=s[s.index('template<bool Joint>struct Compiler'):]
s='#pragma once\n#include "joined.hpp"\nnamespace lazy{\nusing namespace joined;\n'+s
def sub(a,b):
    global s
    assert s.count(a)==1,(a,s.count(a))
    s=s.replace(a,b)
sub('template<bool Joint>struct Compiler{','template<u Mode,bool Count>struct Sweep{ static constexpr bool Joint=true;')
sub('h=recovered=folded=issued=0;','h=recovered=folded=issued=0;reset();')
s=s[:s.index('    void issue(')]+Path('lazy.inc').read_text()+s[s.index('    void close('):s.index('    void request(')]+s[s.index('    void walk('):]
sub('auto a=open.back();open.pop_back();auto&p=env.p[a.id];','auto a=open.back();auto&p=env.p[a.id];')
sub('''                p.length=h-a.top;p.mass=c.paid-a.paid;p.to=x;
                close(p,a.top,frames.back().v);frames.pop_back();''','''                done(a.id,h-a.top,c.paid-a.paid,x);open.pop_back();''')
sub('frames.push_back({s.z[0]});c.depth=', 'c.depth=')
sub('proof[v.cut]=t.norm','assert(!ready);flush();if constexpr(Count)terms++;proof[v.cut]=t.norm')
(p/'lazy.hpp').write_text(s)
# A counterfactual retaining the same commands, with all CRC work omitted.
s=(p/'joined.hpp').read_text()
s=s[s.index('template<bool Joint>struct Compiler'):s.index('    bool verify(')]
sub('template<bool Joint>struct Compiler{','struct NoCheck{static constexpr bool Joint=true;')
sub('t.letter(s,h,v.a,v.times);','')
s=s[:s.index('    void close(')]+'''    void close(Stripe&v,u origin){
        if(v.length<=8){
            auto w=late.recent(v.length);v.donor=u(w>>32);v.cut=u(w);recovered++;
        }else{
            v.donor=Ticket::base(origin,v.length);v.cut=0;folded++;
        }
    }
    void request(const Stripe&v){
        late.request((wide(v.donor)<<32)|v.cut,v.length);
        issued+=v.length>8;
        h+=v.length;
    }
'''+s[s.index('    void walk('):]
sub('close(p,a.top,frames.back().v);frames.pop_back();','close(p,a.top);')
sub('frames.push_back({s.z[0]});','')
sub('auto start=s;','')
sub('proof[v.cut]=t.norm(C::diff(s,start),top)[0];return;', 'return;')
sub('frames.clear();proof.resize(env.order.size());late.reset(w.exact,proof.size());s={};','late.reset(w.exact,env.order.size());')
(p/'bare.hpp').write_text('#pragma once\n#include "joined.hpp"\nnamespace lazy{\nusing namespace joined;\n'+s+'};\n}\n')
