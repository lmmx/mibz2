#include "cause.hpp"
using namespace meetings;
int main(int argc,char**argv){
    if(argc!=2)return 1;
    std::cout<<"i,n,calls,bytes,top,contacts,inner,events,units,maxSum,pairs\n";
    input(argv[1],[](u i,const V<Stripe>&p,u start,const Bytes&gold,u crc,u length){
        Make r(length);
        auto a=discover(p,start,length,r);audit(r.g);
        auto&v=r.g.dates;
        u units=0,cost=0,events=0,pairs=0;
        for(u t=1;t<v.size();t++){
            events+=v[t].active();
            cost+=*std::max_element(v[t].load.begin(),v[t].load.end());
            for(u j=0;j<K;j++){
                units+=v[t].load[j]>0;
                for(u h:v[t].due.past[j])pairs+=h>0;
                for(auto b:v[t].q[j])std::memcpy(a.data()+b.d,a.data()+b.s,b.n);
            }
        }
        verify(a,gold,crc);
        std::cout<<i<<','<<length<<','<<r.done<<','<<r.announced<<','<<v.size()<<','<<r.incident<<','<<r.trueReads<<','<<events<<','<<units<<','<<cost<<','<<pairs<<'\n';
    });
}
