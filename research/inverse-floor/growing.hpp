#pragma once
#include "single.hpp"
#include "leafloan.hpp"
#ifdef NDEBUG
#error "Run the experiment with assertions"
#endif
namespace growing{
using namespace sharedloan;
using namespace single;
using C=Channels<1>;
struct Basis{
    Encode env;Machine m;
    u size=0,rounds=0,waits=0,grown=0;
    void load(const Source&s){
        assert(m.bind<Machine::Bind>(s,env,false));
        size=s.size;
        assert(env.order.size()==1&&size<C::limit);
        rounds=waits=grown=0;
    }
    wide bound_cost()const{
        return m.map.v.capacity()*16+4*m.narrow.capacity()+24*m.widecode.capacity()
           +12*m.tails.capacity()+16*m.frames.capacity()+env.output.capacity()
           +20*env.slots.capacity()+4*env.leaves.capacity()+8*env.order.capacity();
    }
    template<class X>static u scan(const X&x){
        Four q(tab.start);
        x.each([&](const b*p,u n){q.add(p,n);});
        return ~ragged::finish(q.close());
    }
    template<class X>static wide fold(const X&x){
        Sum s;x.each([&](const b*p,u n){s.chunk(p,n);});
        return s.finish();
    }
};
struct Direct:Basis{
    void init(const Source&s,u k,u stride){
        assert(k==1&&!stride);load(s);
        if(env.output.size()<size+16){
            grown=size+16-env.output.size();env.output.resize(size+16);
        }
    }
    void run(){assert(m.run<Machine::Bind>(env));}
    template<class F>void each(F f)const{
        assert(env.slots[0].at==0&&env.slots[0].n==size&&env.slots[0].next==0);
        f(env.output.data(),size);
    }
    u check()const{return scan(*this);}
    wide sum()const{return fold(*this);}
    struct Info{u paths=1,reserved=0,used=0,cross=0,split=0;wide held=0,alloc=0;};
    Info info()const{
        return {1,size,size,0,0,sizeof(*this)+bound_cost(),env.output.capacity()};
    }
};
template<bool Joint,u P=4096,class Storage=Pool<P>>struct Walk:Basis{
    // Keep 20 low bits of length and use its spare bits at
    // closure. Keep the old physical width undisturbed.
    static constexpr u busy=32767,done=32768,mask=(1u<<20)-1;
    struct BaseFrame{u id,off,h,raw;};
    struct RichFrame:BaseFrame{Poly before;};
    using Frame=std::conditional_t<Joint,RichFrame,BaseFrame>;
    struct Lane{
        V<Frame> stack;
        End edge;
        u k=0,x=0,w=1,h=0,raw=0,head=inf,top=0;
        C::States effect{};
    };
    struct Path{u left=inf,n=0,next=0,code=0;};
    V<Path> path;
    V<u> jobs;
    V<Lane> lane;
    Storage pool;
    u next=0,finished=0;
    const C&t=table<1>;
    void init(const Source&s,u k,u stride){
        load(s);
        assert(k&&(!stride||std::has_single_bit(stride)));
        pool.reset(size,k);grown=pool.grown;
        if constexpr(Joint)assert(pool.bound*P<=1u<<20);
        path.clear();path.emplace_back();jobs.clear();
        // Form the cuts from the physical singleton names alone,
        // inserting the primary (id zero) in L order.
        auto primary=m.map.id(s.order[0].first);
        assert(primary<m.narrow.size());
        bool placed=false;
        if(stride)for(u id=0;id<m.narrow.size();id+=stride){
            if(!placed&&id>=primary){
                jobs.push_back(env.leaves[0]);placed=true;
                if(id==primary)continue;
            }
            u&z=m.narrow[id],who=path.size(),slot;
            if((z&Machine::low)<Machine::extra){
                slot=m.tails.size();m.tails.push_back({z,1,who});z=Machine::extra|slot;
            }else{
                slot=z&mask;
                assert(m.tails[slot].cut==inf);m.tails[slot].cut=who;
            }
            path.emplace_back();jobs.push_back(slot);
        }
        if(!placed)jobs.push_back(env.leaves[0]);
        assert(path.size()==jobs.size());
        lane.resize(k);
        for(auto&q:lane){
            assert(q.stack.empty());
            q.edge={};q.k=q.x=q.h=q.raw=q.top=0;q.head=inf;q.w=1;q.effect={};
            if constexpr(requires{pool.start(q.edge,0);})pool.start(q.edge,u(&q-lane.data()));
        }
        next=finished=0;
    }
    void issue(Lane&q,u step,u n){
        assert(q.h+n<=size&&q.raw<m.n);
        b a=step>>24;
        if constexpr(Joint)t.letter(q.effect,q.h,a,n);
        pool.fill(q.edge,a,n);
        q.h+=n;q.raw++;q.k=m.key<Machine::Bind>(step);
    }
    void seal(Lane&q){
        assert(!q.stack.empty());
        auto a=q.stack.back();q.stack.pop_back();
        auto&v=m.widecode[a.id];
        u n=q.h-a.h,raw=q.raw-a.raw;
        assert(n<=mask&&raw&&raw<=mask&&v.wt>>16==busy);
        v.step=q.x;
        v.len=n|((raw>>15)<<20);
        v.wt=(v.wt&65535)|((done|(raw&32767))<<16);
        if constexpr(Joint){
            wide word=n<=8?pool.read(q.edge.pos(),n):
                badge::normal(plus(q.effect.z[0],a.before),a.h,q.edge.pos());
            v.donor=u(word);v.mass=u(word>>32);
        }else v.donor=q.edge.pos();
        q.w=q.stack.empty()?1:m.widecode[q.stack.back().id].wt&65535;
        if(a.off){q.x+=a.off;q.k=m.point(q.x);}
    }
    void recall(Lane&q,const Machine::Wide&v,u d){
        u n=v.len&mask,raw=((v.wt>>16)&32767)|((v.len>>20)<<15);
        assert(q.h+n<=size&&q.raw+raw<=m.n);
        if constexpr(Joint){
            wide word=v.donor|(wide(v.mass)<<32);
            q.effect.z[0]=plus(q.effect.z[0],badge::place(word,q.h));
            if(n<=8)pool.write(q.edge,word,n);
            else pool.copy(q.edge,v.mass,n);
        }else pool.copy(q.edge,v.donor,n);
        q.h+=n;q.raw+=raw;
        q.x=v.step+d;q.k=m.point(q.x);
    }
    void tick(Lane&q){
        if(q.head==inf){
            if(next==jobs.size())return;
            auto&r=m.tails[jobs[next++]];
            q.top=q.h;q.head=r.cut;q.effect={};
            assert(q.w==1&&r.cut<path.size());
            issue(q,r.step,r.times);
            return;
        }
        u k=q.k;
        if(k<Machine::base){
            if(q.w!=1){seal(q);return;}
            auto z=m.narrow[k];
            if((z&Machine::low)<Machine::extra){issue(q,z,1);return;}
            auto&v=m.tails[z&mask];
            if(v.cut==inf){issue(q,v.step,v.times);return;}
            auto&r=path[v.cut];
            assert(r.left==inf&&q.stack.empty());
            r.left=q.edge.pos();r.n=q.h-q.top;r.next=q.head;
            if constexpr(Joint)r.code=t.norm(q.effect,q.top)[0];
            q.head=inf;finished++;return;
        }
        u id=k&65535,d=(k-Machine::base)>>16;
        auto&v=m.widecode[id];
        u w=v.wt&65535;
        assert(d<w);
        if(w-d<q.w){seal(q);return;}
        u state=v.wt>>16;
        if(q.w<w){
            if(state&done){recall(q,v,d);return;}
            if(state==busy){waits++;return;}
            if constexpr(Joint)q.stack.push_back({{id,d,q.h,q.raw},q.effect.z[0]});
            else q.stack.push_back({id,d,q.h,q.raw});
            q.w=w;v.wt=w|(busy<<16);
        }
        assert(state<=255);q.x=v.len;
        issue(q,v.step,state);
    }
    void run(){
        while(finished<jobs.size()){
            rounds++;assert(rounds<=4*m.n+1);
            for(auto&q:lane)tick(q);
        }
        u h=0,raw=0;
        for(auto&q:lane){h+=q.h;raw+=q.raw;assert(q.stack.empty());}
        assert(h==size&&raw==m.n&&next==finished);
    }
    template<class F>void each(F f)const{
        u k=0,left=size;
        for(u j=0;j<path.size();j++){
            auto&r=path[k];
            assert((k||!j)&&r.n<=left&&r.left!=inf);
            pool.visit(r.left,r.n,f);
            left-=r.n;k=r.next;
        }
        assert(!left&&!k);
    }
    u check()const{
        if constexpr(!Joint)return scan(*this);
        u k=0,left=size;
        C::States state{};
        for(u j=0;j<path.size();j++){
            auto&r=path[k];
            assert((k||!j)&&r.n<=left&&r.left!=inf);
            left-=r.n;t.add(state,left,{r.code});k=r.next;
        }
        assert(!left&&!k);return t.end(state,size);
    }
    wide sum()const{return fold(*this);}
    Direct::Info info()const{
        wide held=sizeof(*this)+bound_cost()+path.capacity()*sizeof(Path)+jobs.capacity()*sizeof(u)
            +lane.capacity()*sizeof(Lane)+pool.held();
        for(auto&q:lane)held+=q.stack.capacity()*sizeof(Frame);
        return {u(jobs.size()),pool.bound*P,pool.used*P,pool.piece,pool.split,held,pool.held()};
    }
};
}
