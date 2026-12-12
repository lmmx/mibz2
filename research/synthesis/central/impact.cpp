#include "cost.hpp"
#include <ctime>
using namespace central;
static Q now(){
    timespec t{};if(clock_gettime(CLOCK_THREAD_CPUTIME_ID,&t))std::abort();
    return Q(t.tv_sec)*1000000000+t.tv_nsec;
}
int main(int argc,char**argv){
    if(argc<2)return 2;
    Fast f;Code slow;
    f.resize(65536,65536+8);
    int n=argc>2?std::atoi(argv[2]):431,rounds=argc>3?std::atoi(argv[3]):12;
    std::cout<<"i,k,r,arm,make,compose,sum,groups,stores\n";
    for(int i=0;i<n;i++){
        auto c=diag::read(diag::stem(argv[1],i));
        Build b;b.load(c);
        for(int k=2;k<=4;k++){
            b.reduce(k==2?2:1);
            Order x;x.collect(b);
            slow.resize(x.widths.size(),x.m);slow.publish<1>(x);
            int redundant=0;
            for(int w:x.widths)redundant+=(w+7)/8;
            for(int j=0;j<=rounds;j++){
                for(int l:{0,1,3,2}){
                    int a=(l+j+k+i)%4;
                    auto t0=now();
                    switch(a){
                        case 0:f.make<0>(x);break;
                        case 1:f.make<1>(x);break;
                        case 2:f.make<2>(x);break;
                        case 3:f.make<3>(x);break;
                    }
                    auto t1=now();f.second(x.m);auto t2=now();
                    assert(f.seed==slow.seed&&std::equal(slow.aux.begin(),slow.aux.end(),f.aux.begin())
                           &&std::equal(slow.link.begin(),slow.link.end(),f.link.begin()));
                    std::cout<<i<<','<<k<<','<<j<<','<<a<<','<<t1-t0<<','<<t2-t1<<','<<t2-t0<<','<<x.widths.size()<<','<<redundant<<'\n';
                }
            }
        }
        if(i%50==0)std::cerr<<i<<'\n';
    }
}
