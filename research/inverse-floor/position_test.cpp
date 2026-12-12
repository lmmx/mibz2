#include "position.hpp"
#include <random>
using namespace position;
int main(){
    std::mt19937 r(0x457100bd);
    u many=0,arms=0,changed=0,scanned=0;
    for(u j=0;j<200000;j++){
        u n=j<20?(1u<<j):u(r()%1200000);
        auto x=_mm_set_epi32(int(r()),int(r()),int(r()),int(r()));
        auto y=powerbook.moved(x,n);
        assert(finish(y)==finish(Factors::step(x,n)));
        assert(finish(x)==finish(Factors::step(y,-i64(n))));
        if(j<65536){
            b v=b(j),m=b(j>>8);
            u a=0;for(u k=0;k<m;k++)a=feed(a,v);
            assert(finish(powerbook.ink(0,v,m))==a);
            assert(finish(powerbook.ink(n,v,m))==finish(powerbook.moved(powerbook.ink(0,v,m),n)));
        }
        many++;
    }
    // A word in reverse physical order with arbitrary nonoverlapping
    // copies. Pick slices after the fact, then choose their logical order.
    for(u j=0;j<18000;j++){
        Bytes backwards;Poly v=zero();
        V<Reg> prefix{{v}};
        auto save=[&](b a){
            v=plus(v,powerbook.ink(backwards.size(),a,1));backwards.push_back(a);prefix.push_back({v});
        };
        u k=1+r()%40;
        for(u i=0;i<k;i++){
            u h=backwards.size();Poly x=v;
            if(!h||r()%2==0){
                u m=r()%20;b a=b(r());
                for(u t=0;t<m;t++)save(a);
                x=plus(x,powerbook.ink(h,a,m));
            }else{
                u start=r()%h,n=r()%(h-start+1);
                x=plus(x,powerbook.moved(plus(prefix[start].v,prefix[start+n].v),h-start));
                for(u t=0;t<n;t++)save(backwards[start+t]);
                arms++;
            }
            assert(finish(v)==finish(x));v=x;
            if(backwards.size()>4096)break;
        }
        u n=backwards.size();V<u> p{0,n};
        for(u i=0;i<15;i++)p.push_back(r()%(n+1));
        std::sort(p.begin(),p.end());
        V<u> order(p.size()-1);std::iota(order.begin(),order.end(),0);
        std::shuffle(order.begin(),order.end(),r);
        auto check=[&](const V<u>&ord){
            Poly t=zero();u crc=~0u,left=n;
            for(u i:ord){
                u a=p[i],b=p[i+1];left-=b-a;
                t=plus(t,powerbook.relocate(plus(prefix[a].v,prefix[b].v),i64(left)-a));
                changed+=a!=left;
                for(u k=b;k>a;k--){crc=feed(crc,backwards[k-1]);scanned++;}
            }
            assert(!left&&~crc==Factors::end(t,n));
        };
        check(order);
        std::iota(order.rbegin(),order.rend(),0);
        check(order);
    }
    std::cout<<"shifts "<<many<<" repeat pairs 65536 copies "<<arms<<" moved "<<changed
        <<" scans "<<scanned<<" factor bytes "<<sizeof(powerbook)<<"\n";
}
