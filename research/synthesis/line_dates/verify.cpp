#include "policy.hpp"
using namespace launch;
int main(int argc,char**argv){
    if(argc<2)return 2;
    std::ifstream f(argv[1]);int arcs=0;
    std::cout<<"i,k,b,n,q,top,levels,changed,near,names,two,extra,blocked,excl,hit,joins,after,wlo,whi,wpeak,lo,hi,peak\n";
    for(int i=0;i<431;i++){
        Jobs a(f);assert(a.id==i);arcs+=a.arcs;
        for(int bias:{0,32})for(char k:std::string("DOHLEWPCSTRKABF")){
            Clock r;r.run(a,bias,k);
            Check t;t.score(a,bias,r);
            if(k=='O'||k=='H')assert(!t.hits&&!t.joins);
            if(k=='H')assert(!t.tardy);
            if(k=='D')assert(!r.moved&&r.top<=11);
            std::cout<<a.id<<','<<k<<','<<bias<<','<<a.size<<','<<a.q.size()<<','<<r.top<<','<<t.levels<<','<<r.moved<<','<<r.near<<','
                <<r.names<<','<<r.two<<','<<r.maxskip<<','<<r.blocks<<','<<r.forbidden<<','<<t.hits<<','<<t.joins<<','<<t.tardy<<','
                <<t.wlo<<','<<t.whi<<','<<t.wpeak<<','<<t.lo<<','<<t.hi<<','<<t.peak<<'\n';
        }
    }
    assert(arcs==2507784);
}
