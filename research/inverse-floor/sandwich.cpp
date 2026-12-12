#include "sandwich.hpp"
using namespace sandwich;
struct Prep{
    Widths w;Index idx;Limit g;Dual d;Lattice low;
    Bracket b;std::ofstream out;
    u budget=184065,total=0,small=0;
    void run(u i,const Block&z,const Lap&l){
        idx.set(from(z));u a=(z.n+39)/40;
        g.split(idx,a,1,w);
        d.load(w,1,z.l,l.psi,a);
        auto v=d.solve(1);d.verify(w,1,z.l,l.psi,v);
        low.solve(d);low.lattice(d);
        // Sizes are at most two. Once room for a two is gone, take
        // one first singleton from the next block still permitting it.
        u count=0;
        for(auto k:low.part){
            assert(k<=2);if(k>budget)break;
            count+=k;budget-=k;
        }
        for(u j=0;j<count;j++)d.row[low.nodes[j]].depth=1;
        v.count-=count;v.removed+=count;
        d.verify(w,1,z.l,l.psi,v);total+=v.cuts;small+=count;
        // Restore the max-flow residual marks before the next solve.
        for(u j=0;j<count;j++)d.row[low.nodes[j]].depth=0;
        auto r=d.solve(3);d.verify(w,1,z.l,l.psi,r);
        low.solve(d);low.lattice(d);
        auto h=d.solve(4);d.verify(w,1,z.l,l.psi,h);
        b.inspect(i,z,l,w,d,low,h);
        b.save(out);
        auto f=b.f;
        std::cout<<i;
        for(u x:{count,v.cuts,f.m,f.lo,f.hi,f.fine,f.coarse,f.ones,f.unary,f.due})std::cout<<'\t'<<x;
        std::cout<<'\n';
    }
};
int main(int argc,char**argv){
    assert(argc==3);
    Prep e;e.out.open(argv[2],std::ios::binary);
    std::cout<<"i\tmoved\tcuts\tm\tlo\thi\tfine\tcoarse\tside\tunary\tchild\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){e.run(i,z,l);});
    assert(!e.budget&&e.total+e.small==2635698);
    std::cerr<<"achieved and certified for 999/1000 "<<e.small<<" moved "<<e.total<<" splits\n";
}
