#include "execute.hpp"
#include <omp.h>
#include <sstream>
using namespace provisional;
std::string verify(const Delivery&d,u block,bool all){
    Demand a;overlap(d,a);
    std::ostringstream out;
    provisional::Choice q[]={
        {'E',16,0},{'D',8,4096},{'K',8,4096},{'X',1,4096},
        {'P',1,4096,false},{'M',1,0,false,true},
        {'A',1,4096,false,true,1},{'C',1,0,false,true,2},
        {'F',1,0,false,true,3},{'H',8,4096,false,true},
        {'O',1,0,false,true,4},{'B',1,0,false,true,5},{'Z',1,0,false,true,6},
    };
    for(u k:{2,4}){
        if(!all&&k==4)continue;
        Link z;assert(!z.bind(d,k));
        Clock t(d,a,k);
        Cover base(d,t,k);
        Given g(d,a,t,z,k);
        for(auto &choice:q){
            if(k==4&&choice.extra>=2)continue;
            provisional::Run r(g,choice);
            r.run(true);
            assert(r.bill.lead>=base.lazy.lead);
            if(choice.tag=='E')assert(r.bill.lead==base.eager.lead&&!r.patch);
            out<<block<<','<<d.m<<','<<d.active<<','<<k<<','<<choice.tag<<','<<base.lazy.lead<<','<<g.extras
                <<','<<r.bill.lead<<','<<r.bill.at<<','<<r.patch<<','<<r.bytes<<','<<r.holes<<','<<r.peak
                <<','<<r.partial<<','<<r.near<<','<<r.firsthard<<','<<r.chard<<','<<r.hardplus<<','<<r.noreal
                <<','<<r.upgrades<<','<<r.purchased<<','<<r.longest<<','<<r.viol<<','<<r.last<<','<<r.firstsafe
                <<','<<r.after<<','<<r.stop<<','<<r.fold<<'\n';
        }
    }
    return out.str();
}
int main(int argc,char**argv){
    if(argc<2)return 2;
    std::ifstream input(argv[1],std::ios::binary);
    std::cout<<"b,m,f,k,tag,lazy,excess,lead,when,patch,bytes,holes,peak,partial,near,ordered,hard,worst,dummy,upgrades,advance,chain,viol,last,safe,after,stop,fold\n";
    u size=argc>2?std::atoi(argv[2]):431;
    for(u b0=0;b0<size;b0+=8){
        u n=min(8u,size-b0);
        V<Delivery> blocks(n);V<std::string> ans(n);
        for(u i=0;i<n;i++){
            auto&d=blocks[i];
            d.load(input,b0+i);d.charge(512,8);d.charge(4096,24);
        }
        #pragma omp parallel for schedule(dynamic)
        for(u i=0;i<n;i++)ans[i]=verify(blocks[i],b0+i,argc<=3);
        for(auto&s:ans)std::cout<<s;
        std::cerr<<b0+n<<'\n';
    }
}
