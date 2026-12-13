#include "matching.hpp"
// A common trace, four different representations. Every issue is checked.
struct Layout {
    const Graph& g;
    int arm,base,bits=0,side=0,working=0,extra=0,esc=0,groups=0,peak=0,frags=0;
    int matches=0,aliases=0,largest=0,lines2=0,unavailable=0,probes=0;
    V labels,address;
    vector<U> direct;
    vector<Byte> triples;
    vector<int> original;
    vector<Group> rows;
    vector<U> spill;
    vector<Byte> tagged;
    Layout(const Graph& graph,int which,int rotate):g(graph),arm(which),base(rotate),
        labels(g.dict.code),address(g.m),tagged(g.m) {
        iota(address.begin(),address.end(),0);
        if(arm>=4) matches=Match(g.m,arm-4).apply(g.f,address);
        if(arm==1) {
            Both q{g.m,g.f,V(g.m)};
            for(int x=0;x<g.m;++x)q.g[g.f[x]]=x;
            Map phi(q,8,true);
            address.swap(phi.addr);probes=phi.probes+phi.backfill;
        }
        if(arm==2) {
            for(int x=0;x<g.m;++x)address[x]=slot(x);
        }
        while((1<<bits)<=*max_element(address.begin(),address.end())) ++bits;
        assert(g.dict.entries.size()<=(1u<<(31-bits)));
        working=4*g.m;
        if(arm==2) {
            assert(bits>=15);
            vector<U> temp(g.m);
            Builder b(g.m);
            for(auto [lo,w,h]:g.dict.spans) {
                for(int x=lo;x<lo+w;++x)temp[x]=U(address[g.f[x]])|(U(h)<<bits)|(g.bar[x]>=0?tag:0);
                b.span(lo,lo+w,temp);
            }
            assert(b.completed==b.groups && b.tails.size()==b.spare.size());
            groups=b.groups;peak=b.peak;frags=b.fragments;
            rows.swap(b.data);spill.swap(b.extra);
            side=(groups+3)/4;esc=spill.size();working=64*side+4*esc;
            return;
        }
        if(arm==3) {
            // One fresh local symbol per wiring-band fragment within 128 ranks.
            // Length and inline slots are aliases. Long bytes can stay shared.
            V count((g.m+127)/128);
            original.assign(32*count.size(),-1);
            triples.resize(3*g.m+1);
            bool fit=bits<=18;
            for(auto [lo,w,h]:g.dict.spans) {
                int end=lo+w;
                while(lo<end) {
                    int p=lo>>7,k=count[p]++,hi=min(end,(p+1)*128);
                    largest=max(largest,k+1);++aliases;
                    if(k>=32)fit=false;
                    if(fit) {
                        int a=(p<<5)+k;original[a]=h;
                        for(int x=lo;x<hi;++x) {
                            labels[x]=a;
                            U v=g.f[x]|(k<<18);
                            memcpy(&triples[3*x],&v,3);
                        }
                    }
                    lo=hi;
                }
            }
            if(fit) {working=3*g.m+1;extra=17*original.size();return;}
            unavailable=1;labels=g.dict.code;
        }
        direct.resize(g.m);
        for(int x=0;x<g.m;++x)
            direct[address[x]]=address[g.f[x]]|(U(g.dict.code[x])<<bits);
    }
    void toggle(int x) {
        int y=address[x];tagged[x]^=1;
        if(!direct.empty())direct[y]^=tag;
        else if(arm==2) {
            int j=rows[y>>3].lo[y&7]-32768;assert(j>=0);
            spill.at(j)^=tag;
        } else triples[3*x+2]^=128;
    }
    template<class F> void issue(int x,F visit) {
        int y=address[x];U e;
        if(!direct.empty()) {visit(base+y/16);e=direct[y];}
        else if(arm==2) {
            visit(base+(y>>5));
            const auto& z=rows[y>>3];U v=z.lo[y&7];
            if(v&32768) {
                ++extra;int j=v&32767;
                visit(base+side+j/16);e=spill.at(j);
            } else e=U(z.hi)<<15|v;
        } else {
            int start=3*x/64,last=(3*x+3)/64;
            visit(base+start);
            if(start!=last){++lines2;visit(base+last);}
            U v;memcpy(&v,&triples[3*x],4);
            assert(int(v&262143)==g.f[x] && ((v>>23)&1)==tagged[x]);
            int alias=((x>>7)<<5)|int((v>>18)&31);
            assert(alias==labels[x] && original[alias]==g.dict.code[x]);
            return;
        }
        assert((e>>31)==tagged[x] && (e&((1U<<bits)-1))==U(address[g.f[x]]) &&
               int((e&~tag)>>bits)==g.dict.code[x]);
    }
};
