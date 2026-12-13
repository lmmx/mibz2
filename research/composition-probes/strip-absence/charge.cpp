// Price an unmodified map and two filters in one process. No supplied answers.
#include "defer.hpp"
#include "reject.hpp"
#include <array>
#include <ctime>
#include <iostream>
#include <string>
using namespace diag;

using Tick = long long;
Tick now(clockid_t c) {
    timespec t{};
    if(clock_gettime(c,&t)) std::abort();
    return 1000000000LL*t.tv_sec+t.tv_nsec;
}
struct Time {
    Tick wall=0,cpu=0;
    static Time sample(){ return {now(CLOCK_MONOTONIC_RAW),now(CLOCK_THREAD_CPUTIME_ID)}; }
    void add(Time a,Time b){ wall+=b.wall-a.wall; cpu+=b.cpu-a.cpu; }
};
struct Block {
    Column c;
    Bytes ref;
    explicit Block(const std::string& path):c(read(path)) {
        Dense d(c);
        int p=c.primary;
        do { ref.push_back(d.f[p]);p=d.psi[p]; } while(p!=c.primary);
        assert(int(ref.size())==c.n && d.period==c.n);
    }
};

template<class Policy>
Time measure(const vector<Block>& blocks){
    Time spent;
    for(const auto& b:blocks){
        Time again,begin=Time::sample();
        {
            Policy replay(b.c,'J');
            int n=replay.go();
            auto end=Time::sample();
            spent.add(begin,end);
            if(n!=b.c.n || replay.out!=b.ref || !replay.active.empty()) std::abort();
            again=Time::sample();
        }
        spent.add(again,Time::sample());
    }
    return spent;
}
int main(int argc,char **argv){
    if(argc!=2) return 2;
    vector<Block> blocks;
    blocks.reserve(431);
    for(int i=0;i<431;++i) blocks.emplace_back(stem(argv[1],i));
    const std::array<std::string,6> order={"PEB","BEP","EPB","BPE","EBP","PBE"};
    std::cout<<"triplet,slot,arm,wall_ns,cpu_ns\n";
    for(int k=0;k<=12;++k){
        const auto& sequence=order[k==0?0:(k<=6?k-1:12-k)];
        int slot=0;
        for(char arm:sequence){
            Time t;
            if(arm=='P') t=measure<deferred::Replay>(blocks);
            else if(arm=='E') t=measure<marked::Replay<1>>(blocks);
            else t=measure<marked::Replay<16>>(blocks);
            std::cout<<k<<','<<++slot<<','<<arm<<','<<t.wall<<','<<t.cpu<<std::endl;
        }
    }
}
