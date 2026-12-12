#include "switches.hpp"
using namespace switches;
int main(int argc,char**argv){
    assert(argc==2);Hidden h,k;Render r;
    std::cout<<"block\tn\tbytes\tlocal\tcommon\tsafe\tadjacent\tsibling\tpairs\tsibheld\tslots\tmaxspan\tshort\tshortmass\tempty\tstart\tbits\tleft\tright\n";
    each(argv[1],[&](u id,const Block&z,const Lap&l,const Bytes&){
        auto side=h.project(z,z.symbol,96,true);assert(h.reconstruct(side)==z.symbol);
        auto zero=k.project(z,h.known,96,false);
        assert(k.known==h.known&&k.pairs==h.pairs&&zero==Bytes(side.size(),0));
        r.make(z.used,z.p,k.known,k.pairs);
        Tape pos;r.take(side,l.decoded,z.crc,pos);
        assert((z.n>450000)==(side.size()==96));
        Tape opp=h.known;u small=0,left=0,right=0,mid=l.decoded.size()/2;
        for(auto p:h.pairs){
            p.flip(opp);small+=p.sibling(z,h.known);
            left+=std::max(l.before[p.x],l.before[p.x+1])<mid;
            right+=std::min(l.before[p.x],l.before[p.x+1])>=mid;
        }
        assert(k.project(z,opp,96,false)==Bytes(side.size(),1)&&k.known==h.known&&k.pairs==h.pairs);
        u first=side.empty()?z.end:z.bits[h.pairs[0].j];
        std::cout<<id<<'\t'<<z.n<<'\t'<<l.decoded.size();
        for(auto v:{h.eligible,h.common,h.safe,h.shortcuts,h.equal,u(side.size()),small,
            u(r.root.size()),r.maxspan,r.shorts,r.shortmass,r.empty,first-z.beg,z.end-z.beg,left,right})
            std::cout<<'\t'<<v;
        std::cout<<'\n';
    });
}
