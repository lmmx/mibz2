#include "forecast.hpp"
int main(int argc,char**argv){
    using namespace diag;
    if(argc<2)return 2;
    std::cout<<"block,n,r,cost,penalty,taken,parts,v,e,contacts,retained,enter,extra,steps,parents,fullout,fullin,plain,holey,holes,successpieces,short64,words,mask,used,top\n";
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
        auto c=read(stem(argv[1],i));
        for(int price:{-4,-16,-32,1,2,4,8,12,16,24,32,48,64,128}){
            groups::Plan a;a.load(c,price);
            for(int cost:{0,8}){
                if(cost&&price<0)continue;
                auto p=a;groups::Contacts r(p);
                r.form();r.choose(cost);
                auto s=r.s;
                std::cout<<i<<','<<c.n<<','<<c.runs.size()<<','<<price<<','<<cost<<','<<p.mass<<','<<p.chunks.size()<<','<<p.g.size()<<','<<r.e.size()<<','<<r.z.size()<<','<<c.n-p.mass<<','<<s.enter<<','<<s.extra<<','<<c.n-s.joins<<','<<s.success<<','<<s.cont<<','<<s.land<<','<<s.plain<<','<<s.holey<<','<<s.misses<<','<<s.pieces<<','<<s.short64<<','<<s.words<<','<<s.mask<<','<<s.used<<','<<s.top<<'\n';
            }
        }
    }
}
