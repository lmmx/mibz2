#include "boundary.hpp"
using namespace std;using namespace burst;
using Clock=chrono::steady_clock;
wide ns(Clock::duration dt){return chrono::duration_cast<chrono::nanoseconds>(dt).count();}
template<bool A>void run(Meridian&b,const Input&s,u h,u blk){
    auto t=Clock::now();
    b.setup<A>(s,h);
    auto a=Clock::now();assert(b.downward());
    auto c=Clock::now();assert(b.immediate());
    auto d=Clock::now();assert(b.orient());
    auto f=Clock::now();b.check(s,A);
    for(u gate:{1,4,8,16,24,32,64}){
        if(!A&&gate!=1)continue;
        auto p=b.price(gate);
        cout<<blk<<'\t'<<h<<'\t'<<A<<'\t'<<gate<<'\t'<<s.n<<'\t'<<b.q.m<<'\t'<<b.displaced<<'\t'
            <<b.bands.size()<<'\t'<<b.z.c.strict<<'\t'<<b.z.c.probe<<'\t'<<b.direct.size()<<'\t'
            <<b.visits<<'\t'<<b.maximum<<'\t'<<b.z.pool.size()<<'\t'<<b.unique<<'\t'<<b.alarms<<'\t'<<b.edits.size()<<'\t'
            <<p.pieces<<'\t'<<p.spans<<'\t'<<p.literal<<'\t'<<p.unique<<'\t'<<p.ops<<'\t'<<p.full<<'\t'<<p.lean<<'\t'
            <<ns(a-t)<<'\t'<<ns(c-a)<<'\t'<<ns(d-c)<<'\t'<<ns(f-d)<<'\n';
    }
}
int main(int argc,char**argv){
    assert(argc==3);
    ifstream in(argv[1],ios::binary),ref(argv[2],ios::binary);assert(in&&ref);
    Meridian b;Input s;u id=0;
    cout<<"block\th\tmarks\tgate\tn\tm\textra\tbands\tstrict\tprobe\tdirect\tvisits\tpeak\tpool\tactive\talarms\tcount\trefs\tspans\tliteral\tkept\tops\tfull\tlean\tsetup_ns\tdown_ns\twire_ns\torder_ns\n";
    while(s.read(in,ref)){
        for(u h:{4,8,16,32}){
            run<false>(b,s,h,id);run<true>(b,s,h,id);
        }
        ++id;
    }
    cerr<<id<<" orders checked at four cuts, bare and alarm\n";assert(id==431);
}
