#include "front.hpp"
#include <iomanip>
using namespace front;
int main(int argc,char**argv){
    assert(argc==2);std::ifstream in(argv[1],std::ios::binary);
    Delivery d;Demand a;
    std::cout<<"i\tmode\tstartup\tm\tf\tneed\tfail\tdepth\tlines\tgroups\tfirst\tlast\tpeak\tqueue\texact\tcover\tsimple\n";
    wide sum=0;
    std::cout<<std::setprecision(14);
    for(u i=0;i<431;i++){
        d.load(in,i);d.charge(512,8);d.charge(4096,24);
        for(u k:{0,1}){
            if(k)for(auto j:d.first)d.ticks[j]=4;
            a.derive(d,d.ticks);
            if(!k)sum+=room::consume(a.output);
            for(u start:{2,4,8,16,32,64,128}){
                auto z=a.price(d,start);
                if(!z.miss&&start==2)a.replay(d,d.ticks,start,z);
                if(start==2){
                    std::cerr<<i<<'\t'<<k;
                    for(auto c:z.cuts)std::cerr<<'\t'<<c;
                    std::cerr<<'\n';
                }
                std::cout<<i;
                for(u v:{k,start,d.m,d.active,z.need,z.miss,z.prefix,z.needed,z.groups,z.first,z.last,a.maxops,a.maxbytes})
                    std::cout<<'\t'<<v;
                std::cout<<'\t'<<z.exact<<'\t'<<z.cover<<'\t'<<z.simple<<'\n';
            }
        }
    }
    assert(in.peek()==EOF&&sum*4==2207528678264994632ULL);
}
