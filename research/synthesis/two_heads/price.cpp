#include "plan.hpp"
using namespace tworeg;
using namespace policy;
int main(int argc,char **argv){
    if(argc!=2)return 2;
    std::ifstream input(argv[1],std::ios::binary);
    Delivery d;Demand a;
    std::cout<<"block,visits,lines,mode,seed,finish,hot,lazy,eager,early,flips,peak,width,states,trials,exact\n";
    for(U i=0;i<431;i++){
        d.load(input,i);
        d.charge(512,8);d.charge(4096,24);
        a.derive(d,d.ticks);
        Layout l(d);
        auto g=earliest(d.ticks);Time soon(d,a,g);
        auto row=[&](char k,const B &s,U start,const Answer *z=nullptr){
            Time t(d,a,s);
            Record v(d,l,t,s);
            for(U j=0;j<d.m;j++)assert(t.issue[j]>=soon.issue[j]&&t.free[j]>=soon.free[j]);
            if(start)assert(v.prepared.lead<=start);
            if(z)assert(t.finish==z->finish);
            std::cout<<i<<','<<d.m<<','<<l.f<<','<<k<<','<<start<<','<<t.finish
                <<','<<v.delivered.lead<<','<<v.sparse.lead<<','<<v.prepared.lead<<','<<v.e512<<','<<v.flips<<','<<t.pending
                <<','<<(z?z->width:0)<<','<<(z?z->reached:0)<<','<<(z?z->attempts:0)
                <<','<<(soon.issue==t.issue)<<'\n';
        };
        row('N',B(d.m,0),0);
        row('S',B(d.m,1),0);
        row('G',g,0);
        U base=seed(d,soon.free);
        auto h=horizon(d,soon.free,base);
        row('R',recent(l.q,h),base);
        row('B',greatest(l.q,h),base);
        for(U w:{0,2048,8192}){
            auto hi=horizon(d,soon.free,base+w);
            auto x=best(l.q,hi,d.ticks,a.bytes);
            row(!w?'T':w==2048?'U':'V',x.s,base+w,&x);
        }
        Fixed f(d,l,soon);
        row('F',f.choice,f.least);
        assert(Time(d,a,f.choice).issue==soon.issue);
        if(i%30==0)std::cerr<<i<<'\n';
    }
}
