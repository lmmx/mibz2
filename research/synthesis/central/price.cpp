#include "form.hpp"
#include <ctime>
#include <array>
using namespace central;
extern "C" uint32_t check_crc(const Byte*,size_t);
static Q now(){
    timespec t{};
    if(clock_gettime(CLOCK_THREAD_CPUTIME_ID,&t))std::abort();
    return Q(t.tv_sec)*1000000000+t.tv_nsec;
}
struct Times{Q setup=0,walk=0,crc=0;};
struct TrialReader{
    Code p;
    Bytes out;
    template<int arm>[[gnu::noipa]] Times run(const Order&x,const Bytes&ref,U wanted){
        auto a=now();
        p.publish<arm>(x);
        auto b=now();
        int n=p.emit<arm!=0>(x,out.data());
        auto c=now();
        U sum=check_crc(out.data(),n);
        auto d=now();
        if(sum!=wanted||n+4!=int(ref.size())||!std::equal(out.begin(),out.begin()+n,ref.begin()+4))std::abort();
        return {b-a,c-b,d-c};
    }
};
int main(int argc,char**argv){
    if(argc<2)return 2;
    TrialReader reader;reader.out.resize(900000+32);reader.p.resize(65536,65536);
    int n=argc>2?std::atoi(argv[2]):431;
    int R=argc>3?std::atoi(argv[3]):6;
    const int schedule[][3]={{0,1,2},{2,0,1},{1,2,0},{1,0,2},{0,2,1},{2,1,0}};
    std::cout<<"i,k,round,arm,load,reduce,collect,publish,write,crc\n";
    for(int i=0;i<n;i++){
        auto path=diag::stem(argv[1],i);
        auto c=diag::read(path);
        auto ref=diag::file(path+".block");
        for(int j=0;j<3;j++){
            int k=2+schedule[i%6][j];
            auto q0=now();Build b;b.load(c);auto q1=now();
            b.reduce(k);auto q2=now();
            Order x;x.collect(b);auto q3=now();
            assert(x.decoded<=int(reader.out.size()));
            for(int round=0;round<=R;round++){
                for(int arm:schedule[(i+k+round)%6]){
                    auto t=arm==0?reader.run<0>(x,ref,c.crc):
                        arm==1?reader.run<1>(x,ref,c.crc):reader.run<2>(x,ref,c.crc);
                    std::cout<<i<<','<<k<<','<<round<<','<<arm<<','<<q1-q0<<','<<q2-q1<<','<<q3-q2<<','<<t.setup<<','<<t.walk<<','<<t.crc<<'\n';
                }
            }
        }
        if(i%40==0)std::cerr<<i<<'\n';
    }
}
