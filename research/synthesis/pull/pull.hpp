#pragma once
#include "../feedback/graph.hpp"
namespace pull{
using namespace feedback;
using diag::Bytes;
using Bits=uint64_t;
// A fragment head is created on the very first issue of an interval or
// on splitting it. Heads need never be erased, even after completion.
struct Index{
    vector<Bits> b;
    int probes=0,furthest=0;
    explicit Index(int n):b((n+63)/64){}
    void mark(int i){Bits mask=Bits(1)<<(i&63);assert(!(b[i/64]&mask));b[i/64]|=mask;}
    int previous(int i){
        int k=i/64;Bits x=b[k]&(~Bits(0)>>(63-(i&63)));
        int cost=1;
        while(!x){assert(k);x=b[--k];cost++;}
        furthest=max(furthest,cost);probes+=cost;
        return 64*k+63-__builtin_clzll(x);
    }
};
struct Block{
    int base,width,waiting,next;
    Bytes text;
};
struct Slot{int id=-1,target=-1;};
struct Edge{
    int ticket=-1,first=-1;
};
struct BillOfWork{
    int cuts=0,active=0,peak=0,splits=0,closed=0,updates=0,copies=0,writes=0,sum=0;
    int words=0,moves=0,largetext=0,force=0,early=0,queries=0,lookups=0,first=0;
    int extra=0,maxflight=0,bytes=0,pulls=0,nonhead=0,stops=0,waiting=0,ready=0;
    int longest=0,initial=0,event=0;
};
struct Engine{
    const GraphInput&a;
    Graph g;
    vector<Edge> wire;
    vector<Slot> route;
    vector<Block> word;
    VI order;
    Bytes done;
    Index names;
    BillOfWork z;
    int gate;
    explicit Engine(const GraphInput&in):
        a(in),g(a),wire(g.arcs.size()),done(g.r),names(g.n){
        int mark=0;while(a.e[mark].l!=a.p)mark++;
        assert(a.e[mark].w==1);
        gate=g.mark[mark].in.first;
        bind(gate);
    }
    int make(int base,int w,int at){
        int code=word.size();
        names.mark(base);
        assert(route[base].id<0);
        route[base].id=code;
        word.push_back({base,w,at,-1,{}});
        z.peak=max(z.peak,++z.active);
        return code;
    }
    void bind(int k){
        auto &p=wire[k];
        auto h=g.arcs[k];
        assert(p.ticket<0&&p.first<0);
        p.ticket=route.size();
        route.resize(route.size()+h.len);
        p.first=make(p.ticket,h.len,h.tail);
        z.cuts++;
        z.event++;
    }
    template<class Writer> void execute(int v,Writer &writer){
        assert(!done[v]);
        done[v]=1;
        order.push_back(v);
        auto &p=g.mark[v];
        int start=-1,tail=-1,counter=0;
        z.event++;
        g.each(p.out,[&](Port h,int k){
            auto &u=wire[k];
            if(u.first<0){assert(!done[h.head]||v==h.head);bind(k);writer.reserve(u.ticket,h.len);}
            z.event++;
            if(start<0)start=u.first;
            else word[tail].next=u.first;
            for(int i=u.first;i>=0;i=word[i].next){
                auto &s=word[i];tail=i;
                assert(s.waiting==v);
                s.text.push_back(a.e[v].word-1);counter+=s.width;
                z.updates++;z.event++;
            }
            u.first=-1;
        });
        assert(counter==p.w);
        g.each(p.in,[&](Port h,int k){
            auto &t=wire[k];
            bool closing=t.ticket>=0;
            if(!closing){assert(!done[h.tail]&&t.first<0);t.first=start;}
            int need=h.len,to=t.ticket;
            while(need){
                int b=start;
                assert(b>=0);
                int old=word[b].width,at=word[b].base,take=min(old,need);
                if(old>need){
                    int more=make(at+need,old-need,v);
                    word[more].next=word[b].next;
                    word[more].text=word[b].text;
                    word[b].width=need;
                    word[b].next=more;
                    z.splits++;z.copies+=word[b].text.size();z.event++;
                }
                auto &block=word[b];
                start=block.next;need-=take;
                if(!need)block.next=-1;
                if(closing){
                    for(int r=0;r<take;r++){
                        assert(route[at+r].target<0);
                        route[at+r]={b,to+r};
                    }
                    writer.emit(at,take,to,block.text);
                    z.writes+=take;z.closed++;z.active--;
                    z.sum+=take*block.text.size();
                    z.largetext=max(z.largetext,int(block.text.size()));
                    z.bytes+=block.text.size();
                    z.event+=take;
                    block.waiting=-1;
                    to+=take;
                }else{block.waiting=h.tail;z.moves++;}
            }
        });
        assert(start<0);z.event++;
    }
    // No oracle of strip order. At a miss it suffices to know which node
    // is waiting for a whole interval of tickets including the requested one.
    template<class Writer> Bytes run(Writer& writer){
        writer.reserve(0,1);
        int key=0,at=0;
        Bytes out;out.reserve(g.n);
        while(at<g.n){
            int work=0;
            while(route[key].target<0){
                int p=names.previous(key),b=route[p].id;
                auto&s=word[b];
                assert(s.base==p&&s.waiting>=0&&p<=key&&key<p+s.width);
                z.nonhead+=p!=key;
                z.queries++;
                execute(s.waiting,writer);work++;
                assert(key<int(route.size()));
            }
            if(!z.pulls){z.first=work;z.initial=z.event;}
            if(z.pulls<16)z.early=z.event;
            z.pulls++;z.waiting+=work>0;
            z.longest=max(z.longest,work);
            auto &r=route[key];auto &t=word[r.id].text;
            writer.request(key,r.target,t);
            assert(!t.empty()&&word[r.id].waiting<0);
            int d=min(int(t.size()),g.n-at);
            out.insert(out.end(),t.begin(),t.begin()+d);
            at+=d;key=r.target;
        }
        z.ready=order.size();
        // Finish all unused components for the structural controls.
        for(int i=0;i<g.r;i++)if(!done[i])execute(i,writer);
        assert(!z.active&&z.sum==g.n&&z.writes==int(route.size()));
        assert(z.closed==int(word.size())&&z.cuts+z.splits==z.closed);
        assert(z.splits<=int(g.arcs.size())-g.r);
        assert(z.updates+z.copies==z.bytes);
        return out;
    }
    struct Empty{
        void reserve(int,int){}
        void emit(int,int,int,const Bytes&){}
        void request(int,int,const Bytes&){}
    };
    Bytes run(){Empty x;return run(x);}
    void verify(const Column&c,const Bytes&actual)const{
        diag::Dense ref(c);
        VI which(c.n);
        for(int v=0;v<g.r;v++)std::fill_n(which.begin()+a.e[v].l,a.e[v].w,v);
        int y=c.primary,passed=0;
        Bytes seen(g.r);
        for(auto x:actual){
            assert(ref.f[y]==x);y=ref.psi[y];int node=which[y];
            if(!seen[node]){
                assert(order[passed++]==node);seen[node]=1;
            }
        }
        assert(passed==z.ready);
        int k=0,q=0;do{
            q+=word[route[k].id].text.size();
            k=route[k].target;
        }while(k);
        assert(q==ref.period);
        Bill bill(g,VI(order.rbegin(),order.rend()));
        // The imposed gate may be the one extra cut on a short lap.
        assert(z.writes==bill.mass||z.writes==bill.mass+1);
    }
};
} // namespace pull
