#include "plan.hpp"
#include "admissible.hpp"
using namespace policy;
using namespace tworeg;
int main(int argc,char**argv){
    if(argc!=2)return 2;
    Delivery d;Demand a;std::ifstream input(argv[1],std::ios::binary);
    std::cout<<"block,m,k,original,minlead,origins,now,at,lazy,early,ors,emin,f\n";
    for(U b=0;b<431;b++){
        d.load(input,b);d.charge(512,8);d.charge(4096,24);a.derive(d,d.ticks);Layout l(d);
        for(U k=0;k<2;k++){
            auto use=k?earliest(d.ticks):B(d.m,1);
            Time t(d,a,use);Record base(d,l,t,use);
            Constraints c(t.issue,d.ticks);
            B sel=lax(l.q,c);
            Time y(d,a,sel);Record bill(d,l,t,sel);
            assert(bill.prepared.lead<=base.prepared.lead);
            for(U i=0;i<d.m;i++)assert(y.issue[i]<=t.issue[i]);
            std::cout<<b<<','<<d.m<<','<<k<<','<<base.prepared.lead<<','<<bill.prepared.lead<<','<<base.flips<<','<<bill.flips<<','
                     <<bill.prepared.at<<','<<bill.sparse.lead<<','<<base.e512<<','<<bill.e512<<','<<bill.after<<','<<l.f<<'\n';
        }
    }
}
