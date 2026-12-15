// The line-rendezvous O program, with each arm charged for building it.
// Timed per arm: run emission from the symbol tape, segments, weights, arrangement,
// O dates and workers, seed placement, worker fold, plan and the copies. Not timed:
// the Huffman parse that yields the symbol tape, deallocation, and the checks.
#include "stream.hpp"
#include <omp.h>
#include <sched.h>
#include <algorithm>
#include <array>
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <iostream>
#include <memory>
#include <string>

namespace trial {
using namespace streamproof;
constexpr unsigned N=4;
using ns=std::int64_t;
ns now(clockid_t source=CLOCK_MONOTONIC_RAW){
    timespec t{};
    if(clock_gettime(source,&t)) std::abort();
    return ns(t.tv_sec)*1000000000+t.tv_nsec;
}
struct Op {u d,s,n;};
struct Level {
    std::array<V<Op>,N> stream;
    u count=0;
};
// What the entropy front end hands over: alphabet, symbol tape, origin. Gold is for checks.
struct Tape {
    Front used;
    V<u> symbol;
    u p=0;
    Bytes gold;
};
struct Data {
    u size=0;
    std::unique_ptr<unsigned char,decltype(&std::free)> dst{nullptr,&std::free};
    V<Level> levels;
    u last=0;
};
struct Event {u block,date;bool meet;};
using Plan=V<Event>;
// One per lane, reused across blocks as a decoder would reuse its scratch.
struct Builder {
    Engine r;
    Encode env;
    Segments g;
    Weigh weights;
    Input in;
    const V<Pair> empty;
};

void build(const Tape& t,Data& b,Builder& w){
    emit_runs(t.used,t.symbol,t.p,w.in);
    w.g.build(w.in);w.weights.build(w.in,w.g);
    if(!w.weights.valid)std::abort();
    w.env.arrange(w.in,w.g,w.weights,w.empty,false);
    w.r.run(w.env.p,w.env.leaves[0],w.weights.exact,0,'O');
    if(w.r.loan.size()!=b.size)std::abort();
    std::memcpy(b.dst.get(),w.r.loan.data(),b.size);
    b.last=w.r.top;
    b.levels.resize(b.last+1);
    for(const auto& k:w.r.commands){
        auto& level=b.levels[k.t];
        ++level.count;
        level.stream[k.worker%N].push_back({k.d,k.s,k.n});
    }
}

V<Tape> supply(const char* path,V<Data>& data){
    V<Tape> out;
    each(path,[&](u i,const Block&z,const Lap&l,const Bytes&){
        assert(i==out.size());
        out.push_back({z.used,z.symbol,z.p,l.decoded});
        Data b;
        b.size=u(l.decoded.size());
        b.dst.reset(static_cast<unsigned char*>(std::aligned_alloc(64,(b.size+63)/64*64)));
        if(!b.dst || reinterpret_cast<uintptr_t>(b.dst.get())%64)std::abort();
        data.push_back(std::move(b));
    });
    if(out.size()!=431)std::abort();
    return out;
}

Plan make(const V<Data>& data,u group){
    Plan plan;
    for(u i=0;i<data.size();i+=group){
        u end=std::min(i+group,u(data.size())),top=0;
        for(u j=i;j<end;++j)top=std::max(top,data[j].last);
        for(u date=1;date<=top;++date){
            for(u j=i;j<end;++j){
                if(date<=data[j].last && data[j].levels[date].count)
                    plan.push_back({j,date,false});
            }
            if(!plan.empty()) plan.back().meet=true;
        }
    }
    return plan;
}

// As in line-rendezvous: a strictly earlier collective boundary at every paid source,
// and no shared line with a writer in another folded lane at the same time.
bool valid(const V<Data>& data,const Plan& plan,bool every){
    V<V<u>> date(data.size());
    for(u i=0;i<data.size();i++) date[i].resize(data[i].last+1);
    u time=1;
    for(auto e:plan){
        assert(!date[e.block][e.date]);
        date[e.block][e.date]=time;
        if(every||e.meet)time++;
    }
    for(u i=0;i<data.size();++i){
        auto& b=data[i];
        V<u> born(b.size);
        V<u> line((born.size()+63)/64),who(line.size());
        for(u t=1;t<=b.last;++t){
            if(!b.levels[t].count)continue;
            u d=date[i][t];assert(d);
            for(u j=0;j<N;++j)for(auto x:b.levels[t].stream[j]){
                for(u a=x.d;a<x.d+x.n;++a)born[a]=d;
                for(u a=x.d/64;a<=(x.d+x.n-1)/64;++a){
                    if(line[a]==d && who[a]!=j)return false;
                    line[a]=d;who[a]=j;
                }
            }
            for(u j=0;j<N;++j)for(auto x:b.levels[t].stream[j]){
                for(u a=x.s/64;a<=(x.s+x.n-1)/64;++a)
                    if(line[a]==d && who[a]!=j)return false;
            }
        }
        for(u t=1;t<=b.last;++t)
            for(auto& lane:b.levels[t].stream)for(auto x:lane)
                for(u a=x.s;a<x.s+x.n;++a) if(born[a]>=date[i][t])return false;
    }
    return true;
}

int placement(){
    cpu_set_t mask;
    if(sched_getaffinity(0,sizeof(mask),&mask)||CPU_COUNT(&mask)!=1)std::abort();
    return sched_getcpu();
}

void run(const V<Tape>& tapes,V<Data>& data,bool price,bool withhold){
    const std::array<std::string,6> orders={"SQF","FQS","QFS","SFQ","FSQ","QSF"};
    std::cout<<"round,slot,arm,wall_ns,build_ns,plan_ns,copy_ns,process_ns,meetings\n";
    std::array<int,N> ids{};
    std::array<Builder,N> builders;
    Plan plan;
    V<ns> stamps;
    ns start=0,built=0,planned=0,cpu=0;
    u wrong=0;
    #pragma omp parallel num_threads(N)
    {
        assert(omp_get_num_threads()==int(N));
        u lane=omp_get_thread_num();
        ids[lane]=placement();
        #pragma omp barrier
        if(lane==0){
            std::cerr<<"CPUs";
            for(u i=0;i<N;i++){
                assert(ids[i]>=0);
                for(u j=0;j<i;j++)assert(ids[i]!=ids[j]);
                std::cerr<<' '<<ids[i];
            }
            std::cerr<<'\n';
        }
        for(int r=0;r<=(price?12:0);++r){
            auto& order=orders[r==0?0:(r<=6?r-1:12-r)];
            int slot=0;
            for(char arm:order){
                ++slot;
                const bool every=arm!='F';
                // Untimed: release the previous program and poison every destination byte.
                #pragma omp for schedule(static)
                for(u i=0;i<data.size();++i){
                    auto& b=data[i];
                    V<Level>().swap(b.levels);
                    b.last=0;
                    for(u j=0;j<b.size;++j)b.dst.get()[j]=tapes[i].gold[j]^255;
                }
                if(!lane){
                    V<Event>().swap(plan);
                    cpu=now(CLOCK_PROCESS_CPUTIME_ID);start=now();
                }
                #pragma omp barrier
                #pragma omp for schedule(dynamic,1)
                for(u i=0;i<data.size();++i)build(tapes[i],data[i],builders[lane]);
                #pragma omp single
                {
                    built=now();
                    plan=make(data,arm=='S'?1:8);
                    stamps.assign(plan.size(),0);
                    planned=now();
                }
                if(!withhold){
                    for(u i=0;i<plan.size();++i){
                        auto e=plan[i];
                        auto& b=data[e.block];
                        auto out=b.dst.get();
                        for(const auto& q:b.levels[e.date].stream[lane])
                            std::memcpy(out+q.d,out+q.s,q.n);
                        if(every||e.meet){
                            #pragma omp barrier
                        }
                        if(!lane)stamps[i]=now();
                    }
                }else if(!lane){
                    for(auto& s:stamps)s=now();
                }
                if(!lane){cpu=now(CLOCK_PROCESS_CPUTIME_ID)-cpu;wrong=0;}
                #pragma omp barrier
                assert(placement()==ids[lane]);
                #pragma omp for schedule(static) reduction(+:wrong)
                for(u i=0;i<data.size();++i){
                    auto& b=data[i];
                    wrong+=std::memcmp(b.dst.get(),tapes[i].gold.data(),b.size)!=0;
                }
                if(!lane){
                    if(withhold){
                        u needing=0;
                        for(auto& b:data)needing+=b.last>0;
                        std::cerr<<"withheld copies: "<<wrong<<" wrong of "<<needing<<" blocks needing copies\n";
                        if(wrong!=needing || !needing)std::abort();
                    }else if(wrong)std::abort();
                    u meetings=0;
                    for(auto e:plan)meetings+=every||e.meet;
                    ns end=stamps.empty()?planned:stamps.back();
                    std::cout<<r<<','<<slot<<','<<arm<<','<<end-start<<','<<built-start<<','
                             <<planned-built<<','<<end-planned<<','<<cpu<<','<<meetings<<std::endl;
                }
                #pragma omp barrier
                if(withhold)break;
            }
            if(withhold)break;
        }
    }
}

int driver(const char* path,const std::string& mode){
    V<Data> data;
    const auto tapes=supply(path,data);
    if(mode=="check"){
        // Build once outside any clock and audit the program exactly as line-rendezvous did.
        Builder w;
        uint64_t issued=0,bytes=0,total=0;
        for(u i=0;i<data.size();++i){
            build(tapes[i],data[i],w);
            total+=data[i].size;
            for(auto& level:data[i].levels)for(auto& s:level.stream)for(auto x:s){++issued;bytes+=x.n;}
        }
        const auto single=make(data,1),wave=make(data,8);
        std::cerr<<"blocks bytes calls copied plan "<<data.size()<<' '<<total<<' '<<issued<<' '<<bytes
                 <<' '<<single.size()<<'\n';
        if(total!=209700196 || issued!=1962331 || bytes!=186630309)std::abort();
        if(single.size()!=2373 || wave.size()!=2373)std::abort();
        if(!valid(data,single,true) || !valid(data,wave,true) || !valid(data,wave,false))std::abort();
        auto bad=wave;
        for(auto& e:bad)e.meet=false;
        bad.back().meet=true;
        if(valid(data,bad,false))std::abort();
        std::cerr<<"plans valid; collapsed dates rejected\n";
        run(tapes,data,false,true);
        run(tapes,data,false,false);
        return 0;
    }
    run(tapes,data,true,false);
    return 0;
}
}
int main(int argc,char**argv){
    if(argc!=3 || (std::string(argv[2])!="price" && std::string(argv[2])!="check"))return 2;
    return trial::driver(argv[1],argv[2]);
}
