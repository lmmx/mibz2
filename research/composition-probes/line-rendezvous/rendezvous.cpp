// Supply the same O computation to four threads. Only the final execution is timed.
#include "stream.hpp"
#include <omp.h>
#include <sched.h>
#include <algorithm>
#include <array>
#include <cstdint>
#include <cstdlib>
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
struct Data {
    Bytes seed,gold;
    std::unique_ptr<unsigned char,decltype(&std::free)> dst{nullptr,&std::free};
    V<Level> levels;
    u last=0;
};
struct Event {u block,date;bool meet;};
using Plan=V<Event>;

V<Data> supply(const char* path){
    V<Data> out;
    Engine r;
    Encode env;
    Segments g;
    Weigh weights;
    Input in;
    const V<Pair> empty;
    uint64_t total=0,issued=0,bytes=0,actual=0,groups=0,dates=0;
    each(path,[&](u i,const Block&z,const Lap&l,const Bytes&){
        assert(i==out.size());
        emit_runs(z.used,z.symbol,z.p,in);
        g.build(in);weights.build(in,g);assert(weights.valid);
        env.arrange(in,g,weights,empty,false);
        r.run(env.p,env.leaves[0],weights.exact,0,'O');
        Data b;
        b.seed=r.loan;
        b.gold=l.decoded;
        b.last=r.top;
        auto checked=r.execute(b.gold,z.crc);
        total+=b.gold.size(); actual+=checked.actual;
        groups+=r.groups; dates+=checked.stages;
        b.dst.reset(static_cast<unsigned char*>(std::aligned_alloc(64,(b.gold.size()+63)/64*64)));
        assert(b.dst && !(reinterpret_cast<uintptr_t>(b.dst.get())%64));
        b.levels.resize(b.last+1);
        V<unsigned char> claimed(b.gold.size());
        for(auto k:r.commands){
            assert(k.t>0 && k.t<=b.last && k.n>8 && k.d+k.n<=k.s);
            assert(k.worker<8 && k.s+k.n<=b.seed.size());
            auto& level=b.levels[k.t];
            ++level.count;
            level.stream[k.worker%N].push_back({k.d,k.s,k.n});
            ++issued; bytes+=k.n;
            for(u j=k.d;j<k.d+k.n;++j){
                assert(!claimed[j]);
                claimed[j]=1;
                b.seed[j]=b.gold[j]^255;
            }
        }
        for(u j=0;j<b.seed.size();++j)assert((b.seed[j]!=b.gold[j])==bool(claimed[j]));
        out.push_back(std::move(b));
    });
    std::cerr<<"blocks bytes calls copied groups dates model8 "<<out.size()<<' '<<total
             <<' '<<issued<<' '<<bytes<<' '<<groups<<' '<<dates<<' '<<actual<<'\n';
    assert(out.size()==431 && total==209700196 && issued==1962331 && bytes==186630309);
    assert(groups==1603845 && dates==2373 && actual==24406788);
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
    assert(plan.size()==2373 && plan.back().meet);
    return plan;
}

// Independently require a strictly earlier collective boundary at every paid source.
// Also reject any shared line with a writer in another folded lane at the same time.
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
        V<u> born(b.seed.size());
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

void describe(const V<Data>& data,const Plan& plan,bool every,char arm){
    V<uint64_t> jobs(N),counts(N);
    std::array<uint64_t,N> load{};
    uint64_t steps=0,bound=0,live=0,maxlive=0;
    V<unsigned char> open(data.size());
    V<u> close;
    for(auto e:plan){
        auto& b=data[e.block];
        if(!open[e.block]){
            live+=b.seed.size();maxlive=std::max(maxlive,live);open[e.block]=1;
        }
        for(u j=0;j<N;++j)for(auto x:b.levels[e.date].stream[j]){
            jobs[j]+=x.n;counts[j]++;load[j]+=x.n;
        }
        if(b.last==e.date)close.push_back(e.block);
        if(every||e.meet){
            ++steps;bound+=*std::max_element(load.begin(),load.end());load.fill(0);
            for(u i:close)live-=data[i].seed.size();
            close.clear();
        }
    }
    assert(!live);
    std::cerr<<arm<<" meetings, sum of max bytes, peak logically active bytes "<<steps
             <<' '<<bound<<' '<<maxlive<<" lanes";
    for(u j=0;j<N;++j)std::cerr<<' '<<counts[j]<<'/'<<jobs[j];
    std::cerr<<'\n';
}

void report(const V<Data>& data,const Plan& plan,bool every,const V<ns>& when,
            ns start,ns cpu,int round,int slot,char arm){
    V<ns> finish(data.size());
    ns next=0;
    for(u i=plan.size();i-->0;){
        auto e=plan[i];
        if(every||e.meet)next=when[i]-start;
        if(e.date==data[e.block].last)finish[e.block]=next;
    }
    uint64_t sum=0,weight=0;
    ns safe=0,first=0,mid=0;
    for(u i=0;i<data.size();++i){
        assert((finish[i]>0)==bool(data[i].last));
        safe=std::max(safe,finish[i]);
        if(!first&&safe)first=safe;
        weight+=safe*data[i].gold.size();
        sum+=data[i].gold.size();
        if(!mid&&sum*2>=209700196)mid=safe;
    }
    assert(safe==when.back()-start && mid && first);
    std::cout<<round<<','<<slot<<','<<arm<<','<<safe<<','<<cpu<<','<<weight/sum
             <<','<<first<<','<<mid<<std::endl;
}
int placement(){
    cpu_set_t mask;
    if(sched_getaffinity(0,sizeof(mask),&mask)||CPU_COUNT(&mask)!=1)std::abort();
    return sched_getcpu();
}

void run(const V<Data>& data,const Plan& single,const Plan& wave,bool price){
    const std::array<std::string,6> orders={"SQF","FQS","QFS","SFQ","FSQ","QSF"};
    std::cout<<"round,slot,arm,wall_ns,process_ns,ordered_ns,first_ns,mid_ns\n";
    std::array<int,N> ids{};
    V<ns> stamps(single.size());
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
                const Plan& plan=arm=='S'?single:wave;
                const bool every=arm!='F';
                #pragma omp for schedule(static)
                for(u i=0;i<data.size();++i){
                    auto& b=data[i];
                    std::memcpy(b.dst.get(),b.seed.data(),b.seed.size());
                }
                ns start=0,cpu=0;
                if(!lane){cpu=now(CLOCK_PROCESS_CPUTIME_ID);start=now();}
                #pragma omp barrier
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
                if(!lane)cpu=now(CLOCK_PROCESS_CPUTIME_ID)-cpu;
                #pragma omp barrier
                assert(placement()==ids[lane]);
                #pragma omp for schedule(static)
                for(u i=0;i<data.size();++i){
                    auto& b=data[i];
                    if(std::memcmp(b.dst.get(),b.gold.data(),b.gold.size()))std::abort();
                }
                if(!lane)report(data,plan,every,stamps,start,cpu,r,slot,arm);
                #pragma omp barrier
            }
        }
    }
}
int driver(const char* path,bool price){
    const auto data=supply(path);
    const auto single=make(data,1),wave=make(data,8);
    assert(valid(data,single,true) && valid(data,wave,true) && valid(data,wave,false));
    auto bad=wave;
    for(auto& e:bad)e.meet=false;
    bad.back().meet=true;
    assert(!valid(data,bad,false));
    std::cerr<<"collapsed dates rejected\n";
    describe(data,single,true,'S');
    describe(data,wave,true,'Q');
    describe(data,wave,false,'F');
    run(data,single,wave,price);
    return 0;
}
}
int main(int argc,char**argv){
    if(argc!=3 || (std::string(argv[2])!="price" && std::string(argv[2])!="check"))return 2;
    return trial::driver(argv[1],std::string(argv[2])=="price");
}
