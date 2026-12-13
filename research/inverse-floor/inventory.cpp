#include "inventory.hpp"
using namespace inventory;
int main(int argc,char**argv){
    assert(argc==2);
    std::cout<<"block\tcondition\tk\tavailable\tnonempty\taccepted\tgroups\tpartial\n";
    samegaps::Ledger s;Partition group;V<Profile> p;
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){
        if(z.n<=450000)return;
        s.bind(z,l);auto list=prepare(z,l);p.clear();
        for(auto&h:list)p.push_back(Profile::of(h.twist,l,s));
        Bytes used;
        for(u cls:{0,1,2})for(u need:{0,1,2,3,4,6,8,12,16,24,32,64,128,256}){
            u found=0,nonempty=0,n=0,g=0,cursor=0;
            group.reset();used.assign(z.symbol.size(),0);
            for(u j=0;j<list.size();j++){
                auto&r=p[j];auto&t=list[j];
                if(r.k<need||(cls>=1&&!r.lengths)||(cls==2&&!r.spelling))continue;
                found++;nonempty+=s.role(t.twist.a).suffix>0;
                if(t.lo<cursor||!t.twist.clear(used))continue;
                t.twist.take(used);n++;group.append(t);
                if(group.group.size()<44)continue;
                group.solve();
                if(group.score>=22){cursor=group.hi+32;g++;group.reset();}
            }
            std::cout<<i;
            for(u x:{cls,need,found,nonempty,n,g,u(group.group.size())})std::cout<<'\t'<<x;
            std::cout<<'\n';
        }
    });
}
