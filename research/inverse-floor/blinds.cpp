#include "blinds.hpp"
using namespace blinds;
int main(int argc,char**argv){
    assert(argc==2);
    std::cout<<"block\tn\tk\twindows\tqualify\tclasses\tvariants\tcommon\tsafe\trotatable\tfirst\tbits\tcap_bits\t2\t3\t4\t5\t6\n";
    Basis r;Choice c;V<u> accepts;
    each(argv[1],[&](u id,const Block&z,const Lap&,const Bytes&){
        r.build(z.l,z.symbol);
        for(u size:sizes){
            std::array<u,7> bins{};
            u windows=0,qualified=0,amb=0,variants=0,common=0,rotatable=0,first=inf;
            double bits=0,bounded=0;accepts.clear();
            for(u j=0;j+size<z.symbol.size();j+=size){
                windows++;
                c.classify(z,j,r.where[j],std::span(z.symbol).subspan(j,size));
                u h=c.items.size();
                qualified+=h>0;
                if(h<2)continue;
                amb++;variants+=h;c.check(z);
                if(!c.common(z.p,r.f,z.l))continue;
                common++;
                if(!c.safe(z.l,r.lf))continue;
                rotatable+=c.cyclic();first=std::min(first,j);
                bits+=std::log2(h);accepts.push_back(h);bins[h]++;
            }
            for(u k=0;k<64&&k<accepts.size();k++)bounded+=std::log2(accepts[accepts.size()-1-k]);
            std::cout<<id;
            for(auto v:{z.n,size,windows,qualified,amb,variants,common,u(accepts.size()),rotatable,first})std::cout<<'\t'<<v;
            std::cout<<'\t'<<bits<<'\t'<<bounded;
            for(u i=2;i<=6;i++)std::cout<<'\t'<<bins[i];
            std::cout<<'\n';
        }
    });
}
