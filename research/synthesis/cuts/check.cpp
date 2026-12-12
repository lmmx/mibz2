#include "reduce.hpp"
#include <iostream>
using namespace cuts;
int main(int argc,char**argv) {
    int tests=0,large=0,valid=0,full=0,rounds=0;
    auto run=[&](int id,const Column& c){
        Dense ref(c);
        ++tests;
        bool one=ref.period==c.n;
        full+=one;
        auto want=ref.scalar(c.primary);
        auto z=project(c,counts(c));
        if(one) assert(z.unfinished==!want);
        if(one && want)++valid;
        if(id>=0) {
            assert(one && want);
            Bytes gold=file(stem(argv[1],id)+".block");
            gold.erase(gold.begin(),gold.begin()+4);
            assert(*want==gold && crc(*want)==crc(gold));
        }
        // Short orbits use an independent finite fallback; only the
        // rejection path is certified here for those systems.
        State a,b;Work h;
        a.first(c,one ? z.edits:vector<Patch>());
        Bytes result;
        for(int i=0;i<=16;++i) {
            bool ok=a.render(result);++rounds;
            assert(one==ok);
            if(one && want) {assert(result==*want);if(id>=0)assert(crc(result)==crc(*want));}
            if(i==16) break;
            Counters t;
            int status=h.apply(a,b,t);
            if(status<0) {assert(!one);break;}
            if(!status)break;
            assert(t.letters+t.copy==long(b.bank.size()));
            assert(t.nodes-t.ties+t.active==long(b.a.size()));
            assert(t.nodes*2-t.ties==t.overlaps);
            if(id>=0 && c.n>=450000) {
                std::cout<<id<<','<<i<<','<<a.n<<','<<t.nodes<<','<<t.active<<','<<t.overlaps
                         <<','<<t.letters<<','<<t.copy<<','<<t.leaves<<','<<t.branches<<','<<t.maxdepth
                         <<','<<b.n<<','<<b.a.size()<<','<<b.bank.size()<<'\n';
            }
            std::swap(a,b);
        }
        large+=c.n>=450000;
    };
    diag::synthetic([&](const Column& c){run(-1,c);});
    std::cerr<<tests<<" synthetic full "<<full<<" finite "<<valid<<" levels "<<rounds<<'\n';
    if(argc>1){
        std::cout<<"block,d,n,r,active,overlaps,letters,copy,leaves,branches,depth,w,pieces,bank\n";
        for(int i=0;i<431;++i)run(i,read(stem(argv[1],i)));
    }
    std::cerr<<tests<<" total large "<<large<<" full "<<full<<" finite "<<valid<<" levels "<<rounds<<'\n';
}
