#include "extremes.hpp"
using namespace extremes;
struct Experiment{
    Widths w;
    Index idx;
    Limit g;
    Dual d;
    Lattice lat;
    void run(u i,const Block&z,const Lap&l){
        idx.set(from(z));
        u a=(z.n+39)/40;g.split(idx,a,1,w);
        d.load(w,1,z.l,l.psi,a);
        for(u p=1;p<=4;p++){
            auto v=d.solve(p);d.verify(w,1,z.l,l.psi,v);
            lat.solve(d);lat.lattice(d);
            u peak=0,small=0;
            for(u k:lat.part){peak=std::max(peak,k);small+=k==p;}
            u more=lat.active.size(),mass=0,cuts=0;
            auto keep=[&](u x){return w.budget[x]>1&&!lat.side[x];};
            for(u x=0;x<z.n;x++){
                if(keep(x)){mass++;assert(x<a||keep(l.psi[x]));}
                if(x>a)cuts+=z.l[x]==z.l[x-1]&&keep(x-1)!=keep(x);
            }
            assert(mass+more==v.count&&cuts*p+more==p*v.cuts);
            u first=lat.part.empty()?0:lat.part.front(),last=lat.part.empty()?0:lat.part.back();
            std::cout<<i;
            for(u k:{p,d.full,v.removed,v.cuts,more,cuts,u(lat.part.size()),peak,small,first,last})std::cout<<'\t'<<k;
            std::cout<<'\n';
        }
    }
};
int main(int argc,char**argv){
    assert(argc==2);
    Experiment e;
    std::cout<<"i\tp\tstart\tlow\tcuts\tmore\tfew\tcomponents\tpeak\tsmall\tfirst\tlast\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){e.run(i,z,l);});
}
