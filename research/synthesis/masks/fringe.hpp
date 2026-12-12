#pragma once
#include "place.hpp"
namespace masks {
struct Strand {
    int u;  // old endpoint vertex
    int chord; // old chord index, negative means terminal
    int at; // old terminal or new chord slot, global in its layer
    int k;
    int link[2]={-1,-1}; // neighbour at lower / higher slot
};
struct Ribbon {
    int end[2]={-1,-1};
    int w=0;
};
struct Bill2 {
    int hole=0,unselected=0,broken=0,cuts=0,visits=0,splits=0;
    int pairs=0,ignored=0,exits=0,entries=0,whole=0;
    int tokens=0,words=0,middle=0;
};
struct Side {
    int x,y,k,word;
};
struct Rim {
    // Flags on the two dimensions are 1 for a deeper-layer chord.
    vector<Side> part[2][2];
    void add(int x,int y,int k,int word,bool from,bool to){
        assert(!from||!to);part[from][to].push_back({x,y,k,word});
    }
};
struct Fringe {
    Core& c;Place& t;Rim& r;
    const Graph& g;Graph& out;
    vector<Strand> a;
    vector<Ribbon> give;
    Bill2 b;
    explicit Fringe(Place& q,Rim& u):c(q.s),t(q),r(u),g(c.g),out(c.out),give(g.order()){}
    void join(Ribbon& x,Ribbon y){
        if(!y.w)return;
        if(!x.w){x=y;return;}
        a[x.end[1]].link[1]=y.end[0];a[y.end[0]].link[0]=x.end[1];
        x.end[1]=y.end[1];x.w+=y.w;
    }
    Ribbon put(int u,int chord,int at,int k){
        int i=a.size();a.push_back({u,chord,at,k});
        b.hole+=chord<0;b.unselected+=chord>=0;
        return {{i,i},k};
    }
    // Split immediately before offset j within strand i. Return
    // the pair of indices at the cut, severing the two links.
    std::pair<int,int> cut(int i,int j){
        int l=-1,h=-1;
        if(!j){h=i;l=a[i].link[0];}
        else if(j==a[i].k){l=i;h=a[i].link[1];}
        else{
            assert(j>0&&j<a[i].k);++b.splits;
            Strand z=a[i];z.at+=j;z.k-=j;a[i].k=j;
            int w=z.link[1];
            l=i;h=a.size();a.push_back(z);
            if(w>=0)a[w].link[0]=h;
        }
        assert(l>=0&&h>=0);
        a[l].link[1]=a[h].link[0]=-1;
        return {l,h};
    }
    Ribbon take(Ribbon& x,int w){
        assert(w>0&&w<=x.w);
        if(w==x.w){Ribbon y=x;x={};return y;}
        ++b.cuts;
        int d=w>x.w-w,k=d?x.w-w:w;
        int i=x.end[d];
        while(k>a[i].k){++b.visits;k-=a[i].k;i=a[i].link[1-d];}
        auto [l,h]=cut(i,d?a[i].k-k:k);
        int left=x.end[0];
        if(i==x.end[1]&&i==l&&a[h].link[1]<0)x.end[1]=h;
        x.end[0]=h;x.w-=w;
        return {{left,l},w};
    }
    void consume(Ribbon& x,int w,int d){
        int i=x.end[d];
        x.w-=w;a[i].k-=w;
        if(a[i].k){if(!d)a[i].at+=w;return;}
        if(!x.w){x={};return;}
        int j=a[i].link[1-d];assert(j>=0);x.end[d]=j;a[j].link[d]=-1;
    }
    void zip(int u,Ribbon& x,Ribbon& y,int d){
        while(x.w&&y.w){
            auto l=a[x.end[d]],h=a[y.end[d]];
            int w=std::min(l.k,h.k);
            int i=l.at+(d?l.k-w:0),j=h.at+(d?h.k-w:0);
            bool v=l.chord>=0,z=h.chord>=0;++b.pairs;
            if(v&&z){
                // Erase the pairing immediately. A mark at each end
                // suffices to recover a common aggregated path later.
                out.ports[OUT].ones(i,w);out.ports[IN].ones(j,w);
                ++b.ignored;c.b.cc+=w;
            }else{
                b.exits+=v;b.entries+=z;b.whole+=!(v||z);
                int f=z?g.e[h.chord].label:0;
                int name=t.w.path(t.base+l.u,t.base+h.u,t.base+u,f,b.words);
                r.add(i,j,w,name,v,z);
                if(v)c.b.ct+=w;
                else if(z)c.b.tc+=w;
                else c.b.tt+=w;
            }
            consume(x,w,d);consume(y,w,d);
        }
    }
    // Iterate in slot order, separating only holes and edge changes.
    template<class F> void list(int u,int side,F visit){
        int i=g.base[u],limit=i+g.v[u].w;
        int e=g.v[u].l[side].a,j=0;
        while(i<limit){
            int p=i;
            bool active=g.ports[side].get(i);
            do{
                int k=std::min(limit-i,64);
                U m=g.ports[side].load(i,k);
                if(active)m=(~m)&low(k);
                if(m){i+=__builtin_ctzll(m);break;}
                i+=k;
            }while(i<limit);
            if(!active){visit(-1,p,i-p);continue;}
            while(p<i){
                assert(e>=0);
                int w=std::min(i-p,g.e[e].w-j);
                visit(e,j,w);
                p+=w;j+=w;
                if(j==g.e[e].w){j=0;e=g.e[e].next[side];}
                else ++b.broken;
            }
        }
        assert(e<0&&!j);
    }
    void vertex(int u){
        int parent=t.parent[u],d=parent<0?OUT:int(g.e[parent].at[IN]==u);
        auto get=[&](int j,int pos,int w){
            if(j<0)return put(u,-1,pos,w);
            int k=t.index[j];
            if(k>=0)return put(u,j,out.base[k]+pos,w);
            return take(give[g.e[j].peer(u)],w);
        };
        Ribbon q,suffix;
        list(u,1-d,[&](int j,int x,int w){join(q,get(j,x,w));});
        assert(q.w==g.v[u].w);
        int remains=0;
        list(u,d,[&](int j,int x,int w){
            if(j==parent&&j>=0){
                if(x+w==g.e[j].w)remains=w;
                else join(give[u],take(q,w));
            }else{
                Ribbon h=get(j,x,w);
                if(remains)join(suffix,h);
                else{
                    if(d==IN)zip(u,h,q,0);else zip(u,q,h,0);
                    assert(!h.w);
                }
            }
        });
        if(d==IN)zip(u,suffix,q,1);else zip(u,q,suffix,1);
        assert(!suffix.w&&q.w==remains);
        join(give[u],q);assert(give[u].w==(parent<0?0:g.e[parent].w));
    }
    void run(){
        c.p.greedy(false);
        for(int i=0;i<g.size();i++)if(c.p.state[i]!=TREE){
            out.state(g.e[i].w);++c.b.chords;
        }else c.b.removed+=g.e[i].w;
        t.prepare_order();
        for(int i:t.queue)vertex(i);
        b.tokens=a.size();
        for(int i=0;i<out.order();i++){
            c.b.births+=out.ports[IN].count(out.base[i],out.v[i].w)>0;
            c.b.deaths+=out.ports[OUT].count(out.base[i],out.v[i].w)>0;
        }
        assert(c.b.tc==c.b.ct&&c.b.cc==out.slots()-c.b.ct);
        assert(c.b.tt==g.slots()-g.n-c.b.tc);
        t.complete();
        b.middle=t.b.labels;
    }
};
}
