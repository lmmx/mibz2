#include "solve.hpp"
#include <sstream>
using namespace incoming;
namespace{
int tests=0;
std::string run(const Column&c,int id,const std::string&choices){
    Dense d(c);Bytes ref;
    int x=c.primary;
    do{ref.push_back(d.f[x]);x=d.psi[x];}while(x!=c.primary);
    std::ostringstream o;
    for(char k:choices){
        Solve a(c,k);auto n=a.go();const auto&z=a.z;
        if(n!=d.period||a.out!=ref){
            std::cerr<<"wrong "<<id<<' '<<k<<' '<<c.n<<' '<<c.primary<<'\n';
            std::abort();
        }
        if(id<0){tests++;continue;}
        assert(n==c.n);
        o<<id<<','<<k<<','<<c.n<<','<<a.surface.v.size()<<','<<z.asks<<','<<z.ready<<','<<z.chf<<','<<z.check<<','<<z.stored<<','<<z.issued<<','<<z.cover
           <<','<<z.saved<<','<<z.released<<','<<z.maxopen<<','<<a.wire.c.maxdeep<<','<<z.hits<<','<<z.hitbytes<<','<<z.one<<','<<a.wire.c.raw<<','<<a.wire.c.ask<<','<<a.wire.c.entered<<','<<a.wire.c.resolved<<','<<a.wire.c.fresh<<','<<a.wire.c.fast<<','<<a.wire.c.wide<<','<<a.wire.c.fastwide<<','<<a.wire.c.covers<<','<<a.wire.c.chunks<<','<<a.wire.c.split<<','<<a.wire.c.pieces<<','<<a.wire.c.visible<<','<<a.wire.c.full<<','<<a.wire.c.mix<<','<<a.wire.c.delegated<<','<<a.wire.c.branches<<','<<a.wire.c.multi<<','<<a.wire.c.newempty<<','<<a.wire.c.newfull<<','<<a.wire.c.newmixed<<','<<a.wire.c.over<<','<<a.wire.c.deep<<','<<a.wire.c.noowner<<','<<a.wire.c.late<<','<<a.wire.c.repairs<<','<<a.wire.c.changed<<','<<a.wire.c.fromend<<'\n';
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
    std::cout<<"i,k,n,r,calls,push,depth,lookup,stored,issued,space,delay,released,peakDelay,maxdeep,hits,bytes,one,raw,ask,entered,resolved,fresh,fast,wide,fastwide,covers,chunks,split,pieces,visible,full,mix,delegated,branches,multi,newempty,newfull,newmixed,over,deep,noowner,late,repairs,changed,fromend\n";
    for(auto&s:out)std::cout<<s;
}
