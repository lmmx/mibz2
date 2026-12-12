#include "shorten.hpp"
using namespace shorten;
int main(int argc,char**argv){
    assert(argc==4||argc==5);
    std::ifstream source(argv[1],std::ios::binary),phase(argv[2],std::ios::binary);
    std::ofstream grant(argv[3],std::ios::binary);
    Phase p;factor::Source base;BlockPlan plan;Repair repair;Paths model;
    if(argc==5){repair.bins=true;repair.saving=argv[4][0]=='s';}
    std::cout<<"i\tn\tinitial\tk\tadded\tsweeps\tone\ttwo\tprefix\twhole\tcycles\tbad\tterminal\torders\tdepth\tm1\tm2\twork\n";
    for(u i=0;i<431;i++){
        p.load(phase);base.load(source,i);plan.load(p,base);
        repair.run(plan);auto&r=repair;
        auto&c=model.kept;c.rows.clear();c.n=c.offers=0;c.lines=plan.L;
        u pos=0,x=plan.primary;
        while(pos<plan.n){
            assert(x==p.rank[pos]&&plan.d[x]);
            c.see(x>>4,true);
            pos+=plan.d[x];x=plan.to(x);
        }
        assert(pos==plan.n&&x==plan.primary&&c.n==plan.k);
        auto a=model.optimal(c,512),b=model.optimal(c,4096),work=4*plan.k+8*a+24*b;
        std::cout<<i;
        for(auto n:{plan.n,plan.initial,plan.k,plan.k-plan.initial,r.sweeps,r.one,r.two,r.prefix,r.whole,
            r.cycles,r.unpaid,r.terminal,u(r.requested.size()),r.orders.depth,a,b,work})std::cout<<'\t'<<n;
        std::cout<<'\n';
        for(auto h:r.stuck){
            auto g=plan.list(h);g.order();factor::Alphabet d;d.read(g);
            std::cerr<<i<<'\t'<<h<<'\t'<<g.k<<'\t'<<d.t<<'\t'<<d.bits()<<'\t'<<std::bit_width(d.variants)-1;
            for(u j=0;j<d.t;j++)std::cerr<<" ["<<d.len[j]<<','<<d.literal[j]<<','<<d.offset[j+1]-d.offset[j]<<']';
            std::cerr<<'\n';
        }
        Bytes bits((plan.n+7)/8);
        for(u j=0;j<plan.n;j++)if(plan.d[j])bits[j/8]|=1u<<(j%8);
        grant.write((const char*)&plan.n,4);grant.write((const char*)bits.data(),bits.size());
    }
    assert(grant&&source.peek()==EOF&&phase.peek()==EOF);
}
