#pragma once
#include "../diagonal/test.hpp"
#include <algorithm>
#include <chrono>
#include <array>
#include <cassert>
#include <iostream>
#include <cstring>
namespace ticket{
using U=uint32_t;
using B=uint8_t;
using Wide=uint64_t;
template<class T>using V=std::vector<T>;
constexpr U word=17,none=(1u<<word)-1,part=1u<<15;
constexpr U both=3u<<30,lastout=1u<<31,lastin=1u<<30,node=(1u<<20)-1,open=1u<<29,done=1u<<28;
enum class Result{space,broken};
#ifndef VISIBLE
#define VISIBLE 0
#endif
#if VISIBLE
#define inspect(cond) assert(cond)
#else
#define inspect(cond) ((void)0)
#endif
inline void insist(bool b){if(!b)throw Result::space;}
struct Program{
    V<U> route,span;
    V<B> raw;
    U start=none,chars=0,top=0,nodes=0,slots=0;
    void setup(U n){
        start=none;chars=n;nodes=top=slots=0;
        route.resize(std::min(n,none));span.resize(std::min(2*n,part));
        raw.resize(std::min(1u<<21,3*n+4096));
    }
    size_t mem()const{return 4*(route.capacity()+span.capacity())+raw.capacity();}
    U reserve(U width){
        U slot=slots;slots+=width;insist(slots<=none);return slot;
    }
    U new_id(){
        insist(nodes<span.size());return nodes++;
    }
    U space(U n){
        U start=top;top+=n;
        insist(top<=raw.size());return start;
    }
    void direct(V<B>&output)const{
        output.resize(size_t(chars)+2048);
        U x=start,at=0;
        for(U j=0;j<slots;j++){
            inspect(x<slots);
            U e=route[x],s=span[e>>word],len=s>>21;
            inspect((s&0x1fffff)+len<=top);
            if(at+len>chars)throw Result::broken;
            std::memcpy(output.data()+at,raw.data()+(s&0x1fffff),len);
            x=e&none;at+=len;
            if(x==start&&j+1<slots)throw Result::broken;
        }
        if(at!=chars||x!=start)throw Result::broken;
        output.resize(chars);
    }
    void render(V<B>&output)const{
        output.resize(size_t(chars)+2048);
        U x=start,at=0;
        while(at<chars){
            inspect(x<slots);
            U e=route[x],s=span[e>>word],len=s>>21;
            inspect(len&&(s&0x1fffff)+len<=top);
            std::memcpy(output.data()+at,raw.data()+(s&0x1fffff),len);
            x=e&none;at+=len;
        }
        output.resize(chars);
    }
};
#include "edits.hpp"
struct Node{U input,output;};
struct Edge{U to,len,wire;};
struct Frame{U v,next;};
struct Temp{uint16_t w,cap;};
static_assert(sizeof(Node)==8&&sizeof(Edge)==12&&sizeof(Temp)==4);
struct TimeStamp{
    U issued=0,events=0,entered=0;
    V<U> at,answers;
    void init(U n){
        issued=events=entered=0;
        at.assign(std::min(n,none),0);
    }
    void publish(U slot,U w,U id,U len){
        (void)id;(void)len;
        for(U j=0;j<w;j++){
            inspect(!at[slot+j]);at[slot+j]=events;
        }
    }
};
struct NoTime{
    void init(U){}
    void publish(U,U,U,U){}
};
struct Metrics {
    U edges=0,strips=0,opening=0,splits=0,hops=0,copied=0,pool=0,resize=0,words=0,depth=0;
    U chain=0,small=0,shorts=0,nontrivial=0,colors=0;
};
template<bool observe,int grain,bool corrected=false>
struct Machine{
    using Stamp=std::conditional_t<observe,TimeStamp,NoTime>;
    V<Node> nodes;
    V<Edge> edges;
    V<Frame> stack;
    V<U> order,segment;
    V<Temp> temp;
    Program p;
    Metrics m;
    Edits edit;
    Stamp t;
    U mark=0,big=0,count=0;
    size_t mem()const{
        return p.mem()+sizeof(Node)*nodes.capacity()+sizeof(Edge)*edges.capacity()
             +sizeof(U)*(order.capacity()+segment.capacity())+sizeof(Temp)*temp.capacity()+sizeof(Frame)*stack.capacity();
    }
    // Segment first by primary. In L order store length and symbol.
    // Stable buckets by byte give F. The image and source partition
    // walk writes both port lists into one shared array.
    void build(const Column&c){
        m={};count=U(c.runs.size());
        insist(c.n>0&&c.n<=900000);
        p.setup(c.n);
        t.init(c.n);
        mark=none;big=0;
        U r=count+2;
        segment.resize(r);order.resize(r);
        std::array<U,256> buckets{};
        U n=0,widest=0;
        auto send=[&](U len,U sym){
            if(!len)return;
            buckets[sym]++;
            segment[n]=(sym<<24)|len;
            if(len>widest)widest=len,big=n;
            ++n;
        };
        for(auto &v:c.runs){
            U j=U(c.primary-v.source),len=v.len;
            if(j<len){send(j,v.symbol);mark=n;send(1,v.symbol);send(len-j-1,v.symbol);}
            else send(len,v.symbol);
        }
        count=n;
        insist(mark<count);
        U k=0;
        for(auto&x:buckets){U v=x;x=k;k+=v;}
        for(U i=0;i<n;i++)order[buckets[segment[i]>>24]++]=i;
        nodes.resize(n);edges.resize(2*n);
        temp.resize(std::min(U(c.n),part));
        U a=0,b=0,ar=0,br=0,j=0,rank=0;
        while(b<n){
            if(!ar){ar=segment[order[a]]&0xffffff;nodes[order[a]].output=j;
                if constexpr(corrected)nodes[order[a]].output|=edit.stamp(rank,ar);}
            if(!br){br=segment[b]&0xffffff;nodes[b].input=(segment[b]&0xff000000)|j;}
            U w=std::min(ar,br);
            ar-=w;br-=w;rank+=w;
            edges[j++]={b|(!ar?lastout:0)|(!br?lastin:0),w,none};
            a+=!ar;b+=!br;
        }
        inspect(a==n&&!ar&&!br);
        insist(j<=node&&widest<65536);
        m.edges=j;m.strips=n;
    }
    U fork(U slot,U w,U source=part){
        U id=p.new_id();
        U len=source==part?0:p.span[source]>>21;
        U cap=grain;
        while(cap<len)cap*=2;
        U off=p.space(cap);
        if(len){
            std::memcpy(p.raw.data()+off,p.raw.data()+(p.span[source]&0x1fffff),len);
            if constexpr(observe)m.copied+=len;
        }
        p.span[id]=(len<<21)|off;
        temp[id]={uint16_t(w),uint16_t(cap)};
        p.route[slot]=(id<<word)|none;
        return id;
    }
    void append(U id,U sym){
        auto &s=p.span[id];
        U len=s>>21,where=s&0x1fffff;
        auto &a=temp[id];U cap=a.cap;
        if(len==cap){
            U add=len;
            if(where+cap==p.top)p.space(add);
            else{
                U y=p.space(2*cap);std::memcpy(&p.raw[y],&p.raw[where],len);where=y;
                if constexpr(observe)m.resize+=len;
            }
            a.cap=uint16_t(2*cap);
        }
        insist(len<2047);
        p.raw[where+len]=B(sym);s=where+((len+1)<<21);
        if constexpr(observe){m.hops++;t.events++;}
    }
    void cut(U k){
        auto&z=edges[k];U slot=p.reserve(z.len);
        auto v=z.to&node;
        if(v==mark){inspect(p.start==none);p.start=slot;}
        fork(slot,z.len);
        z.wire=slot|open;
        if constexpr(observe){m.opening++;t.events++;}
    }
    // One link field in the final route is a temporary list pointer.
    // Width and allocation capacity disappear at the end of construction.
    void close(U i){
        auto &r=nodes[i];
        U sym=r.input>>24;
        U in=r.input&node,out=r.output&node;
        U begin=none,tail=none;
        for(U j=out;;j++){
            auto a=edges[j].wire&none;
            inspect(a!=none);
            if(begin==none)begin=a;
            else p.route[tail]=(p.route[tail]&~none)|a;
            do{
                tail=a;
                U v=p.route[a];
                append(v>>word,sym);
                a=v&none;
            }while(a!=none);
            if(edges[j].to&lastout)break;
        }
        if constexpr(corrected){
            auto key=(r.output>>20)&255;
            if(key)edit.project(p,temp,begin,key);
        }
        for(U j=in;;j++){
            auto&h=edges[j];
            U width=h.len,prev=none;
            bool final=h.wire&open;
            U dst=h.wire&none;
            inspect(final||h.wire==none);
            if(!final)h.wire=begin;
            do {
                U a=begin;
                inspect(a!=none);
                U value=p.route[a],id=value>>word;
                auto &x=temp[id];
                U w=x.w;
                if(w>width){
                    // Keep the original word at the left-hand fragment.
                    U y=a+width;
                    fork(y,w-width,id);
                    p.route[y]=(p.route[y]&~none)|(value&none);
                    x.w=width;w=width;begin=y;
                    if constexpr(observe){m.splits++;t.events++;}
                }else begin=value&none;
                if(final){
                    value=(id<<word)|dst;
                    for(U l=0;l<w;l++)p.route[a+l]=value+l;
                    if constexpr(observe){
                        t.events+=w;t.publish(a,w,id,p.span[id]>>21);
                        m.words++;
                    }
                    dst+=w;
                }else{
                    prev=a;
                    p.route[a]=(value&~none)|(width>w?begin:none);
                }
                width-=w;
            }while(width);
            (void)prev;
            if(h.to&lastin)break;
        }
        inspect(begin==none);
        r.output|=done;
        if constexpr(observe)t.events++;
    }
    void search(U root){
        if(nodes[root].output&(open|done))return;
        auto start=[&](U v){
            auto &f=nodes[v].output;
            stack.push_back({v,f&node});f|=open;
            if constexpr(observe){t.events++;m.depth=std::max(m.depth,U(stack.size()));}
        };
        start(root);
        while(!stack.empty()){
            auto &x=stack.back();
            if(x.next&lastout){close(x.v);stack.pop_back();continue;}
            U j=x.next,k=edges[j].to;
            x.next=(j+1)|(k&lastout);
            U v=k&node,flags=nodes[v].output;
            if constexpr(observe)t.events++;
            if(flags&done)continue;
            if(flags&open)cut(j);
            else start(v);
        }
    }
    void run(){
        if(big!=mark){
            nodes[mark].output|=open;
            search(big);
            nodes[mark].output&=~open;
        }
        search(mark);
        for(U i=0;i<count;i++)if(!(nodes[i].output&done))search(i);
        insist(p.start!=none);
    }
};
} // namespace ticket
