#define VARIABLE
#include "plan.hpp"
#include "emit.hpp"
#include <ctime>
using namespace policy;
using namespace tworeg;
namespace {
wide stamp(){
    timespec t{};assert(!clock_gettime(CLOCK_THREAD_CPUTIME_ID,&t));
    return wide(t.tv_sec)*1000000000+t.tv_nsec;
}
struct Dispatch{
    Link link;
    Starts<2> seed{};
    B lane;
    U parity=0;
    void build(const Delivery &d,const B &s){
        assert(s[0]);
        assert(!link.bind(d,rotor::owner(s)));
        seed={link.id[d.cursor[0]],link.id[d.cursor[1%d.m]]};
        lane.assign(d.m,0);
        U x=0;
        for(U i=0;i<d.m;i++){
            lane[i]=x;x^=s[i];
        }
        parity=x;
        auto reg=seed;
        for(U i=0;i<d.m;i++){
            U &slot=reg[lane[i]];
            assert(slot==link.id[d.cursor[i]]);
            auto w=reorder::decode(link.table[slot/16],slot%16);
            U y=d.cursor[i];
            auto v=reorder::decode(d.s[y/16],y%16);
            assert(w.d==v.d&&w.high(v.d)==v.high(v.d));
            slot=Link::get(link.table,slot);
        }
        assert(reg[parity]==seed[0]&&reg[1-parity]==seed[1]);
    }
};
[[gnu::noipa]] U active(const Slot * __restrict lines,const b * __restrict order,
                       U m,Starts<2>&reg,b * __restrict dst){
    ReleaseWriter<Overlap> w{dst};
    U left=reg[0],right=reg[1];
    for(U i=0;i<m;i++){
        U y;
        if(order[i]){
            y=right;
            right=lines[y/16].a[y%16]&0x3fffffff;
        }else{
            y=left;
            left=lines[y/16].a[y%16]&0x3fffffff;
        }
        w.emit(reorder::decode(lines[y/16],y%16));
    }
    reg={left,right};
    return w.end()-dst;
}
struct Trial {
    Dispatch x[3];
    Bytes out;
    void run(const Delivery &d,const Demand&a,const Layout &l,U index){
        auto greedy=earliest(d.ticks);
        Time early(d,a,greedy);
        auto h=horizon(d,early.free,seed(d,early.free));
        auto z=best(l.q,h,d.ticks,a.bytes);
        x[0].build(d,B(d.m,1));x[1].build(d,greedy);x[2].build(d,z.s);
        auto test=[&](U k,U iteration){
            auto &w=x[k==0?0:k-1];
            auto start=w.seed;
            out.assign(a.output.size()+16,0xad);
            auto t=stamp();
            auto n=k==0?deliver<2,Overlap>(w.link.table.data(),d.m,start,out.data()):
                 active(w.link.table.data(),w.lane.data(),d.m,start,out.data());
            auto dt=stamp()-t;
            assert(start[w.parity]==w.seed[0]&&start[1-w.parity]==w.seed[1]);
            assert(n==a.output.size()&&std::equal(a.output.begin(),a.output.end(),out.begin()));
            for(U j=n+3;j<out.size();j++)assert(out[j]==0xad);
            if(!iteration){
                U crc=~0u;
                for(U j=0;j<n;j++)crc=feed(crc,out[j]);
                assert(~crc==d.expected);
            }
            std::cout<<index<<','<<iteration<<','<<k<<','<<w.link.broken<<','<<w.link.moved
                     <<','<<w.link.trials<<','<<w.link.swapped<<','<<dt<<'\n';
        };
        for(U k=0;k<4;k++)test(k,0);
        U order[]={0,1,3,2};
        for(U j=0;j<8;j++)for(U k=0;k<4;k++)
            test((order[j<4?k:3-k]+j+index)%4,j+1);
    }
};
}
int main(int argc,char **argv){
    if(argc!=2)return 2;
    std::ifstream input(argv[1],std::ios::binary);
    Delivery d;Demand a;
    std::cout<<"block,iteration,arm,wrong,moved,trials,swapped,cpu_ns\n";
    for(U b0=0;b0<431;b0++){
        d.load(input,b0);d.charge(512,8);d.charge(4096,24);a.derive(d,d.ticks);
        Trial t;t.run(d,a,Layout(d),b0);
        if(b0%20==0)std::cerr<<b0<<'\n';
    }
}
