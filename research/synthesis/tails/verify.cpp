#ifndef CELL
#define CELL 32
#endif
#include "solve.hpp"
#include <sstream>
using namespace fixed_end;
namespace{
int tests=0;
std::string run(const Column&c,int id,const std::string&choices){
    Dense d(c);Bytes ref;
    int x=c.primary;
    do{ref.push_back(d.f[x]);x=d.psi[x];}while(x!=c.primary);
    std::ostringstream o;
    for(char k:choices){
        Solve<CELL> a(c,k);auto n=a.go();const auto&z=a.z;
        if(n!=d.period||a.out!=ref){
            std::cerr<<"wrong "<<id<<' '<<k<<' '<<c.n<<' '<<c.primary<<'\n';
            std::abort();
        }
        if(id<0){tests++;continue;}
        assert(n==c.n);
        o<<id<<','<<k<<','<<c.n<<','<<a.surface.v.size()<<','<<z.asks<<','<<z.ready<<','<<z.chf<<','<<z.check<<','<<z.stored<<','<<z.issued<<','<<z.cover
           <<','<<z.saved<<','<<z.released<<','<<z.maxopen<<','<<CELL<<','<<z.hits<<','<<z.hitbytes<<','<<z.one<<','<<a.wire.c.parts<<','<<a.wire.c.full<<','<<a.wire.c.partial<<','<<a.wire.c.refined<<','<<a.wire.c.cover<<','<<a.wire.c.pages<<','<<a.wire.c.cells<<','<<a.wire.c.built<<','<<a.wire.c.written<<','<<a.wire.c.terms<<','<<a.wire.c.delegated<<','<<a.wire.c.raw<<','<<a.wire.c.ask<<','<<a.wire.c.rawhit<<','<<a.wire.c.fast<<','<<a.wire.c.fastwide<<','<<a.wire.c.fresh<<','<<a.wire.c.freshwide<<','<<a.wire.c.test<<','<<a.wire.c.checked<<','<<a.wire.c.indirect<<','<<a.wire.c.zoom<<','<<a.wire.c.slot<<','<<a.wire.c.slots<<','<<a.wire.c.local<<','<<a.wire.c.landing<<','<<a.wire.c.potential<<','<<a.wire.c.skip<<','<<a.wire.c.surprise<<','<<a.wire.c.duplicate<<','<<a.wire.c.saved<<'\n';
    }
    return o.str();
}
}
int main(int argc,char**argv){
    if(argc<2)return 2;
    int n=argc>2?std::atoi(argv[2]):431;
    std::string choices=argc>3?argv[3]:"JIRM";
    diag::synthetic([&](const Column&c){run(c,-1,choices);});
    std::cerr<<"synthetic "<<tests<<'\n';
    vector<std::string> out(n);
    #pragma omp parallel for schedule(dynamic)
    for(int i=0;i<n;i++){
        out[i]=run(read(stem(argv[1],i)),i,choices);
        if(i%50==0)std::cerr<<i<<'\n';
    }
    std::cout<<"i,k,n,r,calls,push,depth,lookup,stored,issued,space,delay,released,peakDelay,size,hits,bytes,one,parts,full,partial,refined,cover,pages,cells,built,written,terms,delegated,raw,ask,rawhit,fast,fastwide,fresh,freshwide,test,checked,indirect,zoom,slot,slots,local,landing,potential,skip,surprise,duplicate,saved\n";
    for(auto&s:out)std::cout<<s;
}
