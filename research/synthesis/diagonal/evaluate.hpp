#pragma once
#include "exchange.hpp"
namespace diag {
// Compiled records indexed only by SL crossings. No empty edge is lost.
struct Passage { int next,lo,mid,len,shortLen; };
struct Audit {
    int m=0,ports=0,longPieces=0,events=0,steps=0,spans=0;
    int longBytes=0,shortBytes=0,maxShort=0,maxLong=0;
    size_t live=0;
};
struct Product {
    vector<Passage> route;
    Bytes left,right;
    int start=0;
    bool build(const Column& c,const Plan& plan,int limit,Audit& bill) {
        if (plan.unfinished) return false;
        auto a=atlas(c,plan,limit);
        if (a.root<0) return false;
        Spine b;
        if (!b.build(a)) return false;
        bill.m=a.m; bill.ports=a.ports; bill.longPieces=int(a.thick.size());
        bill.events=int(a.events.size()); bill.steps=b.steps;
        // Short coordinate x = rank among F-short. Output of a step is the
        // ranked L-short target transformed by the sparse difference script.
        vector<uint32_t> next(a.m);
        vector<int> enter;
        enter.reserve(a.ports);
        int i=0,j=0,out=0,diff=0;
        auto events=[&]() {
            while (j<int(a.events.size()) && a.events[j].pos==i && a.events[j].w<0) {
                int w=-a.events[j++].w;
                for (int k=0;k<w;++k) enter.push_back(i+diff+k);
                diff+=w;
            }
        };
        auto cur=a.cursor;
        partition(c,plan,limit,a.before,[&](Wire w,bool big,int patch) {
            if (big) return;
            int& p=cur[w.a];
            int label=patch<0?w.a:256+patch;
            if (label>=2048) throw std::logic_error("patch cap");
            for (int z=0;z<w.w;++z) {
                events();
                int dest=i+diff;
                if (j<int(a.events.size()) && a.events[j].pos==i) {
                    auto& g=a.events[j];
                    dest=a.m+out++;
                    ++g.pos; --diff;
                    if (!--g.w) ++j;
                }
                assert(p<a.m && dest>=0 && dest<a.m+a.ports);
                next[p++]=(uint32_t(label)<<21)|uint32_t(dest);
                ++i;
            }
        });
        events();
        assert(i==a.m && out==a.ports && int(enter.size())==out && j==int(a.events.size()));
        route.resize(a.ports);
        start=a.root;
        right.reserve(a.m+std::max(0,plan.output-c.n));
        vector<int> stack;
        int consumed=0,sl=0,ls=0;
        // b side zero enumerates LS in the same order as enter.
        for (int v=b.head;v>=0;v=b.nodes[v].next[0]) {
            auto& t=b.nodes[v];
            ++bill.spans;
            int id=t.id, len=b.rules[id].len;
            if (len<=0 || (c.n-a.m-consumed)/t.w<len) return false;
            consumed+=len*t.w;
            int lo=int(left.size());
            stack.push_back(id);
            while (!stack.empty()) {
                int u=stack.back();stack.pop_back();
                if (u<=256) left.push_back(Byte(u-1));
                else {stack.push_back(b.rules[u].r);stack.push_back(b.rules[u].l);}
            }
            assert(int(left.size())==lo+len);
            bill.maxLong=std::max(bill.maxLong,len);
            for (int k=0;k<t.w;++k) {
                int x=enter[ls++], mid=int(right.size());
                do {
                    if (++sl>a.m) return false;
                    uint32_t e=next[x]; x=int(e&0x1fffff);
                    int h=int(e>>21);
                    if (h<256) right.push_back(Byte(h));
                    else {
                        auto& r=plan.edits[h-256];
                        right.insert(right.end(),r.copies,Byte(r.value));
                    }
                } while (x<a.m);
                int z=int(right.size())-mid;
                bill.maxShort=std::max(bill.maxShort,z);
                route[t.prev[1]+k]={x-a.m,lo,mid,len,z};
            }
        }
        bill.longBytes=int(left.size()); bill.shortBytes=int(right.size());
        bill.live=sizeof(Wire)*a.thick.capacity()+4*(a.order.capacity()+next.capacity()+enter.capacity()+stack.capacity())+
            sizeof(Gap)*(a.gap[0].capacity()+a.gap[1].capacity())+sizeof(Event)*a.events.capacity()+
            sizeof(Rule)*b.rules.capacity()+sizeof(Node)*b.nodes.capacity()+sizeof(Passage)*route.capacity()+left.capacity()+right.capacity();
        return consumed==c.n-a.m && sl==a.m && ls==a.ports && consumed+int(right.size())==plan.output;
    }
    bool emit(int n,Bytes& output) const {
        output.resize(n);
        int x=start,pos=0;
        for (size_t j=0;j<route.size();++j) {
            if (j && x==start) return false;
            auto t=route[x];
            if (t.len+t.shortLen>n-pos) return false;
            std::memcpy(output.data()+pos,left.data()+t.lo,t.len); pos+=t.len;
            if (t.shortLen) std::memcpy(output.data()+pos,right.data()+t.mid,t.shortLen);
            pos+=t.shortLen; x=t.next;
        }
        return x==start && pos==n;
    }
};
inline bool attempt(const Column& c,int limit,Bytes& output,Audit& bill) {
    auto p=project(c,counts(c));
    if (p.edits.size()>1792) return false;
    Product prod;
    return prod.build(c,p,limit,bill) && prod.emit(p.output,output);
}
}
