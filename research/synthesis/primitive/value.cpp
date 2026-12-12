#include <functional>
#include "../diagonal/test.hpp"
#include "value.hpp"
#include <random>
using namespace diag;
using Observation=valueq::Plan;
// Source adapter only. Scan builds its own run queues, including the cost
// of their acquisition. No rank positions are supplied to ReaderQ.
struct Feeder {
    std::array<vector<std::pair<int,int>>,256> qs;
    explicit Feeder(const Column& c) {
        for(auto t:c.runs)qs[t.symbol].emplace_back(t.source,t.len);
    }
    template<class F> void operator()(int a,F f)const{
        for(auto [x,w]:qs[a])f(x,w);
    }
};
struct Part {
    Bytes s;
    vector<std::pair<int,int>> events;
    void append(int a,int n,bool edit){
        if(edit)events.emplace_back(int(s.size())+n+3,a);
        s.insert(s.end(),n,Byte(a));
    }
    void then(const Part& v){
        for(auto [x,a]:v.events)events.emplace_back(x+int(s.size()),a);
        s.insert(s.end(),v.s.begin(),v.s.end());
    }
};
struct Totals {
    long long n=0,accepted=0,bad=0,caps=0,starts=0,arms=0;
    long long zero=0;
    int test(const Column& c,int block,const Bytes& ref={}) {
        Dense d(c);if(d.period!=c.n)return 0;
        ++n;
        Feeder q(c);
        auto h=counts(c);
        auto z=valueq::solve(c.primary,h,2048,std::cref(q));
        assert(!z.overflow);
        auto oracle=d.scalar(c.primary);
        assert(z.error==!oracle.has_value());
        // Check all raw starts and count values even on rejected tails.
        int raw=0;
        if(c.n>=4)for(int i=0;i<c.n;i++){
            int a=d.f[i],v=i,j=0;
            for(;j<4&&d.f[v]==a;j++)v=d.psi[v];
            if(j==4) {
                auto s=z.raw.at(raw++);
                assert(s.x==i&&s.byte==a&&s.count==d.f[v]&&s.terminal==(v==c.primary));
            }
        }
        assert(raw==int(z.raw.size()));starts+=raw;
        if(block<0){
            auto t=valueq::solve(c.primary,h,raw,std::cref(q));
            assert(!t.overflow&&t.error==z.error&&t.fix.size()==z.fix.size());
            if(raw) {
                auto w=valueq::solve(c.primary,h,raw-1,std::cref(q));
                assert(w.overflow);++caps;
            }
        }
        if(!oracle){++bad;return 0;}
        ++accepted;zero+=z.bill.zeros;
        if(block>=0)assert(std::equal(oracle->begin(),oracle->end(),ref.begin()+4,ref.end()));
        // The dense orbit and annotation index below are a *delivery
        // control*. They are used after closing all queues. Make cuts at
        // every site and at unrelated widths on synthetic examples.
        vector<int> tag(c.n,-1);
        for(auto x:z.fix){assert(x.a==d.f[x.x]);tag[x.x]=x.b;}
        int crosses=0;
        for(int chunk:{1,3,11,64,997}){
            if(block>=0&&chunk!=64)continue;
            Part all,v;
            int x=c.primary;
            for(int j=0;j<c.n;j++){
                int b=tag[x];
                v.append(d.f[x],b<0?1:b,b>=0);
                if((j+1)%chunk==0||j==c.n-1){
                    for(auto e:v.events)crosses+=e.first>=int(v.s.size());
                    all.then(v);v.s.clear();v.events.clear();
                }
                x=d.psi[x];
            }
            assert(int(all.s.size())==z.len);
            for(auto [i,a]:all.events)all.s.at(i)=Byte(a);
            assert(all.s==*oracle);
            if(block>=0)assert(crc(all.s)==c.crc);
            ++arms;
        }
        if(block>=0){
            auto s=z.bill;
            std::cout<<block<<','<<c.n<<','<<s.records<<','<<s.reads<<','<<s.queries<<','<<s.updates<<','<<s.follow<<','<<s.peak<<','<<s.down<<','<<s.up<<','<<s.clipped<<','<<s.conflict<<','<<z.fix.size()<<','<<s.zeros<<','<<crosses<<','<<z.len<<','<<c.crc<<'\n';
        }
        return raw;
    }
};
int main(int argc,char** argv) {
    Totals t;
    synthetic([&](auto& c){t.test(c,-1);});
    constexpr int repetitions=5000;
    std::mt19937 rng(0xdd13);
    for(int i=0;i<repetitions;i++){
        Bytes x;
        int n=rng()%64;
        for(int j=0;j<n;j++)x.insert(x.end(),1+rng()%9,Byte((rng()%4)*85));
        x.push_back(19);auto c=encode(x);c.primary=rng()%c.n;
        t.test(c,-1);
    }
    std::cerr<<"synthetic full "<<t.n<<" accept "<<t.accepted<<" errors "<<t.bad<<" starts "<<t.starts<<" caps "<<t.caps<<" deliveries "<<t.arms<<" zero "<<t.zero<<"\n";
    if(argc<2)return 0;
    if(std::string(argv[1])=="--family") {
        int n=0;
        // One synthesized lower-bound example per 90-symbol stream.
        for(int i=2;i<argc;i++){
            auto l=file(argv[i]);
            auto c=from(l,12*((int(l.size())-72)/132));
            assert(t.test(c,-2)==1);++n;
        }
        std::cerr<<"primitive family "<<n<<"\n";return 0;
    }
    std::cout<<"block,n,queue_ranges,queue_mass,thresholds,updates,followers,peak,down,up,clipped,conflicts,edits,zeros,beyond,decoded,crc\n";
    for(int i=0;i<431;i++){
        auto b=stem(argv[1],i);auto c=read(b);t.test(c,i,file(b+".block"));
    }
}
