#include "avoidance.hpp"
using namespace avoidance;
struct Purity{
    Widths w;Limit worker;Index idx;
    Solution claim;
    Images g;
    void trial(u i,const Block&z,const Lap&l){
        auto q=from(z);idx.set(q);
        u a=(z.n+39)/40;
        worker.split(idx,a,1,w);
        for(u v:w.budget)assert(v>=1);
        for(u t=0;t<2;t++){
            g.reset(q,a,t);g.check(l);
            for(u h:{1u,2u,4u,8u,16u}){
                auto p=claim.solve(g,w,l,h);
                std::cout<<i;
                if(t)assert(p.weak&&p.strict);
                for(u v:{z.n,a,t,h,g.cuts,p.initial,p.first,p.kept,p.full,p.partial,p.firstcuts,p.lastcuts,p.runs,p.adj,u(p.weak),u(p.strict)})std::cout<<'\t'<<v;
                std::cout<<'\n';
            }
        }
    }
};
int main(int argc,char**argv){
    assert(argc==2);
    Purity p;
    std::cout<<"i\tn\ta\tsplit\th\textra\tinitial\tfirst\tweak\tstrong\tmixed\tcuts\tweakcuts\twhole\tedges\tlegalweak\tlegalstrong\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){p.trial(i,z,l);});
}
