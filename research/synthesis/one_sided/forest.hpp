#pragma once
#include "direct.hpp"
namespace towers {
using namespace direct;
struct Range {
    int left, right, wire, shift; // dummy wire -1 means a hole
};
struct Partition {
    vector<Range> part;
    int k=0;
    vector<int> at;
    explicit Partition(const Atlas& g,int way){
        int n=g.n;
        auto gap=[&](int l,int h){
            if(l<h){part.push_back({l,h,-1,k-l});k+=h-l;}
        };
        int l=0;
        for(int j=0;j<int(g.thick.size());j++){
            int i=way?j:g.order[j];
            auto s=g.thick[i];int x=way?s.l:s.f,y=way?s.f:s.l;
            gap(l,x);part.push_back({x,x+s.w,i,y-x});l=x+s.w;
        }
        gap(l,n);assert(k==g.ports);
        int i=0;
        for(int x=0;x<n;x+=64){
            while(part[i].right<=x)++i;
            at.push_back(i);
        }
    }
    int find(int x)const{
        int i=at[x>>6];
        while(x>=part[i].right)++i;
        return i;
    }
};
struct Cell {
    int a,w,p,r,x; // lane in its wire, width, parent, original clock, raw post-step left
    int wire;
    bool pay=false,wide=false;
};
struct Leaf {int x,y,w,p;};
struct Tree {
    vector<Cell> c;
    vector<vector<int>> ids;
    vector<Leaf> end;
    int roots=0,area=0;
    // way 0 starts at L holes and grows prefixes (U) through F to L.
    // way 1 starts at F holes and grows suffixes (V) through L to F.
    Tree(const Atlas&g,int way,const Partition& t):ids(g.thick.size()){
        int k=0;
        for(auto r:g.gap[way]) {
            c.push_back({0,r.w,-1,k,r.row,-1,true,true});
            k+=r.w;
        }
        assert(k==g.ports);
        roots=c.size();
        for(int i=0;i<int(c.size());i++){
            auto z=c[i];
            int x=z.x;
            for(int j=t.find(x);x<z.x+z.w;++j){
                auto v=t.part[j];
                assert(v.left<=x && x<v.right);
                int w=std::min(z.x+z.w,v.right)-x;
                int r=z.r+x-z.x;
                if(v.wire<0)end.push_back({r,x+v.shift,w,i});
                else{
                    ids[v.wire].push_back(c.size());
                    c.push_back({x-v.left,w,i,r,x+v.shift,v.wire});
                    area+=w;
                    assert(area<=g.n-g.ports);
                }
                x+=w;
            }
        }
        for(auto&v:ids)std::sort(v.begin(),v.end(),[&](int i,int j){return c[i].a<c[j].a;});
    }
    int size()const{return int(c.size())-roots;}
    bool closed()const{
        for(int i=roots;i<int(c.size());i++)if((c[i].pay&&!c[c[i].p].pay)||(c[i].wide&&!c[c[i].p].wide))return false;
        return true;
    }
};
struct Bill {
    int matched=0,local=0,both=0,arcs=0,simples=0;
    int uonly=0,vonly=0,equal=0,overlap=0;
    int selected[2]{},wide[2]{},mixed=0,back=0,none=0,both_steps=0;
};
struct Link {int u,v,l,h;};
struct Graph {
    vector<Link> e;
    vector<int> parent,child,first,queue;
    void solve(Tree& a,Tree& b,int k,int w,Bill& pay,bool maximum=true){
        const auto& u=a.ids[k];
        const auto& v=b.ids[k];
        int n=int(u.size()),m=int(v.size());
        parent.assign(n,-1);child.assign(m,-1);first.assign(n+1,-1);e.clear();queue.clear();
        int count=0,i=0,j=0;
        for(int x=0;x<w;){
            auto& c=a.c[u.at(i)];auto& d=b.c[v.at(j)];
            assert(c.a<=x&&d.a<=x);
            int y=std::min(c.a+c.w,d.a+d.w);
            assert(y>x);
            if(first[i]<0)first[i]=int(e.size());
            e.push_back({i,j,x,y});
            if(parent[i]<0&&child[j]<0){parent[i]=j;child[j]=i;++count;}
            if(c.w>=d.w)c.wide=true;else d.wide=true;
            if(c.a+c.w==y)i++;
            if(d.a+d.w==y)j++;
            x=y;
        }
        assert(i==n&&j==m);
        first[n]=int(e.size());
        for(int t:v)b.c[t].pay=false;
        for(int h=0;h<n;h++){
            auto& c=a.c[u[h]];
            c.pay=parent[h]>=0;
            if(!c.pay)queue.push_back(h);
        }
        // Reachability from unmatched U gives the U-maximal min cover.
        // Using transposition below produces the opposite extremal choice.
        for(int h=0;h<int(queue.size());h++){
            int t=queue[h];
            for(int f=first[t];f<first[t+1];f++){
                int j=e[f].v;assert(child[j]>=0);
                if(b.c[v[j]].pay)continue;
                b.c[v[j]].pay=true;
                int p=child[j];assert(a.c[u[p]].pay);
                a.c[u[p]].pay=false;queue.push_back(p);
            }
        }
        int l=0,r=0;
        for(int p:u)l+=a.c[p].pay;
        for(int p:v)r+=b.c[p].pay;
        assert(l+r==count);
        for(auto [i,j,x,y]:e){
            auto& c=a.c[u[i]];auto& d=b.c[v[j]];
            assert((c.pay||d.pay)&&(c.wide||d.wide));
            if(c.pay&&d.pay){pay.both++;pay.both_steps+=y-x;}
        }
        pay.matched+=count;pay.arcs+=int(e.size());pay.simples+=e.size()==1;
        pay.selected[!maximum]+=l;pay.selected[maximum]+=r;
        pay.local+=std::min(n,m);
        pay.mixed+=l&&r;
        if(!r)++pay.uonly;
        if(!l)++pay.vonly;
        pay.equal+=n==m;
    }
};
struct Bands {
    struct Pair {int x,y,w,l,h;};
    vector<Pair> result;
    // Select the LAST paid prefix on every trajectory. The oracle has
    // both forests, including unpaid nodes. Do not count this as acquisition.
    Bands(const Atlas&g,Tree& a,Tree& b,Bill& t){
        for(auto z:a.end)if(a.c[z.p].pay){
            result.push_back({z.x,z.y,z.w,z.p,-1});t.none+=z.p<a.roots;
        }
        for(int k=0;k<int(g.thick.size());k++){
            auto& u=a.ids[k];auto& v=b.ids[k];
            int j=0;
            for(int i:u){
                auto& h=a.c[i];
                if(h.pay||!a.c[h.p].pay)continue;
                for(int x=h.a;x<h.a+h.w;){
                    while(b.c[v[j]].a+b.c[v[j]].w<=x)++j;
                    int z=v[j];auto& w=b.c[z];assert(w.pay);
                    int y=std::min(h.a+h.w,w.a+w.w);
                    result.push_back({h.r+x-h.a,w.r+x-w.a,y-x,h.p,z});
                    t.back+=h.p<a.roots;
                    t.overlap+=h.p>=a.roots;
                    x=y;
                }
            }
        }
    }
    void check(const Atlas&g,const Chart&oracle,const Tree& u,const Tree& v) {
        std::sort(result.begin(),result.end(),[](auto a,auto b){return a.y<b.y;});
        int y=0;
        assert(result.size()==oracle.b.size());
        int bs=0;
        for(auto [r,s,w,l,h]:result) {
            auto q=oracle.b[bs++];
            assert(q.x==r&&q.w==w&&y==s);
            int cut=q.s;
            for(int i=h;i>=v.roots;i=v.c[i].p)++cut;
            int left=cut,right=cut;
            for(int i=l;i>=u.roots;i=u.c[i].p){
                assert(u.c[i].pay&&left<q.s+q.n);
                assert(oracle.bytes[left++]==g.thick[u.c[i].wire].a);
            }
            for(int i=h;i>=v.roots;i=v.c[i].p){
                assert(v.c[i].pay&&right>q.s);
                assert(oracle.bytes[--right]==g.thick[v.c[i].wire].a);
            }
            assert(left==q.s+q.n&&right==q.s);
            y+=w;
        }
        assert(y==g.ports);
    }
};
inline Bill test(const Atlas&g,const Chart&oracle,Tree&a,Tree&b,bool flip=false){
    Bill t; Graph r;
    for(int i=0;i<int(g.thick.size());i++){
        int w=g.thick[i].w;
        if(flip)r.solve(b,a,i,w,t,false);else r.solve(a,b,i,w,t);
    }
    for(auto h:a.c)if(h.wire>=0)t.wide[0]+=h.wide;
    for(auto h:b.c)if(h.wire>=0)t.wide[1]+=h.wide;
    assert(a.closed()&&b.closed());
    Bands p(g,a,b,t);p.check(g,oracle,a,b);
    return t;
}
}
