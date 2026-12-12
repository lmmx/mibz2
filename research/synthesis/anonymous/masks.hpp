#pragma once
#include "tape.hpp"
#include <immintrin.h>
namespace anonq {
using U=uint64_t;
inline int count(U v) {return __builtin_popcountll(v);}
inline int bit(U v){assert(v);return __builtin_ctzll(v);}
struct Map {U x,y;};
inline Map product(Map a,Map b){
    U w=a.y & b.x;
    return {_pdep_u64(_pext_u64(w,a.y),a.x),_pdep_u64(_pext_u64(w,b.x),b.y)};
}
inline int lane(Map m,int i) {
    U v=U(1)<<i;
    assert(m.x&v);
    return bit(_pdep_u64(U(1)<<count(m.x&(v-1)),m.y));
}
struct Edge {
    Map m;
    int target;
    std::array<int,3> label;
    U bad=0; // primary strictly inside this chunk
};
struct Volume {
    long long arcs=0,unit=0,a4=0,a16=0,longest=0,positions=0,tests=0,search=0;
    void note(Map m){
        int z=count(m.x);assert(z&&count(m.y)==z);
        ++arcs;unit+=z==1;a4+=z>=4?z:0;a16+=z>=16?z:0;
        longest=std::max(longest,(long long)z);
        positions+=z;
    }
};
struct Charts {
    vector<vector<Edge>> from;
    Volume v;
    int h;
    Charts(int n,int steps):from(n),h(steps){}
    void add(int i,const Edge& e){
        v.note(e.m);
        from[i].push_back(e);
    }
    bool partition(const vector<int>& origin)const{
        vector<U> in(from.size());
        for(int i=0;i<int(from.size());i++){
            U x=0;
            for(auto& e:from[i]){
                if((x&e.m.x)||(in[e.target]&e.m.y))return false;
                x|=e.m.x;in[e.target]|=e.m.y;
            }
            if(x!=low(origin[i+1]-origin[i]))return false;
        }
        for(int i=0;i<int(from.size());i++)if(in[i]!=low(origin[i+1]-origin[i]))return false;
        return true;
    }
    // When composing on the right by the base step, domains of the latter
    // are intervals in order. Stop after accounting for every target.
    Charts extend(const Charts& right,int mark,U lane)const {
        assert(right.h==1&&h<3);
        Charts z(from.size(),h+1);
        for(int i=0;i<int(from.size());i++)for(auto& a:from[i]){
            U left=a.m.y;
            for(auto& b:right.from[a.target]){
                ++z.v.tests;
                U w=left&b.m.x;
                if(!w)continue;
                auto e=a;
                e.m=product(a.m,b.m);
                e.label[h]=b.label[0];e.target=b.target;
                U stop=b.bad|(a.target==mark?lane:0);
                e.bad=(a.bad&e.m.x)|_pdep_u64(_pext_u64(w&stop,a.m.y),a.m.x);
                z.add(i,e);
                left^=w;
                if(!left)break;
            }
            assert(!left);
        }
        return z;
    }
    const Edge& find(int i,int offset,long long& probes)const{
        for(auto& e:from[i]){++probes;if((e.m.x>>offset)&1)return e;}
        throw std::logic_error("chart hole");
    }
};
struct Network {
    const Layout& l;
    Spine s;
    Charts one;
    vector<int> directory;
    int inputs=0,elements=0;
    bool valid=false;
    explicit Network(const Layout& l):Network(l,Spine{}) {}
    Network(const Layout& l,Spine prebuilt):l(l),s(std::move(prebuilt)),one(l.origin.size()-1,1){
        assert(!l.origin.empty());
        if(s.head<0&&!s.build(l.g))return;
        auto& z=l.origin;
        for(int x=0,b=0;x<l.m;x+=64) {
            while(z[b+1]<=x)++b;
            directory.push_back(b);
        }
        int v=s.head,k=0,area=0;
        for(int a=0;a<256;a++)for(auto& frag:l.queue[a]){
            assert(frag.q.empty());
            for(auto set:frag.data){
                ++inputs;elements+=count(set.bits);
                U mask=set.bits;
                while(mask) {
                    if(v<0)return;
                    auto t=s.nodes[v];
                    int x=t.prev[1]+k,src=locate(x);
                    int w=std::min({t.w-k,count(mask),z[src+1]-x});
                    assert(w>0);
                    U y=_pdep_u64(low(w),mask);
                    one.add(src,{{low(w)<<(x-z[src]),y},frag.first+set.tile,{t.id*256+a,0,0}});
                    int cap=1+s.rules[t.id].len;
                    if(cap>(l.n-area)/w)return;
                    area+=w*cap;
                    mask^=y;k+=w;
                    if(k==t.w){v=t.next[0];k=0;}
                }
            }
        }
        for(auto& bins:one.from)
            std::sort(bins.begin(),bins.end(),[](auto& a,auto& b){return a.m.x<b.m.x;});
        valid=v<0&&area==l.n&&one.partition(z);
    }
    int locate(int x)const{
        int i=directory[x>>6];
        while(l.origin[i+1]<=x)++i;
        return i;
    }
    Charts extend(const Charts& c)const{
        int i=locate(l.root);
        return c.extend(one,i,U(1)<<(l.root-l.origin[i]));
    }
    bool write(Charts& c,Bytes& y)const{
        if(!valid)return false;
        int i=locate(l.root),x=l.root-l.origin[i],sz=0,prev=-1,k=0;
        int root=i,r=x;
        vector<int> stack;
        auto put=[&](int a){
            ++sz;
            if(k==4){y.insert(y.end(),a,Byte(prev));k=0;prev=-1;}
            else{k=prev==a?k+1:1;prev=a;y.push_back(Byte(a));}
        };
        for(int steps=0;steps<l.m;){
            if(steps&&i==root&&x==r)return false;
            // bad marks exactly those lanes jumping over the primary.
            auto& graph=l.m-steps>=c.h?c:one;
            auto& e=graph.find(i,x,c.v.search);
            if((e.bad>>x)&1)return false;
            for(int j=0;j<graph.h;j++) {
                int code=e.label[j];
                if(code>>8)stack.push_back(code>>8);
                while(!stack.empty()) {
                    int v=stack.back();stack.pop_back();
                    if(v<=256)put(v-1);
                    else{auto q=s.rules[v];stack.push_back(q.r);stack.push_back(q.l);}
                }
                put(code&255);
            }
            x=lane(e.m,x);i=e.target;
            steps+=graph.h;
        }
        return i==root&&x==r&&k!=4&&sz==l.n;
    }
};
}
