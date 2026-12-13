// Execute the same copies under five date/lane choices on four real lanes.
// Walk and lane grouping are timed during supply; execution is timed in rounds.
#include "stream.hpp"
#include <omp.h>
#include <sched.h>
#include <algorithm>
#include <array>
#include <cstdint>
#include <cstdlib>
#include <fstream>
#include <iostream>
#include <memory>
#include <numeric>
#include <string>

namespace trial {
using namespace streamproof;
constexpr unsigned N=4, ARMS=5;
const char NAME[ARMS]={'D','A','R','O','P'};
const char MODE[ARMS]={'D','A','R','O','O'};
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
struct Plan {
    V<Level> levels;
    u last=0;
};
struct Data {
    Bytes seed,gold;
    std::unique_ptr<unsigned char,decltype(&std::free)> dst{nullptr,&std::free};
    std::array<Plan,ARMS> arm;
};
struct Event {u block,date;};
struct Clocks { ns wall=0,cpu=0; };
struct Stamp {
    ns w,c;
    static Stamp take(){ return {now(),now(CLOCK_THREAD_CPUTIME_ID)}; }
};

// G: union copies that share a line written at their date; place components longest first.
struct Grouper {
    V<u> parent,lineowner,linestamp,bytes,lane;
    V<V<u>> at;
    u find(u x){ while(parent[x]!=x){ parent[x]=parent[parent[x]]; x=parent[x]; } return x; }
    void unite(u a,u b){ a=find(a); b=find(b); if(a!=b){ if(b<a) std::swap(a,b); parent[b]=a; } }
    // Returns lane per command (0..N-1).
    const V<u>& assign(const V<Item>& c,u top,u length){
        parent.resize(c.size()); std::iota(parent.begin(),parent.end(),0u);
        lane.assign(c.size(),0); bytes.assign(c.size(),0);
        u lines=(length+63)/64;
        lineowner.assign(lines,0); linestamp.assign(lines,0);
        at.assign(top+1,{});
        for(u j=0;j<c.size();++j) at[c[j].t].push_back(j);
        V<u> roots;
        for(u t=1;t<=top;++t){
            auto& here=at[t];
            if(here.empty()) continue;
            for(u j:here){
                auto& k=c[j];
                for(u l=k.d/64;l<=(k.d+k.n-1)/64;++l){
                    if(linestamp[l]==t) unite(j,lineowner[l]);
                    else { linestamp[l]=t; lineowner[l]=j; }
                }
            }
            for(u j:here){
                auto& k=c[j];
                for(u l=k.s/64;l<=(k.s+k.n-1)/64;++l)
                    if(linestamp[l]==t) unite(j,lineowner[l]);
            }
            roots.clear();
            for(u j:here){ u r=find(j); if(!bytes[r]) roots.push_back(r); bytes[r]+=c[j].n; }
            std::stable_sort(roots.begin(),roots.end(),[&](u a,u b){ return bytes[a]>bytes[b]; });
            std::array<std::uint64_t,N> load{};
            for(u r:roots){
                u best=std::min_element(load.begin(),load.end())-load.begin();
                lane[r]=best; load[best]+=bytes[r];
            }
            for(u j:here) lane[j]=lane[find(j)];
        }
        return lane;
    }
};

struct Supply {
    V<Data> data;
    std::array<Clocks,ARMS> walk{},group{};
};

Supply supply(const char* path, std::ostream& rows){
    Supply out;
    Engine r;
    Encode env;
    Segments g;
    Weigh weights;
    Input in;
    Grouper G;
    const V<Pair> empty;
    std::array<std::uint64_t,ARMS> levels{};
    std::uint64_t total=0,issued=0,bytes=0;
    rows<<"block,slot,arm,walk_wall_ns,walk_cpu_ns,group_wall_ns,group_cpu_ns\n";
    each(path,[&](u i,const Block&z,const Lap&l,const Bytes&){
        assert(i==out.data.size());
        emit_runs(z.used,z.symbol,z.p,in);
        g.build(in);weights.build(in,g);assert(weights.valid);
        env.arrange(in,g,weights,empty,false);
        Data b;
        b.gold=l.decoded;
        V<Op> reference;
        Bytes seeds;
        for(u slot=0;slot<ARMS;++slot){
            u a=(i+slot)%ARMS;
            auto s0=Stamp::take();
            r.run(env.p,env.leaves[0],weights.exact,0,MODE[a]);
            auto s1=Stamp::take();
            const V<u>* lanes=nullptr;
            if(NAME[a]!='O') lanes=&G.assign(r.commands,r.top,u(r.loan.size()));
            auto s2=Stamp::take();
            out.walk[a].wall+=s1.w-s0.w; out.walk[a].cpu+=s1.c-s0.c;
            out.group[a].wall+=s2.w-s1.w; out.group[a].cpu+=s2.c-s1.c;
            rows<<i<<','<<slot<<','<<NAME[a]<<','<<s1.w-s0.w<<','<<s1.c-s0.c<<','
                <<s2.w-s1.w<<','<<s2.c-s1.c<<'\n';
            // Same copies and seeds for every arm; only dates and lanes may differ.
            if(reference.empty()){
                seeds=r.loan;
                for(auto&k:r.commands) reference.push_back({k.d,k.s,k.n});
            }else{
                assert(seeds==r.loan && reference.size()==r.commands.size());
                for(u j=0;j<reference.size();++j){
                    auto&k=r.commands[j];
                    assert(reference[j].d==k.d && reference[j].s==k.s && reference[j].n==k.n);
                }
            }
            auto& p=b.arm[a];
            p.last=r.top;
            p.levels.assign(r.top+1,{});
            for(u j=0;j<r.commands.size();++j){
                auto&k=r.commands[j];
                assert(k.t>0 && k.t<=r.top && k.n>8);
                u w=lanes?(*lanes)[j]:k.worker%N;
                auto& level=p.levels[k.t];
                ++level.count;
                level.stream[w].push_back({k.d,k.s,k.n});
            }
            for(u t=1;t<=r.top;++t) levels[a]+=p.levels[t].count>0;
            if(slot==ARMS-1){
                // Independent byte audit of the walk's own command list (outside all clocks).
                auto checked=r.execute(b.gold,z.crc);
                (void)checked;
            }
        }
        b.seed=seeds;
        V<unsigned char> claimed(b.gold.size());
        for(auto&k:reference){
            ++issued; bytes+=k.n;
            for(u j=k.d;j<k.d+k.n;++j){ assert(!claimed[j]); claimed[j]=1; b.seed[j]=b.gold[j]^255; }
        }
        for(u j=0;j<b.seed.size();++j) assert((b.seed[j]!=b.gold[j])==bool(claimed[j]));
        total+=b.gold.size();
        b.dst.reset(static_cast<unsigned char*>(std::aligned_alloc(64,(b.gold.size()+63)/64*64)));
        assert(b.dst);
        out.data.push_back(std::move(b));
    });
    std::cerr<<"blocks bytes calls copied "<<out.data.size()<<' '<<total<<' '<<issued<<' '<<bytes<<'\n';
    assert(out.data.size()==431 && total==209700196 && issued==1962331 && bytes==186630309);
    for(u a=0;a<ARMS;++a)
        std::cerr<<NAME[a]<<" block dates "<<levels[a]<<" walk wall/cpu ms "<<out.walk[a].wall/1e6<<' '
                 <<out.walk[a].cpu/1e6<<" group wall/cpu ms "<<out.group[a].wall/1e6<<' '<<out.group[a].cpu/1e6<<'\n';
    return out;
}

using Events=V<Event>;
Events make(const V<Data>& data,u a){
    Events plan;
    for(u i=0;i<data.size();++i)
        for(u t=1;t<=data[i].arm[a].last;++t)
            if(data[i].arm[a].levels[t].count) plan.push_back({i,t});
    return plan;
}

// Every source byte born at a strictly earlier meeting; no line written in a date is touched by
// another lane in that date. `collapse` merges all dates of a block into one meeting.
bool valid(const V<Data>& data,u a,bool collapse,bool scatter=false){
    for(u i=0;i<data.size();++i){
        auto& b=data[i];
        auto& p=b.arm[a];
        V<u> born(b.seed.size());
        V<u> line((born.size()+63)/64,0),who(line.size());
        for(u t=1;t<=p.last;++t){
            if(!p.levels[t].count) continue;
            u d=collapse?1:t,k=0;
            // scatter: deal the date's copies round robin, ignoring the plan's lanes
            for(u j=0;j<N;++j)for(auto x:p.levels[t].stream[j]){
                u l=scatter?(k++)%N:j;
                for(u q=x.d;q<x.d+x.n;++q) born[q]=d;
                for(u q=x.d/64;q<=(x.d+x.n-1)/64;++q){
                    if(line[q]==d && who[q]!=l) return false;
                    line[q]=d; who[q]=l;
                }
            }
            k=0;
            for(u j=0;j<N;++j)for(auto x:p.levels[t].stream[j]){
                u l=scatter?(k++)%N:j;
                for(u q=x.s/64;q<=(x.s+x.n-1)/64;++q)
                    if(line[q]==d && who[q]!=l) return false;
            }
        }
        for(u t=1;t<=p.last;++t)
            for(auto& lane:p.levels[t].stream)for(auto x:lane)
                for(u q=x.s;q<x.s+x.n;++q) if(born[q]>=(collapse?1:t)) return false;
    }
    return true;
}

void describe(const V<Data>& data,u a,const Events& plan){
    std::uint64_t bound=0;
    std::array<std::uint64_t,N> jobs{},count{};
    for(auto e:plan){
        std::uint64_t worst=0;
        for(u j=0;j<N;++j){
            std::uint64_t s=0;
            for(auto x:data[e.block].arm[a].levels[e.date].stream[j]){ s+=x.n; ++count[j]; }
            jobs[j]+=s; worst=std::max(worst,s);
        }
        bound+=worst;
    }
    std::cerr<<NAME[a]<<" meetings, four-lane sum of max bytes "<<plan.size()<<' '<<bound<<" lanes";
    for(u j=0;j<N;++j) std::cerr<<' '<<count[j]<<'/'<<jobs[j];
    std::cerr<<'\n';
}

int placement(){
    cpu_set_t mask;
    if(sched_getaffinity(0,sizeof(mask),&mask)||CPU_COUNT(&mask)!=1) std::abort();
    return sched_getcpu();
}

std::string order(int r){
    std::string base="DAROP",o;
    for(u i=0;i<ARMS;++i) o+=base[(i+r)%ARMS];
    if(r%2==0) std::reverse(o.begin(),o.end());
    return o;
}

void run(const V<Data>& data,const std::array<Events,ARMS>& plans,int rounds){
    std::cout<<"round,slot,arm,wall_ns,process_ns\n";
    std::array<int,N> ids{};
    #pragma omp parallel num_threads(N)
    {
        assert(omp_get_num_threads()==int(N));
        u lane=omp_get_thread_num();
        ids[lane]=placement();
        #pragma omp barrier
        if(lane==0){
            std::cerr<<"CPUs";
            for(u i=0;i<N;i++){ for(u j=0;j<i;j++) assert(ids[i]!=ids[j]); std::cerr<<' '<<ids[i]; }
            std::cerr<<'\n';
        }
        for(int r=0;r<=rounds;++r){
            auto o=order(r);
            int slot=0;
            for(char name:o){
                ++slot;
                u a=std::find(NAME,NAME+ARMS,name)-NAME;
                const auto& plan=plans[a];
                #pragma omp for schedule(static)
                for(u i=0;i<data.size();++i){
                    auto& b=data[i];
                    std::memcpy(b.dst.get(),b.seed.data(),b.seed.size());
                }
                ns start=0,cpu=0;
                if(!lane){ cpu=now(CLOCK_PROCESS_CPUTIME_ID); start=now(); }
                #pragma omp barrier
                for(u i=0;i<plan.size();++i){
                    auto e=plan[i];
                    auto& b=data[e.block];
                    auto out=b.dst.get();
                    for(const auto& q:b.arm[a].levels[e.date].stream[lane])
                        std::memcpy(out+q.d,out+q.s,q.n);
                    #pragma omp barrier
                }
                ns wall=0;
                if(!lane){ wall=now()-start; cpu=now(CLOCK_PROCESS_CPUTIME_ID)-cpu; }
                assert(placement()==ids[lane]);
                #pragma omp for schedule(static)
                for(u i=0;i<data.size();++i){
                    auto& b=data[i];
                    if(std::memcmp(b.dst.get(),b.gold.data(),b.gold.size())) std::abort();
                }
                if(!lane) std::cout<<r<<','<<slot<<','<<name<<','<<wall<<','<<cpu<<std::endl;
                #pragma omp barrier
            }
        }
    }
}

int driver(const char* path,const char* construct,int rounds){
    std::ofstream rows(construct);
    auto s=supply(path,rows);
    std::array<Events,ARMS> plans;
    for(u a=0;a<ARMS;++a){
        plans[a]=make(s.data,a);
        if(!valid(s.data,a,false)){ std::cerr<<NAME[a]<<" plan rejected\n"; return 1; }
        if(valid(s.data,a,true)){ std::cerr<<NAME[a]<<" collapsed plan accepted\n"; return 1; }
        if(valid(s.data,a,false,true)){ std::cerr<<NAME[a]<<" scattered lanes accepted\n"; return 1; }
        describe(s.data,a,plans[a]);
    }
    std::cerr<<"all plans valid, collapsed and scattered plans rejected\n";
    run(s.data,plans,rounds);
    return 0;
}
}
int main(int argc,char**argv){
    if(argc!=4) return 2;
    return trial::driver(argv[1],argv[2],std::stoi(argv[3]));
}
