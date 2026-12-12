#pragma once
#include "firstwrite.hpp"
namespace burst {
// Isolate the primary, then prepare one width class at a time. Inputs
// are the unchanged Ink partition and its predecessor directory.
// At h0 the constant-width-one letters are treated as gaps for closures.
struct Descent {
    struct Link {u begin,end,prior;};
    struct Count {
        u pieces=0,classes=0,max_class=0,probe=0,advance=0,wide=0,equal=0,strict=0,
          max_fan=0,max_links=0,burst=0,cycle=0,unit=0,chain=0;
        u done=0,rendered=0; uint64_t full=0;
    };
    Count c{};
    V<u> sorted,offset,close,children;
    V<Link> links;
    Bytes pool;
    u lo=0,hi=0;
    void order(Ink&q,u low){
        c={};lo=low;hi=0;
        for(auto&t:q.p)if(t.a!=256&&t.w>=lo)hi=std::max(hi,t.w);
        offset.assign(hi+2,0);
        for(auto&t:q.p)if(t.a!=256&&t.w>=lo)offset[t.w+1]++;
        std::partial_sum(offset.begin(),offset.end(),offset.begin());
        sorted.resize(offset.back());c.pieces=sorted.size();
        for(u j=0;j<q.p.size();j++){
            auto z=q.p[j];
            if(z.a!=256&&z.w>=lo)sorted[offset[z.w]++]=j;
        }
        // offset[w-1]..offset[w] now identify class w.
        links.assign(q.p.size(),{0,0,inf});
        pool.clear();
    }
    struct Silent{
        void skip(u,u,u){}
        void seal(u,u,u){}
    };
    template<bool SPELL>
    bool compile(Ink&q){
        Silent nop;return compile<SPELL>(q,nop);
    }
    template<bool SPELL,class Observer>
    bool compile(Ink&q,Observer&observer){
        u rendered=0,total=0;
        for(u w=hi;w>=lo;w--){
            u count=offset[w]-offset[w-1];
            if(!count)continue;
            close.clear();children.clear();++c.classes;
            c.max_class=std::max(c.max_class,count);
            for(u j=offset[w-1];j<offset[w];j++){
                u id=sorted[j];auto&t=q.p[id];
                assert(t.w==w&&!t.len);
                auto&r=links[id];r.begin=children.size();
                u x=t.to;
                for(;;){
                    // In a reachable forest all proper children of this
                    // width contribute w disjoint units to their source.
                    // The sum across all widths cannot exceed n.
                    if(total>q.n)return false;
                    u k=q.page[x>>4];c.probe++;
                    while(x>=q.p[k].from+q.p[k].w){++k;++c.advance;}
                    auto&z=q.p[k];u dx=x-z.from;
                    assert(dx<z.w);
                    if(w>z.w-dx||z.a==256){
                        close.push_back(id);t.to=x;c.strict++;break;
                    }
                    if(w==z.w){
                        assert(!dx);
                        if(links[k].prior!=inf)return false;
                        links[k].prior=id;
                        if constexpr(requires {observer.join(k,x,w);})
                            observer.join(k,x,w);
                        c.equal++;total+=w;
                        break;
                    }
                    assert(z.len&&z.w>w);
                    children.push_back(k);++c.wide;total+=w;
                    x=z.to+dx;
                    observer.skip(k,x,w);
                }
                r.end=children.size();
                c.max_fan=std::max(c.max_fan,r.end-r.begin);
            }
            c.max_links=std::max(c.max_links,u(children.size()));
            c.burst=std::max(c.burst,u(close.size()));
            for(u j:close){
                auto landing=q.p[j].to,base=rendered;
                u words=0;
                while(j!=inf){
                    auto&t=q.p[j];auto&r=links[j];
                    assert(t.w==w&&!t.len);
                    ++words;
                    for(u h=r.end;h>r.begin;){
                        auto&z=q.p[children[--h]];
                        assert(z.start+z.len<=base);
                        if(z.len>q.n||rendered>q.n+q.n-z.len)return false;
                        if constexpr(SPELL){
                            pool.resize(rendered+z.len);
                            std::memcpy(pool.data()+rendered,pool.data()+z.start,z.len);
                        }
                        rendered+=z.len;
                    }
                    if constexpr(SPELL)pool.push_back(b(t.a));
                    rendered++;t.to=landing;t.start=base;t.len=rendered-base;
                    ++c.done;c.full+=t.len;
                    if(r.prior==inf)observer.seal(j,landing,w);
                    j=r.prior;
                }
                c.chain=std::max(c.chain,words);
                if(w==1)c.unit+=rendered-base;
            }
            if(c.done!=offset.back()-offset[w-1])return false;
        }
        c.rendered=rendered;
        assert(c.probe==c.wide+c.equal+c.strict&&c.pieces==c.done);
        return true;
    }
    wide capacity()const{
        return 4*(sorted.capacity()+offset.capacity()+close.capacity()+children.capacity())+
            links.capacity()*sizeof(Link)+pool.capacity();
    }
};
}
