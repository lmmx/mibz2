#pragma once
#include "projection.hpp"
// Two complementary partial maps of the SAME ordered set. Each side sees
// only its incident vertices. Composition happens on the two port lists.
namespace diag {
struct Wire { int l,f,w,a; };
struct Gap { int row,w; }; // row in original coordinates
struct Event { int pos,w; }; // L short index, + for SL and - for LS
struct Atlas {
    vector<Wire> thick;
    vector<int> order;
    vector<Gap> gap[2]; // gaps in L = SL entries, gaps in F = LS exits
    vector<Event> events;
    Cuts cursor{};
    int n=0, m=0, ports=0, root=-1, before=-1;
};
// Sweep increasing L. The two exceptional wires force an SL entry at p.
template<class F> inline void partition(const Column& c,const Plan& plan,int limit,int before,F add) {
    Cuts e{};
    int t=0;
    for (int i=0;i<256;++i) {
        while (t<int(plan.edits.size()) && plan.edits[t].row<plan.cuts[i]) ++t;
        e[i]=t;
    }
    for (auto r:c.runs) {
        int a=c.primary-r.source,b=before-r.source;
        int &k=e[r.symbol],len=r.len;
        int i=0;
        while (i<len) {
            int h=len;
            if (a>=i && a<h) h=a;
            if (b>=i && b<h) h=b;
            int patch=k<int(plan.edits.size())?plan.edits[k].row-r.dest:len;
            if (patch<h) h=patch;
            if (i<h) add(Wire{r.source+i,r.dest+i,h-i,r.symbol},len>limit,-1);
            if (h==len) break;
            assert(h>=i && (patch!=h || h!=b));
            int edit=-1;
            if (h==patch) edit=k++;
            add(Wire{r.source+h,r.dest+h,1,r.symbol},h==b,edit);
            i=h+1;
        }
    }
}
inline int arrival(const Column& c,const Cuts& cuts) {
    // Find P(p) in its letter stream. No inverse table.
    int a=int(std::upper_bound(cuts.begin(),cuts.end(),c.primary)-cuts.begin())-1;
    for (auto r:c.runs) if (r.symbol==a && r.dest+r.len>c.primary) return r.source+c.primary-r.dest;
    throw std::logic_error("missing primary");
}
inline Atlas atlas(const Column& c,const Plan& plan,int limit) {
    Atlas a;
    a.before=arrival(c,plan.cuts);
    if (a.before==c.primary) return a;
    Cuts start{};
    partition(c,plan,limit,a.before,[&](Wire w,bool big,int) {
        if (big) {a.thick.push_back(w); ++start[w.a+1];}
        else a.cursor[w.a+1]+=w.w;
    });
    std::partial_sum(a.cursor.begin(),a.cursor.end(),a.cursor.begin());
    std::partial_sum(start.begin(),start.end(),start.begin());
    a.m=a.cursor.back();
    a.order.resize(a.thick.size());
    for (int j=0;j<int(a.thick.size());++j) a.order[start[a.thick[j].a]++]=j;
    // Co-refine just the two lists of long wires and the gaps.
    int i=0,j=0,s=0,n=int(a.order.size());
    auto gap=[&](int side,int x,int len) {
        auto& g=a.gap[side];
        if (!g.empty() && g.back().row+g.back().w==x) g.back().w+=len;
        else g.push_back({x,len});
    };
    for (int x=0;x<c.n;) {
        int y=c.n;
        bool l=false,f=false;
        if (i<n) {
            auto& v=a.thick[i];
            l=x>=v.l;
            y=std::min(y,v.l+(l?v.w:0));
        }
        if (j<n) {
            auto& v=a.thick[a.order[j]];
            f=x>=v.f;
            y=std::min(y,v.f+(f?v.w:0));
        }
        assert(y>x);
        if (!l && f) {
            gap(0,x,y-x);
            if (x<=c.primary && c.primary<y) a.root=a.ports+c.primary-x;
            a.ports+=y-x;
        } else if (l && !f) gap(1,x,y-x);
        if (l!=f) {
            int sign=f?1:-1;
            if (!a.events.empty() && ((a.events.back().w>0)==f) &&
                a.events.back().pos+std::max(0,a.events.back().w)==s)
                a.events.back().w+=sign*(y-x);
            else a.events.push_back({s,sign*(y-x)});
        }
        if (!l) s+=y-x;
        if (l && a.thick[i].l+a.thick[i].w==y) ++i;
        if (f && a.thick[a.order[j]].f+a.thick[a.order[j]].w==y) ++j;
        if (l||f) a.n+=y-x;
        x=y;
    }
    assert(a.root>=0 && s==a.m && a.n==c.n-a.m+a.ports);
    return a;
}
struct Rule { int l,r,len; }; // both children are in forward order
struct Node { int w,id; int prev[2],next[2]; };
struct Spine {
    vector<Rule> rules;
    vector<Node> nodes;
    int head=-1,steps=0;
    // Local interval elimination, adapted from the journal closed_open.cpp.
    // No original coordinates, short/short identities, or marker gaps remain.
    bool build(const Atlas& a) {
        int h[2]={-1,-1},tail[2]={-1,-1};
        auto append=[&](int s,int v) {
            int u=tail[s];
            if (u<0) h[s]=v; else nodes[u].next[s]=v;
            nodes[v].prev[s]=u;
            nodes[v].next[s]=-1;
            tail[s]=v;
        };
        size_t total=a.thick.size()+a.gap[0].size()+a.gap[1].size();
        nodes.reserve(total);
        for (auto v:a.thick) nodes.push_back({v.w,v.a+1,{},{}});
        int base[2]{};
        for (int s:{0,1}) {
            base[s]=int(nodes.size());
            for (auto g:a.gap[s]) {
                nodes.push_back({g.w,0,{},{}});
                append(1-s,int(nodes.size())-1);
            }
        }
        for (int s:{0,1}) {
            size_t p=0;
            for (int i=0;i<int(a.thick.size());++i) {
                int j=s?a.order[i]:i;
                while (p<a.gap[s].size() && a.gap[s][p].row<(s?a.thick[j].f:a.thick[j].l)) append(s,base[s]+int(p++));
                append(s,j);
            }
            while (p<a.gap[s].size()) append(s,base[s]+int(p++));
        }
        rules.reserve(257+total*2);
        rules.resize(257,Rule{0,0,1});
        rules[0].len=0;
        auto remove=[&](int s,int i) {
            int p=nodes[i].prev[s],q=nodes[i].next[s];
            if (p<0) h[s]=q; else nodes[p].next[s]=q;
            if (q<0) tail[s]=p; else nodes[q].prev[s]=p;
        };
        for (int rem=a.n;rem;) {
            int x=tail[0],y=tail[1];
            if (x==y || x<0 || y<0) return false;
            int s=nodes[x].w<=nodes[y].w?0:1;
            int i=tail[s],j=tail[1-s],u=nodes[x].id,v=nodes[y].id;
            auto& t=nodes[i];
            auto& w=nodes[j];
            if (t.w>rem) return false;
            rem-=t.w; ++steps;
            t.id=u+v;
            if (u && v) {
                t.id=int(rules.size());
                rules.push_back({u,v,rules[u].len+rules[v].len});
            }
            remove(s,i);
            int q=w.next[s];
            t.prev[s]=j; t.next[s]=q; w.next[s]=i;
            if (q<0) tail[s]=i; else nodes[q].prev[s]=i;
            w.w-=t.w;
            if (!w.w) {remove(0,j); remove(1,j);}
        }
        int p=0;
        for (int v=h[1];v>=0;v=nodes[v].next[1]) {
            nodes[v].prev[1]=p;
            p+=nodes[v].w;
        }
        head=h[0];
        return p==a.ports;
    }

};
}
