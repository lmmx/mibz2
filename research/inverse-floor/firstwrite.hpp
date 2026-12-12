#pragma once
#include "burst.hpp"
#include <cstring>
#include <chrono>
namespace burst{
struct Place{
    u from,to,w,a;
    u start,len;
};
struct Entrance{u x,w;};
// The byte array is filled *towards* low addresses.
struct Ink{
#ifdef RECORD_AR
    struct Copy{u dst,src,len;};
    V<Copy> diary;
#endif
    struct Stack{u id,offset,end;};
    struct Band{u v,dst,w,start,len;};
    struct Counts{
        u symbols=0,leaves=0,definitions=0,copies=0,short_copies=0,
          short_bytes=0,long_bytes=0,max_copy=0,depth=0,look=0,search=0;
    };
#ifdef TRACE_MASS
    // Audit only. Read the stack at the instant of writing, without
    // using any future calls, closure record, final byte or label.
    V<u> producer,donor;
    void charge(u x,u len,u src){
        u owner=stack.empty()?inf:stack.back().id;
        for(u j=0;j<len;j++){
            assert(producer[x+j]==inf&&donor[x+j]==inf);
            producer[x+j]=owner;
            if(src!=inf)donor[x+j]=src+j;
        }
    }
#endif
#ifdef RECORD_STRICT
    V<u> prior,delta;
#endif
    V<Place> p;
    V<Stack> stack;
    V<Band> bands;
    V<u> page;
    std::array<V<Entrance>,256> entrances;
    Bytes output;
    V<u> thin;
    Counts c{};
    u n=0,m=0,mark=0,end=0;
    template<bool VERIFY>void setup(const Input&s,u h){
        n=end=s.n;m=0;mark=inf;
        if(output.size()<n)output.resize(n);
        p.clear();stack.clear();bands.clear();page.clear();
        for(auto&v:entrances)v.clear();
        c=Counts{};
        std::array<u,256> total{},pos{},available{},ranks{};
        for(u y:s.r)total[y&255]+=y>>8;
        std::exclusive_scan(total.begin(),total.end(),pos.begin(),0u);
        if constexpr(VERIFY){
            u i=0;
            for(u y:s.r){
                auto w=y>>8;available[y&255]+=w<=h?w:(s.p-i<w);
                i+=w;
            }
            std::exclusive_scan(available.begin(),available.end(),ranks.begin(),0u);
            thin.resize(std::accumulate(available.begin(),available.end(),0u));
        }
        auto add=[&](u a,u i,u w,bool keep){
            if(!w)return;
            u&x=pos[a];
            if(keep){
                if(s.p-i<w)mark=m+s.p-i;
                if(!p.empty()&&p.back().a==256)p.back().w+=w;
                else p.push_back({i,m,w,256,0,0});
                auto&z=entrances[a];
                if(!z.empty()&&z.back().x+z.back().w==x)z.back().w+=w;
                else z.push_back({x,w});
                if constexpr(VERIFY){
                    std::iota(thin.begin()+ranks[a],thin.begin()+ranks[a]+w,m);
                    ranks[a]+=w;
                }
                m+=w;
            }else p.push_back({i,x,w,a,0,0});
            x+=w;
        };
        u i=0;
        for(u y:s.r){
            u w=y>>8,a=y&255;
            if(w>h&&s.p-i<w){
                add(a,i,s.p-i,false);add(a,s.p,1,true);add(a,s.p+1,i+w-s.p-1,false);
            }else add(a,i,w,w<=h);
            i+=w;
        }
        assert(i==n&&mark<m);
#ifdef RECORD_STRICT
        prior.assign(p.size(),inf);delta.assign(p.size(),0u);
#endif
        u j=0;
        for(u z=0;z<n;z+=16){
            while(z>=p[j].from+p[j].w)j++;
            page.push_back(j);
        }
    }
    u find(u x){
        u id=page[x>>4];c.look++;
        while(x>=p[id].from+p[id].w){id++;c.search++;}
        return id;
    }
    void copy(u from,u len){
        assert(from>=end&&from+len<=n&&len<=end);
        end-=len;
#ifdef RECORD_AR
#ifdef INCLUDE_TINY_COPIES
        diary.push_back({end,from,len});
#else
        if(len>=4)diary.push_back({end,from,len});
#endif
#endif
#ifdef TRACE_MASS
        charge(end,len,from);
#endif
        std::memcpy(output.data()+end,output.data()+from,len);
        c.copies++;
        if(len<16){c.short_copies++;c.short_bytes+=len;}else c.long_bytes+=len;
        c.max_copy=std::max(c.max_copy,len);
    }
    // One call emits an entire band in forward byte order. A frame's w
    // is its original width, independent of slack at any ancestor.
    template<bool LEAVES>
    Band make(u x,u w,u a,u v){
        const u head=end;
        assert(end&&stack.empty());
        output[--end]=b(a);
#ifdef TRACE_MASS
        charge(end,1,inf);
#endif
        u inner=0;
        for(;;){
            u id=find(x);
            auto&t=p[id];
            u dx=x-t.from;assert(dx<t.w);
            u width=t.w-dx;
            if(inner&&(inner>width||t.a==256)){
                auto z=stack.back();stack.pop_back();
                auto&old=p[z.id];
                old.to=x;old.start=end;old.len=z.end-end;
                assert(old.len&&old.len<=n&&inner==old.w);
                x+=z.offset;inner=stack.empty()?0:p[stack.back().id].w;
                continue;
            }
            if(inner==0){
                w=std::min(w,width);
                if(t.a==256)return {v,t.to+dx,w,end,head-end};
            }
            if(t.len){
                copy(t.start,t.len);x=t.to+dx;
            }else{
                assert(end);
                c.symbols++;
                if(LEAVES&&t.w==1){
                    assert(dx==0&&inner<=1);
                    c.leaves++;x=t.to;
                }else{
#ifdef RECORD_STRICT
                    if(inner==t.w){
                        assert(dx==0&&prior[id]==inf);
                        prior[id]=stack.back().id;delta[id]=stack.back().end-end;
                    }
#endif
                    stack.push_back({id,dx,end});
                    c.definitions++;c.depth=std::max(c.depth,u(stack.size()));
                    inner=t.w;x=t.to;
                }
                output[--end]=b(t.a);
#ifdef TRACE_MASS
                charge(end,1,inf);
#endif
            }
        }
    }
    template<bool LEAVES>void write(){
        u v=0;
        for(u a=0;a<256;a++){
            for(auto z:entrances[a]){
                u stop=z.x+z.w;
                for(u x=z.x;x<stop;){
                    auto q=make<LEAVES>(x,stop-x,a,v);
                    x+=q.w;v+=q.w;bands.push_back(q);
                }
            }
        }
        assert(v==m&&n-end==c.symbols+c.short_bytes+c.long_bytes+bands.size());
    }
    void finish(){
        assert(m==1&&bands.size()==1);
        if(end==0)return;
        u d=n-end;assert(d);
        std::memmove(output.data(),output.data()+end,d);
        for(u i=d;i<n;){
            u step=std::min(i,n-i);
            std::memcpy(output.data()+i,output.data(),step);i+=step;
        }
    }
    // Outside measurements, audit the ordered action and dictionary.
    void verify(const Input&s,const Frame*ref=nullptr,const Trace*trace=nullptr)const{
        assert(thin.size()==m&&s.n==n);
        V<u> target(m),id(m,inf);
        if(trace)assert(trace->bands.size()==bands.size());
        for(u i=0;i<bands.size();i++){
            auto z=bands[i];assert(z.w&&z.len);
            for(u j=0;j<z.w;j++){
                assert(id[z.dst+j]==inf);id[z.dst+j]=i;target[z.dst+j]=thin[z.v+j];
            }
            if(trace){
                auto q=trace->bands[i];
                assert(z.w==q.w&&z.dst==q.dst&&z.v==q.v&&z.len==q.end-q.begin+1);
                for(u j=0;j+1<z.len;j++)
                    assert(output[z.start+j]==ref->parts[trace->path[q.end-1-j].j].a);
                assert(output[z.start+z.len-1]==q.a);
            }
        }
        u y=mark,consumed=0;
        while(consumed<n){
            auto z=bands[id[y]];
            u w=std::min(z.len,n-consumed);
            assert(!std::memcmp(output.data()+z.start,s.truth.data()+consumed,w));
            consumed+=w;y=target[y];
        }
    }
    wide capacity()const{
        wide r=page.capacity()*4+p.capacity()*sizeof(Place)+stack.capacity()*sizeof(Stack)+bands.capacity()*sizeof(Band)+output.capacity();
        for(auto&v:entrances)r+=v.capacity()*sizeof(Entrance);
        return r;
    }
};
}
