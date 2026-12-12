#include "variable.hpp"
using namespace variable;
// An uncharged trace only to audit the programs, not an input
// to naming. The mask itself is still a grant.
void describe(const BlockPlan&p,const Repair&r,Spectrum&s){
    s.n=p.k;s.label.assign(p.k,-1);s.positions.clear();
    V<u> at(p.n,~0u);auto x=p.primary;
    for(u j=0;j<p.k;j++){assert(at[x]==~0u);at[x]=j;x=p.to(x);}
    assert(x==p.primary);
    for(u h:r.requested){
        auto g=p.list(h);g.order();Slot line{};reorder::Hidden f;
        f.write(g,line);
        if(f.explicit_bits(f.prefix)<=f.bits())continue;
        for(u i=0;i<f.t;i++){
            if(f.offset[i]+1==f.offset[i+1])continue;
            u z=s.positions.size();s.positions.emplace_back();
            for(u j=f.offset[i];j<f.offset[i+1];j++){
                auto a=at[g.a[j].id];
                assert(a<p.k&&s.label[a]<0);s.label[a]=int(z);s.positions[z].push_back(a);
            }
        }
    }
}
int main(int argc,char**argv){
    assert(argc==4);
    std::ifstream source(argv[1],std::ios::binary),phase(argv[2],std::ios::binary);
    std::ofstream grant(argv[3],std::ios::binary);
    Phase p;factor::Source base;BlockPlan plan;Repair r;
    r.bins=r.saving=true;
    Spectrum s;Variables v;
    std::cout<<"i\tn\tk\tinitial\tgroups\told\tpow\tobs\tties\tarcs\tblocked\tdepth\tinvalid\n";
    for(u i=0;i<431;i++){
        p.load(phase);base.load(source,i);plan.load(p,base);
        r.run(plan,true);
        assert(!r.unpaid&&r.changes.empty());
        describe(plan,r,s);
        if(!s.positions.empty())v.make(s,2);
        for(u power:{1u,2u}){
            u a=0;while(!s.positions.empty()&&a<v.pairs.size()&&v.pairs[a].p<power)a++;
            u b=a;while(!s.positions.empty()&&b<v.pairs.size()&&v.pairs[b].p==power)b++;
            for(u obs=0;obs<2;obs++){
                Outcome z;
                if(!s.positions.empty())z=v.solve(s,a,b,power,obs,true);
                else z.depth=0;
                std::cout<<i;
                for(u x:{plan.n,plan.k,plan.initial,u(s.positions.size()),r.terminal,power,obs,z.ties,z.arcs,z.blocked,z.depth,z.invalid})
                    std::cout<<'\t'<<x;
                std::cout<<'\n';
            }
        }
        Bytes bits((plan.n+7)/8);
        for(u j=0;j<plan.n;j++)if(plan.d[j])bits[j/8]|=1u<<(j%8);
        grant.write((const char*)&plan.n,4);grant.write((const char*)bits.data(),bits.size());
    }
    assert(grant&&source.peek()==EOF&&phase.peek()==EOF);
}
