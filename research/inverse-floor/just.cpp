#include "just.hpp"
using namespace just;
int main(int argc,char**argv){
    assert(argc==3);
    std::ifstream in(argv[1],std::ios::binary),raw(argv[2],std::ios::binary);
    Delivery d;wide sum=0;
    std::cout<<"i\tn\tk\tactive\tm1\tm2\twork\tfast\tpaid\thot\tdecoded\tstores\tburst\tdrain\thdrain\tpeak\tbytes\thpeak\thbytes\tup\tdown\trotate\thup\thdown\throtate\n";
    for(u i=0;i<431;i++){
        d.load(in,i);
        u a=d.charge(512,8),b=d.charge(4096,24);
        Bytes warm=d.ticks;
        for(u j=0;j<d.m;j++)if(d.fresh[j])warm[j]=4;
        auto x=d.sorted(d.ticks),y=d.sorted(warm);
        // Independent decoded reference solely for final checks.
        u count=0,out=0,c=256;
        for(auto h:d.cursor){
            auto step=decode(d.s[h>>4],h&15);
            for(u j=0;j<step.d;j++){
                u v=step.word>>16;step.word=(step.word<<8)&0xffffff;
                if(count==4){out+=v;c=256;count=0;}
                else{out++;count=c==v?count+1:1;c=v;}
            }
        }
        Bytes expected(out);raw.read((char*)expected.data(),out);assert(raw);
        auto regular=d.replay(d.ticks,expected),ready=d.replay(warm,expected);
        assert(regular.fold==ready.fold&&regular.stores==ready.stores);
        sum+=regular.fold;
        std::cout<<i;
        for(u v:{d.n,d.m,d.active,a,b,regular.work,ready.work,regular.paid,ready.paid,
                 out,regular.stores,regular.bursts,regular.drain,ready.drain,regular.peak,regular.maxbytes,
                 ready.peak,ready.maxbytes,x.forward,x.back,x.rotate,y.forward,y.back,y.rotate})std::cout<<'\t'<<v;
        std::cout<<'\n';
    }
    assert(in.peek()==EOF&&raw.peek()==EOF&&sum*4==2207528678264994632ULL);
    std::cerr<<"fixed and warm receipts "<<sum*4<<"\n";
}
