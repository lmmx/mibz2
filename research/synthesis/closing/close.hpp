#pragma once
#include "../feedback/graph.hpp"
namespace closing {
using namespace feedback;
using Bytes=diag::Bytes;
struct Page{
    int head=-1,tail=-1;
    bool empty()const{return head<0;}
};
struct Track{
    int next,lo,width;
    Bytes word;
};
struct Program{
    struct Code{int next,record;};
    vector<Code> route;
    vector<Bytes> spell;
    int start=-1;
    int reserve(int n){
        int t=int(route.size());route.resize(t+n,{-1,-1});return t;
    }
    template<bool backward>void emit(int k,Track&u){
        if constexpr(backward)std::reverse(u.word.begin(),u.word.end());
        int i=int(spell.size());
        spell.push_back(std::move(u.word));
        int dst=backward?k:u.lo,src=backward?u.lo:k;
        for(int j=0;j<u.width;j++){
            assert(route[dst+j].next<0);
            route[dst+j]={src+j,i};
        }
    }
    Bytes raw(int n)const{
        Bytes out;out.reserve(n);int x=start;
        assert(x>=0);
        while(int(out.size())<n){
            auto b=route[x];x=b.next;
            auto&word=spell[b.record];assert(!word.empty());
            int m=min(n-int(out.size()),int(word.size()));
            out.insert(out.end(),word.begin(),word.begin()+m);
        }
        return out;
    }
};
struct Work{
    int frames=0,self=0,cuts=0,visits=0,names=0,spills=0;
    int closed=0,live=0,peak=0,alphabet=0,depth=0;
    int adds=0,copies=0,maxlen=0,pages=0,clones=0;
    int64_t paid=0;
};
struct Reader{
    const GraphInput&data;
    Graph g;
    struct PortState{int cut=-1;Page values;};
    vector<PortState> edge;
    vector<Track> pool;
    VI free0;
    Work z;
    Program p;
    int mark=-1;
    explicit Reader(const GraphInput&a):data(a),g(a),edge(g.arcs.size()){
        for(int i=0;i<g.r;i++)if(a.e[i].l==a.p)mark=i;
        assert(mark>=0&&g.mark[mark].w==1);
    }
    int fresh(int slot,int w){
        int i;
        if(free0.empty()){i=int(pool.size());pool.push_back({-1,slot,w,{}});}
        else{
            i=free0.back();free0.pop_back();
            auto &t=pool[i];t.next=-1;t.lo=slot;t.width=w;t.word.clear();
        }
        z.peak=max(z.peak,++z.live);return i;
    }
    void bind(int k){
        auto e=g.arcs[k];
        auto &h=edge[k];
        int lo=p.reserve(e.len);
        z.cuts++;z.visits+=e.len;
        assert(h.cut<0&&h.values.empty());
        h.cut=lo;
        if(e.head==mark){assert(e.len==1&&p.start<0);p.start=lo;}
        int t=fresh(lo,e.len);h.values={t,t};
        z.self+=e.tail==e.head;
    }
    void merge(Page&to,Page&from){
        assert(!from.empty()&&pool[from.tail].next<0);
        if(to.empty())to=from;
        else{
            pool[to.tail].next=from.head;to.tail=from.tail;
        }
        from={};
    }
    int take_one(Page&l,int width){
        int x=l.head;assert(x>=0&&width>0);
        if(pool[x].width<=width){
            l.head=pool[x].next;pool[x].next=-1;
            if(l.head<0)l.tail=-1;
            return x;
        }
        int y=fresh(pool[x].lo,width);
        pool[y].word=pool[x].word;
        pool[x].lo+=width;pool[x].width-=width;
        z.clones++;z.copies+=pool[y].word.size();
        return y;
    }
    template<bool backward> void close(int i){
        auto &a=g.mark[i];
        Page all;int total=0;
        auto collect=backward?a.in:a.out;
        auto deliver=backward?a.out:a.in;
        g.each(collect,[&](Port,int k){merge(all,edge[k].values);});
        for(int t=all.head;t>=0;t=pool[t].next){
            auto &u=pool[t];total+=u.width;z.adds++;
            u.word.push_back(Byte(data.e[i].word-1));
        }
        assert(total==a.w);
        g.each(deliver,[&](Port h,int k){
            auto &target=edge[k];
            int base=target.cut;
            assert(target.values.empty());
            int left=h.len;
            while(left){
                int cur=take_one(all,left);
                auto &t=pool[cur];left-=t.width;
                if(base>=0){
                    z.closed++;z.maxlen=max(z.maxlen,int(t.word.size()));
                    z.paid+=int64_t(t.width)*t.word.size();
                    p.emit<backward>(base,t);
                    base+=t.width;z.live--;free0.push_back(cur);
                }else{
                    Page one{cur,cur};merge(target.values,one);
                }
            }
        });
        assert(all.empty());z.frames++;
    }
    template<bool backward>void run(){
        struct Frame{int node,at,end;};
        vector<Frame> stack;
        Bytes state(g.r);
        auto open=[&](int i){
            state[i]=1;
            auto s=backward?g.mark[i].in:g.mark[i].out;
            stack.push_back({i,s.first,s.past});
            z.depth=max(z.depth,int(stack.size()));
        };
        auto work=[&](int v){
            if(state[v])return;
            open(v);
            while(!stack.empty()){
                auto &f=stack.back();
                if(f.at==f.end){
                    close<backward>(f.node);
                    state[f.node]=2;stack.pop_back();
                }else{
                    int k=f.at++;
                    auto h=g.arcs[k];int j=backward?h.tail:h.head;
                    if(state[j]==1)bind(k);
                    else if(!state[j])open(j);
                }
            }
        };
        // The port whose physical rank is primary must have a name.
        // Backwards DFS needs that port's LF tail, not its head.
        int bottom=backward?g.arcs[g.mark[mark].in.first].tail:mark;
        int gate=g.mark[mark].in.first;
        // The tail strip may be wider than one. Invoking a different
        // root above it is safe only if every arc to it becomes a cut.
        // Force the source of the reverse search to be entered last.
        int first=bottom;
        if(first!=g.big){
            state[first]=1;
            work(g.big);
            state[first]=0;
        }
        work(first);
        for(int i=0;i<g.r;i++)work(i);
        assert(edge[gate].cut==p.start&&p.start>=0);
        for(auto&e:edge)assert(e.values.empty());
        for(auto q:p.route)assert(q.next>=0&&q.record>=0);
        assert(!z.live&&z.closed==z.cuts+z.clones&&z.clones<=int(g.arcs.size())-g.r);
        assert(z.frames==g.r&&z.paid==g.n);
        assert(int(p.spell.size())==z.closed);
        int val=0;for(auto&s:p.spell)val+=s.size();
        assert(val==z.adds+z.copies);
        z.names=0;for(auto&s:p.spell)z.names+=int(s.capacity());
    }
};
}// namespace closing
