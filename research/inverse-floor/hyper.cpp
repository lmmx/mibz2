#include "hyper.hpp"
namespace groupcuts{
struct One{
    Engine d;
    Limit g;
    Index idx;
    Widths w;
    void run(u i,const Block&z,const Lap&l){
        idx.set(from(z));u a=(z.n+39)/40;
        g.split(idx,a,1,w);d.build(z,l,w,a);
        for(u p=1;p<=128;p*=2){
            auto t=d.solve(p);d.check(z,l,w,t);
            std::cout<<i;
            for(u k:{p,d.k+a,t.loss,t.mixed,t.cuts,t.bound,t.phases,t.max})std::cout<<'\t'<<k;
            std::cout<<'\t'<<t.touched<<'\n';
        }
    }
};
}
int main(int argc,char**argv){
    assert(argc==3);groupcuts::One t;unsigned lane=std::atoi(argv[2]);
    std::cout<<"i\tp\tstart\tloss\tmixed\tcuts\tdual\trounds\tdeep\tvisited\n";
    payload::each(argv[1],[&](auto i,const auto&z,const auto&l,const auto&){if(i%3+1==lane)t.run(i,z,l);});
}
