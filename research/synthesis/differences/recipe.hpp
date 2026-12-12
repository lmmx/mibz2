#pragma once
#include "../diagonal/projection.hpp"
namespace crossing {
using namespace diag;
struct Bits {
    vector<uint64_t> b;
    explicit Bits(int n):b((n+63)/64){}
    void set(int i){b[i>>6]|=uint64_t(1)<<(i&63);}
    bool test(int i)const{return (b[i>>6]>>(i&63))&1;}
};
struct Stats {
    int tiles=0, switches=0, chains=0, intervals=0, units=0, steps=0, ties=0, lists=0;
    int root=0, copies=0, copied=0, pieces=0, waves=0, maxspan=0, peak=0;
    long long tests=0,probes=0,scanned=0;
};
struct Tile {
    int l,f,w,a; // original letter a, F source and L arrival
    int label, height; // after the diagonal edit, or a singleton at the cut
    int head=-1,body=-1,enter=-1,leave=-1;
    bool switched=false;
};
struct Segments {
    int n,root=-1;
    vector<Tile> r;
    vector<int> order;
    explicit Segments(const Column& c,const Plan& plan,bool change,Stats& s):n(c.n){
        Cuts cursor{};
        int next=0;
        for(int a=0;a<256;a++) {
            while(next<int(plan.edits.size())&&plan.edits[next].row<plan.cuts[a])++next;
            cursor[a]=next;
        }
        Cuts count{};
        Bits starts(n),used(n);
        for(auto t:c.runs){
            int a=t.symbol;
            auto add=[&](int x,int w,int label,int height) {
                assert(w>0);
                r.push_back({t.source+x,t.dest+x,w,a,label,height});
                starts.set(t.dest+x);++count[a+1];
            };
            int& k=cursor[a];
            for(int x=0;x<t.len;){
                int z=t.len;
                if(t.source+x<=c.primary)z=std::min(z,c.primary-t.source);
                if(k<int(plan.edits.size()))z=std::min(z,plan.edits[k].row-t.dest);
                assert(z>=x);
                if(z>x)add(x,z-x,a,1);
                if(z==t.len)break;
                if(k<int(plan.edits.size())&&plan.edits[k].row==t.dest+z){
                    auto e=plan.edits[k++];add(z,1,e.value,e.copies);
                } else add(z,1,a,1);
                x=z+1;
            }
        }
        s.tiles=r.size();
        int previous[256];std::fill_n(previous,256,-1);
        std::partial_sum(count.begin(),count.end(),count.begin());
        order.resize(r.size());
        // A selected transition u->x changes parent(x) to P(u-1). It must
        // neither consume an already changed parent nor disrupt a good site.
        for(int i=0;i<int(r.size());i++){
            auto& t=r[i];
            order[count[t.a]++]=i;
            int j=previous[t.a];
            if(change && j>=0 && t.l!=c.primary && t.l!=t.f &&
               t.height==1 && t.label==t.a && starts.test(t.l) &&
               !used.test(t.l)&&!used.test(t.f)) {
                auto& v=r[j];
                assert(v.f+v.w==t.f);
                if(v.l+v.w<t.l && v.l+v.w-1!=c.primary && v.height==1 && v.label==t.a){
                    used.set(t.l);used.set(t.f);
                    t.switched=true;++s.switches;
                }
            }
            previous[t.a]=i;
            if(!t.switched){
                t.head=s.chains++;
                if(t.l==c.primary)root=t.head;
            }
        }
        assert(root>=0&&r[0].head==0);
        s.root=root;
    }
};
struct Item {
    int offset=0;       // decoded offset assigned by the reduced path
    int width=0;        // number of one-letter copies before terminal
    int next=-1;        // chain at the arrival of terminal
    int donor=-1, add=0;// owner and offset of predecessor rank
    int label=0,height=0;// word on transition INTO this chain
};
// Marks always belong to the rightmost lane. Store adjacent offsets as
// differences so a join patches at most one link.
struct Mark {int next=-1,delta=0;};
struct Basic {
    int begin=-1,end=-1,len=0;
};
struct Listed : Basic {
    int first=-1,last=-1,lo=0,hi=0;
};
struct Extreme : Basic {
    int slack=1000000000, witness=-1, depth=-1;
};
// Both operands are aligned on their rightmost lanes. The same minimizer
// certifies every retained lane because their slacks all have slope one.
template<bool extreme=false> struct Transport {
    using Value=std::conditional_t<extreme,Extreme,Listed>;
struct Arc {
    int width;
    int prev[2]={-1,-1},next[2]={-1,-1};
    Value v;
};
    vector<Arc> a;
    vector<Mark> marks;
    vector<Item> items;
    int top[2]={-1,-1},tail[2]={-1,-1};
    Stats& stats;
    explicit Transport(Stats& s):marks(extreme?0:s.chains),items(s.chains),stats(s){}
    int make(int w,int dur,int begin=-1,int end=-1){
        int i=a.size();a.push_back({w,{-1,-1},{-1,-1},{begin,end,dur}});
        return i;
    }
    void append(int s,int i){
        int j=tail[s];
        if(j<0)top[s]=i;else a[j].next[s]=i;
        a[i].prev[s]=j;tail[s]=i;
    }
    void remove(int s,int i){
        int l=a[i].prev[s],r=a[i].next[s];
        if(l<0)top[s]=r;else a[l].next[s]=r;
        if(r<0)tail[s]=l;else a[r].prev[s]=l;
        a[i].prev[s]=a[i].next[s]=-1;
    }
    void insert(int s,int left,int i) {
        int right=a[left].next[s];
        a[i].prev[s]=left;a[i].next[s]=right;
        a[left].next[s]=i;
        if(right<0)tail[s]=i;else a[right].prev[s]=i;
    }
    void replace(int s,int old,int i){
        int l=a[old].prev[s],r=a[old].next[s];
        if(l<0)top[s]=i;else a[l].next[s]=i;
        if(r<0)tail[s]=i;else a[r].prev[s]=i;
        a[i].prev[s]=l;a[i].next[s]=r;
    }
    Value concat(Value x,const Value& y){
        assert(x.end<0&&y.begin<0);
        if constexpr(extreme){
            if(y.slack<x.slack) {
                x.slack=y.slack;x.witness=y.witness;x.depth=x.len+y.depth;
            }
        } else if(y.first>=0){
            if(x.last<0){x.first=y.first;x.lo=x.len+y.lo;}
            else {marks[x.last]={y.first,x.len+y.lo-x.hi};++stats.lists;}
            x.last=y.last;x.hi=x.len+y.hi;
        }
        x.end=y.end;x.len+=y.len;return x;
    }
    void finish(const Value& v){
        assert(v.begin>=0 && v.end>=0 && v.len>=1 && items[v.begin].next<0);
        auto& t=items[v.begin];
        t.next=v.end;t.width=v.len-1;
        if constexpr(extreme){
            if (t.width) {
                assert(v.witness>=0&&v.slack>0&&v.depth>=1&&v.depth<=t.width);
                t.donor=v.witness;t.add=-v.depth;
            }
        } else {
        int o=v.lo;
        for(int j=v.first;j>=0;j=marks[j].next){
            assert(items[j].donor<0&&o<v.len);
            items[j].donor=v.begin;items[j].add=o;
            o+=marks[j].delta;
        }
        }
    }
    // Domain = 0 in F order, image = 1 in L order. As in gap contraction,
    // resolve each coincident head and terminal before doing strict steps.
    bool run(Segments& g){
        a.reserve(g.r.size()+2*size_t(stats.chains));
        int last=-1;
        for(auto& t:g.r){
            if(t.head>=0){
                items[t.head].label=t.label;items[t.head].height=t.height;
                if constexpr(!extreme)if(t.l>0){
                    assert(last>=0);
                    auto& v=a[last].v;v.first=v.last=t.head;
                }
                last=t.enter=make(1,1,t.head);
                t.leave=make(1,0,-1,t.head);
            }
            int w=t.w-(t.head>=0);
            if(w){
                last=t.body=make(w,1);++stats.intervals;
                if constexpr(extreme) {
                    assert(t.head>=0&&t.height==1&&t.label==t.a);
                    auto& v=a[last].v;v.slack=w;v.witness=t.head;v.depth=0;
                }
            }
        }
        int j=0;
        for(int k:g.order){
            auto& t=g.r[k];
            if(t.head>=0){
                while(j<int(g.r.size())&&g.r[j].l<t.f)++j;
                if(j<int(g.r.size()) && g.r[j].l==t.f && g.r[j].head>=0){
                    auto& b=g.r[j];
                    finish(concat(a[b.enter].v,a[t.leave].v));
                    b.enter=t.leave=-1;
                    ++stats.units;
                }
            }
            if(t.leave>=0)append(0,t.leave);
            if(t.body>=0)append(0,t.body);
        }
        for(auto& t:g.r){
            if(t.enter>=0)append(1,t.enter);
            if(t.body>=0)append(1,t.body);
        }
        int left=g.n-stats.units;
        while(left){
            int x=tail[1],y=tail[0];
            if(x<0||y<0||x==y)return false; // unattached horizontal cycle
            int u=a[x].width,v=a[y].width;
            assert(u>0&&v>0&&std::min(u,v)<=left);
            left-=std::min(u,v);++stats.steps;
            auto joined=concat(a[x].v,a[y].v);
            if(u==v){
                ++stats.ties;
                remove(1,x);remove(0,y);
                if(joined.begin>=0&&joined.end>=0)finish(joined);
                else if(joined.begin>=0)a[y].v=joined;
                else if(joined.end>=0)a[x].v=joined;
                else {replace(0,x,y);a[y].v=joined;}
            } else {
                int s=u<v?1:0,i=u<v?x:y,k=u<v?y:x;
                remove(s,i);insert(s,k,i);
                a[k].width-=a[i].width;
                if constexpr(extreme) {
                    auto& v=a[k].v;v.slack-=a[i].width;
                    assert(v.slack>=a[k].width);
                } else a[k].v.first=a[k].v.last=-1;
                a[i].v=joined;
            }
        }
        assert(stats.ties==stats.intervals+stats.chains-stats.units);
        return true;
    }
};
using Trace=Transport<false>;
using Extremal=Transport<true>;
}
