#pragma once
#include "../diagonal/test.hpp"

namespace cuts {
using namespace diag;
struct Strip {int width,src,len;};
struct State {
    // Implicit F order, inverse list in L order. No p split.
    vector<Strip> a;
    vector<int> order;
    Bytes bank;
    int n=0, p=0, skip=0;
    void first(const Column& c,const vector<Patch>& ed) {
        n=c.n;p=c.primary;skip=0;
        bank.resize(256);std::iota(bank.begin(),bank.end(),0);
        a.clear();order.clear();
        order.reserve(c.runs.size()+2*ed.size());
        vector<int> begin(c.runs.size());
        std::array<int,257> start{};
        for(auto r:c.runs) ++start[r.symbol+1];
        std::partial_sum(start.begin(),start.end(),start.begin());
        for(int i=0;i<int(c.runs.size());++i) begin[start[c.runs[i].symbol]++]=i;
        unsigned j=0;
        vector<int> pos(c.runs.size());
        for(int i:begin) {
            auto r=c.runs[i];
            int x=r.dest,y=x+r.len;
            pos[i]=int(a.size());
            while(j<ed.size() && ed[j].row<y) {
                auto [k,v,w]=ed[j++];
                assert(k>=x);
                if(k>x) a.push_back({k-x,r.symbol,1});
                int h=bank.size();
                bank.insert(bank.end(),w,Byte(v));
                a.push_back({1,h,w});
                x=k+1;
            }
            if(y>x) a.push_back({y-x,r.symbol,1});
        }
        assert(j==ed.size());
        for(int i=0;i<int(pos.size());++i) {
            int w=c.runs[i].len;
            for(int t=pos[i];w>0;++t) {
                order.push_back(t);
                w-=a[t].width;
            }
            assert(!w);
        }
    }
    // Refuse a short marked orbit. All positions of all remaining
    // cycles are represented unless reduction itself already declined.
    bool render(Bytes& dst) const {
        vector<int> start(a.size()),to(n),label(n);
        int f=0;
        for(int i=0;i<int(a.size());++i) {
            start[i]=f;
            std::fill_n(label.begin()+f,a[i].width,i);
            f+=a[i].width;
        }
        assert(f==n);
        int l=0;
        for(int i:order) {
            std::iota(to.begin()+start[i],to.begin()+start[i]+a[i].width,l);
            l+=a[i].width;
        }
        assert(l==n);
        dst.clear();
        int x=p;
        for(int i=0;i<n;++i) {
            if(i>0 && x==p) return false;
            Strip v=a[label[x]];
            assert(i || skip<=v.len);
            dst.insert(dst.end(),bank.begin()+v.src+(i?0:skip),bank.begin()+v.src+v.len);
            x=to[x];
        }
        assert(x==p);
        auto z=bank.begin()+a[label[p]].src;
        dst.insert(dst.end(),z,z+skip);
        return true;
    }
};
struct Counters {
    long nodes=0,ties=0,branches=0,active=0,overlaps=0,letters=0,leaves=0,copy=0;
    int maxdepth=0;
};
struct Node {
    int begin=0,end=0;
    int left=-1,right=-1;
    bool root=false;
};
struct Event {
    int i, src, next, len;
};
struct Work {
    vector<Node> node;
    vector<Event> dfs;
    vector<int> width;
    // 1 is a new state, 0 a terminal coincidence, -1 an excluded cycle.
    int apply(const State& a,State& b,Counters& c) {
        int r=int(a.a.size());
        node.assign(r,{});
        width.clear();
        int y=0,f=0,l=0,which=-1,within=0;
        c.nodes+=r;
        // Determine containment or generate a terminal on a partial
        // overlap. Only the location inside one strip needs the primary.
        for(int i=0;i<r;++i) {
            while(l+a.a[a.order[y]].width<=f) {l+=a.a[a.order[y]].width;++y;}
            int h=f+a.a[i].width;
            if(f<=a.p && a.p<h) {which=i;within=a.p-f;}
            c.ties+=l==f;
            if(h<=l+a.a[a.order[y]].width) {
                auto& p=node[a.order[y]];
                if(p.end==0) p.begin=i;
                else assert(p.end==i);
                p.end=i+1;
                ++c.overlaps;
            } else {
                node[i].root=true;++c.active;
                int x=f;
                for(;;) {
                    int j=a.order[y],q=std::min(h,l+a.a[j].width);
                    int z=width.size();
                    width.push_back(q-x);
                    int& slot=x==l ? node[j].left : node[j].right;
                    assert(slot==-1);
                    slot=z;
                    ++c.overlaps;
                    if(q==h) break;
                    l=q;++y;x=q;
                }
            }
            f=h;
        }
        assert(f==a.n && which>=0);
        if(width.empty()) return 0;
        b.n=0;b.p=-1;
        b.a.clear();b.order.resize(width.size());b.bank.clear();
        b.a.reserve(width.size());
        auto terminal=[&](int z,int src,int len){
            if(z<0) return;
            b.order[z]=int(b.a.size());
            b.a.push_back({width[z],src,len});
            b.n+=width[z];
        };
        int visited=0;
        auto enter=[&](int i,int src) {
            ++visited;
            if(i==which) {
                b.p=b.n+within;
                b.skip=a.skip+int(b.bank.size())-src;
            }
            auto [w,off,d]=a.a[i];
            (void)w;
            auto data=a.bank.begin()+off;
            b.bank.insert(b.bank.end(),data,data+d);
            c.letters+=d;
            auto h=node[i];
            terminal(h.left,src,int(b.bank.size())-src);
            dfs.push_back({i,src,h.begin,int(b.bank.size())-src});
            c.maxdepth=std::max(c.maxdepth,int(dfs.size()));
        };
        for(int j=0;j<r;++j) if(node[j].root) {
            enter(j,b.bank.size());
            while(!dfs.empty()) {
                auto& e=dfs.back();
                auto h=node[e.i];
                int src=e.src;
                int len=e.len;
                if(e.next<h.end) {
                    if(e.next!=h.begin) {
                        ++c.branches;
                        int at=int(b.bank.size());
                        b.bank.resize(at+len);
                        std::copy_n(b.bank.begin()+src,len,b.bank.begin()+at);
                        src=at;c.copy+=len;
                    } else assert(int(b.bank.size())==src+len);
                    enter(e.next++,src);
                } else {
                    c.leaves+=h.begin==h.end;
                    terminal(h.right,src,len);
                    dfs.pop_back();
                }
            }
        }
        if(visited<r) return -1;
        assert(visited==r && b.p>=0 && b.a.size()==width.size());
        return 1;
    }
};
} // namespace cuts
