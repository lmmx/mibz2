#include "plan.hpp"
#include <chrono>
#include <sched.h>
#include <omp.h>
#include <memory>
namespace clocks {
using namespace meetings;
using Ns=int64_t;
Ns ns(clockid_t clock=CLOCK_MONOTONIC_RAW){
    timespec v{};if(clock_gettime(clock,&v))std::abort();
    return Ns(v.tv_sec)*1000000000+v.tv_nsec;
}
struct BlockData{
    Bytes seed,gold;
    std::unique_ptr<unsigned char,decltype(&std::free)> buf{nullptr,&std::free};
    unsigned char* p()const{return buf.get();}
};
struct Store{
    Work job;
    V<BlockData> data;
    explicit Store(const char*path){
        // All preparation here is outside the price.
        input(path,[&](u i,const V<Stripe>&p,u start,const Bytes&gold,u crc,u length){
            assert(i==job.size());
            Make m(length);BlockData b;b.gold=gold;
            b.seed=discover(p,start,length,m);
            auto z=b.seed;audit(m.g);
            for(auto&v:m.g.dates)for(auto&l:v.q)for(auto c:l){
                std::memcpy(z.data()+c.d,z.data()+c.s,c.n);
                for(u j=c.d;j<c.d+c.n;j++)b.seed[j]=b.gold[j]^255;
            }
            verify(z,gold,crc);
            b.buf.reset(static_cast<unsigned char*>(std::aligned_alloc(64,64*((length+63)/64))));
            assert(b.buf&&!(reinterpret_cast<uintptr_t>(b.p())&63));
            data.push_back(std::move(b));job.push_back(std::move(m.g));
        });
    }
};
struct Visit {
    const Op* p;
    const Op* end;
    unsigned char* buf;
};
struct Phase {
    std::array<V<Visit>,K> list;
    Clock load{};
};
struct Sequence {
    char key;
    V<Phase> phases;
    V<u> finish,admit;
    u first=inf;
    void add(Store&s,u phase,u i,u w,const V<Op>&z){
        if(z.empty())return;
        if(phase>=phases.size())phases.resize(phase+1);
        phases[phase].list[w].push_back({z.data(),z.data()+z.size(),s.data[i].p()});
        for(auto&a:z)phases[phase].load[w]+=a.n;
        first=std::min(first,i);
    }
    // A single worker handles all operations of a block in date order.
    // At most four participating blocks in flight.
    void single(Store&s){
        u i=0,left=0,t=1;
        auto&b=s.job;
        while(i<b.size()){
            u j=i;
            while(i<b.size()&&left<K){
                auto&g=b[i];
                admit.push_back(t-1);
                if(g.dates.size()){
                    for(auto&v:g.dates)for(auto&part:v.q)add(s,t,i,left,part);
                    left++;
                }
                i++;
            }
            while(j<i){finish.push_back(left?t:t-1);j++;}
            if(left)t++;
            left=0;
        }
        finish[0]=0;
    }
    Sequence(Store&s,char k):key(k){
        auto&b=s.job;
        if(k=='W')single(s);
        else{
            Plan a(b);
            if(k=='S'||k=='F')a.grouped(k=='S'?1:8,'F');
            else a.rolling(431,6300000,true,k=='P'||k=='U',k=='U');
            a.check(k=='S'||k=='F');
            for(auto e:a.sequence)for(u w=0;w<K;w++){
                auto&l=b[e.i].dates[e.t].q[w];
                add(s,a.at[e.i][e.t][w],e.i,w,l);
            }
            finish=a.finish;admit=a.admit;
        }
        assert(first!=inf&&finish.size()==b.size()&&finish.back()+1==phases.size());
        V<long> open(phases.size()+1);
        for(u i=0;i<b.size();i++)if(finish[i]>admit[i]){
            open[admit[i]+1]+=b[i].size;open[finish[i]+1]-=b[i].size;
        }
        V<uint64_t> ticks(phases.size());
        uint64_t n=0,ops=0;
        for(u j=1;j<phases.size();j++){
            auto&v=phases[j];open[j]+=open[j-1];
            ticks[j]=ticks[j-1]+*std::max_element(v.load.begin(),v.load.end());
            for(auto q:v.load)n+=q;
            for(auto&l:v.list)for(auto&part:l)ops+=part.end-part.p;
        }
        assert(n==186630309&&ops==1962331);
        std::cerr<<k<<" phases "<<phases.size()-1<<" model "<<ticks.back()<<" first "<<ticks[finish[first]]
                 <<" peak "<<*std::max_element(open.begin(),open.end())<<'\n';
    }
};
void report(const Store&s,const Sequence&z,int r,int slot,const V<Ns>&time,const std::array<Ns,K>&bill){
    uint64_t sum=0,n=0;
    for(u i=0;i<s.data.size();i++){
        n+=s.job[i].size;sum+=time[z.finish[i]]*s.job[i].size;
    }
    std::cout<<r<<','<<slot<<','<<z.key<<','<<time[z.finish.back()]<<','<<time[z.finish[z.first]]
             <<','<<sum/n<<','<<std::accumulate(bill.begin(),bill.end(),Ns{})<<'\n';
}
void go(Store&s,int repeats){
    V<Sequence> run;
    for(char k:std::string("SFBPUW"))run.emplace_back(s,k);
    V<Ns> time(4096);
    std::array<Ns,K> bill;
    std::cout<<"round,slot,mode,wall,first,ordered,thread_ns\n";
    std::array<int,K> cpu;
    #pragma omp parallel num_threads(K)
    {
        assert(omp_get_num_threads()==int(K));
        const u w=omp_get_thread_num();
        cpu[w]=sched_getcpu();
        #pragma omp barrier
        if(!w){
            for(u j=0;j<K;j++){
                for(u i=0;i<j;i++)assert(cpu[i]!=cpu[j]);
                std::cerr<<"cpu "<<cpu[j]<<' ';
            }
            std::cerr<<'\n';
        }
        constexpr int order[]{0,1,5,2,4,3};
        for(int r=-1;r<repeats;r++)for(int slot=0;slot<int(run.size());slot++){
            int i=(order[slot]+std::max(0,r))%6;
            auto&z=run[i];
            #pragma omp for schedule(static)
            for(u j=0;j<s.data.size();j++){
                auto&b=s.data[j];std::memcpy(b.p(),b.seed.data(),b.seed.size());
            }
            Ns start=0;
            if(!w)start=ns();
            Ns c=ns(CLOCK_THREAD_CPUTIME_ID);
            #pragma omp barrier
            for(u h=1;h<z.phases.size();h++){
                for(auto a:z.phases[h].list[w]){
                    for(auto x=a.p;x<a.end;x++)std::memcpy(a.buf+x->d,a.buf+x->s,x->n);
                }
                #pragma omp barrier
                if(!w)time[h]=ns()-start;
            }
            bill[w]=ns(CLOCK_THREAD_CPUTIME_ID)-c;
            #pragma omp barrier
            if(!w)report(s,z,r,slot,time,bill);
            assert(sched_getcpu()==cpu[w]);
            #pragma omp for schedule(static)
            for(u j=0;j<s.data.size();j++){
                auto&b=s.data[j];
                if(std::memcmp(b.p(),b.gold.data(),b.gold.size()))std::abort();
            }
        }
    }
}
}
int main(int argc,char**argv){
    if(argc!=3)return 1;
    clocks::Store s(argv[1]);clocks::go(s,atoi(argv[2]));
}
