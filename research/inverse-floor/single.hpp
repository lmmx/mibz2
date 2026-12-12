#pragma once
#include "borrow.hpp"
namespace single{
using namespace borrow;
// Weighted strip and fixed coordinate grant, no history of its uses.
// The original bucket is needed when a count of 1 changed its letter.
struct Source {
    struct Stripe{u xwidth,from,to,cut;};
    u n=0,size=0;
    std::array<u,256> c{};
    V<Stripe> v;
    V<std::pair<u,u>> order;
    static constexpr u low=0xffffffu;
    void load(const Encode&e,const Segments&g){
        n=e.n;size=e.output.size();order=e.order;v.clear();c=g.c;
        u j=0;
        for(auto&t:e.p){
            while(j+1<g.runs.size()&&g.runs[j+1].x<=t.from)j++;
            auto i=g.runs[j].a;
            assert(g.f(t.to)==i&&t.width<=low);
            v.push_back({t.width|(u(t.times)<<24),t.from|(u(i)<<24),t.to|(u(t.a)<<24),t.cut});
        }
    }
    void simple(Encode&e)const{
        e.n=n;e.end=size;e.output.resize(size);e.c={};e.p.clear();e.pages.clear();e.open.clear();
        e.order=order;e.leaves.resize(order.size());e.slots.assign(order.size(),{});
        for(auto&t:v){
            if(t.cut!=inf)e.leaves[t.cut]=e.p.size();
            e.p.push_back({t.from&low,t.xwidth&low,t.to&low,t.cut,b(t.to>>24),b(t.xwidth>>24)});
        }
        u i=0;
        for(u x=0;x<n;x+=1u<<Encode::shift){
            while(x>=e.p[i].from+e.p[i].width)i++;
            e.pages.push_back(i);
        }
    }
};
struct Directory {
    struct Cell {wide starts;u singles;u dual;};
    V<Cell> v;
    static constexpr u widthBase=1u<<18,mask=0x7fffffffu;
    u ones=0,wides=0;
    u before(u x)const{
        auto c=v[x>>6];
        return c.singles+(c.dual&mask)+std::popcount(c.starts<<(63-(x&63)))-1;
    }
    // y is either a one-row slot or in a wider strip.
    // The high bit is the following cell's first start.
    u id(u y)const{
        auto c=v[y>>6];
        wide one=c.starts&((c.starts>>1)|(wide(c.dual>>31)<<63));
        u shift=63-(y&63);
        auto front=one<<shift;
        if(front>>63)return c.singles+std::popcount(front)-1;
        return widthBase+(c.dual&mask)+std::popcount((c.starts<<shift)^front)-1;
    }
    void build(const Source&s){
        v.assign((s.n+63)/64,{});
        for(auto&t:s.v){u x=t.from&Source::low;v[x>>6].starts|=wide(1)<<(x&63);}
        // For a short final cell include sentinel only in the shift
        // operand. It must not be counted as a separate starting strip.
        ones=wides=0;
        for(u j=0;j<v.size();j++){
            auto&z=v[j];
            wide t=j+1<v.size()?(v[j+1].starts&1)<<63:wide(1)<<((s.n-1)&63);
            u a=std::popcount(z.starts&((z.starts>>1)|t));
            z.singles=ones;z.dual=wides|u((t>>63)<<31);
            ones+=a;wides+=std::popcount(z.starts)-a;
        }
        // The sentinel never needs to be a queryable row. In a
        // partial final word, an extra bit above the last real row
        // supplies the answer to id(n-1) without changing any rank.
        if(s.n&63)v.back().starts|=wide(1)<<(s.n&63);
        assert(ones+wides==s.v.size());
    }
};
struct Machine{
    static constexpr u base=Directory::widthBase,raw=0xb00000,extra=0xf00000,
        low=Source::low,shut=inf-1;
    struct Wide{u x,wt,step,donor,len,mass;};
    struct Tail{u step,times,cut;};
    static_assert(sizeof(Wide)==24&&sizeof(Directory::Cell)==16);
    struct Call{u id,delta,high,prior;};
    Directory map;
    V<u> narrow;
    V<Wide> widecode;
    V<Tail> tails;
    V<Call> frames;
    u n=0,end=0,paid=0,escapes=0;
    enum Method{Rank,Cursor,Bind,Cached};
    static constexpr u fallback(u x){return raw|x;}
    static u fold(u id,u d,u x){
        return id<base?id:d<172?id+(d<<16):fallback(x);
    }
    static u encode(u id,u d){return id<base?id:id+(d<<16);}
    static u keyx(const Wide&t){return t.x&low;}
    u point(u x)const{
        u j=map.id(x);
        if(j<base)return j;
        return encode(j,x-keyx(widecode[j-base]));
    }
    template<Method M>u key(u link)const{
        u v=link&low;
        if constexpr(M==Rank)return point(v);
        return v>=raw?point(v&0xfffff):v;
    }
    // On a wide move preserve the raw destination until its memo
    // closes. A singleton need not carry this coordinate since it
    // cannot be executed until all wider frames have closed.
    template<Method M>bool bind(const Source&s,Encode&e,bool resize=true){
        n=s.n;end=s.size;paid=escapes=0;frames.clear();
        map.build(s);
        if(map.ones>=base||map.wides>=65536||n>=1u<<20)return false;
        narrow.resize(map.ones);widecode.resize(map.wides);tails.clear();
        if(resize)e.output.resize(s.size);
        e.order=s.order;e.slots.assign(s.order.size(),{});
        e.leaves.resize(e.order.size());
        u j=0;
        for(auto&t:s.v){
            u w=t.xwidth&low;
            if(w==1)continue;
            if(w>65532||t.cut!=inf)return false;
            widecode[j++]={t.from&low,w|((t.xwidth>>24)<<16),0,inf,t.to&low,0};
        }
        assert(j==map.wides);
        struct Finger{u pos,id;};
        std::array<Finger,256> f{};
        if constexpr(M==Cursor)for(u a=0;a<256;a++)if(s.c[a]<n)
            f[a]={map.before(s.c[a]),map.id(s.c[a])};
        u small=0,large=0;
        for(auto&t:s.v){
            u w=t.xwidth&low,x=t.to&low,link=x;
            if constexpr(M==Cursor){
                auto&q=f[t.from>>24];
                // q.id alone is not sufficient across a type change.
                // pos minus the index of this type counts the other.
                while(q.pos+1<s.v.size()&&(s.v[q.pos+1].from&low)<=x){
                    bool a=q.id>=base,b=(s.v[q.pos+1].xwidth&low)!=1;
                    q.id=a==b?q.id+1:q.pos-(q.id&(base-1))+(b?base:0);
                    q.pos++;
                }
                link=fold(q.id,x-(s.v[q.pos].from&low),x);
            }else if constexpr(M!=Rank){
                u k=map.id(x);
                link=k<base?k:fold(k,x-keyx(widecode[k-base]),x);
            }
            escapes+=link>=raw;
            u step=(t.to&~low)|link;
            if(w==1){
                if(t.xwidth>>24!=1||t.cut!=inf){
                    if(t.cut!=inf)e.leaves[t.cut]=tails.size();
                    narrow[small++]=extra|u(tails.size());
                    tails.push_back({step,t.xwidth>>24,t.cut});
                }else narrow[small++]=step;
            }else widecode[large++].step=step;
        }
        return true;
    }
    template<Method M>bool path(Encode&e,u tail){
        const auto&root=tails[e.leaves[tail]];
        u top=end,prior=paid;
        auto dst=e.output.data();
        auto put=[&](u step,u times){
            if(end<times||paid>=n)return false;
            end-=times;paid++;if(times)std::memset(dst+end,step>>24,times);
            return true;
        };
        if(!put(root.step,root.times))return false;
        u k=key<M>(root.step),x=0,w=1;
        for(;;){
            if(k<base){
                if(w>1)goto close;
                u z=narrow[k];
                if((z&low)<extra){
                    if(!end||paid>=n)return false;
                    dst[--end]=b(z>>24);paid++;k=key<M>(z);
                }else{
                    const auto&v=tails[z&0xfffff];
                    if(v.cut!=inf){
                        auto&r=e.slots[v.cut];
                        if(r.at!=inf)return false;
                        r={end,top-end,tail,paid-prior,0};
                        return true;
                    }
                    if(!put(v.step,v.times))return false;
                    k=key<M>(v.step);
                }
            }else{
                u id=k&65535,d=(k-base)>>16;
                auto&t=widecode[id];u width=t.wt&65535;
                if(w>width-d)goto close;
                if(t.donor==shut)return false;
                if(t.donor!=inf){
                    if(t.len>end||t.mass>n-paid||t.donor<end)return false;
                    end-=t.len;paid+=t.mass;
                    if(t.len)std::memcpy(dst+end,dst+t.donor,t.len);
                    x=t.step+d;
                    if constexpr(M==Cached){
                        if(!d){k=key<M>((t.wt>>16)|((t.x>>24)<<16));continue;}
                    }
                    k=point(x);
                }else{
                    if(width>w){
                        frames.push_back({id,d,end,paid});w=width;t.donor=shut;
                    }
                    if(!put(t.step,t.wt>>16))return false;
                    x=t.len;k=key<M>(t.step);
                }
            }
            continue;
            close:
            auto q=frames.back();frames.pop_back();
            auto&u0=widecode[q.id];
            u0.len=q.high-end;u0.mass=paid-q.prior;u0.donor=end;u0.step=x;
            if constexpr(M==Cached){
                u code=k<raw?k:fallback(x);
                u0.wt=(u0.wt&65535)|(code<<16);u0.x|=(code>>16)<<24;
            }
            w=frames.empty()?1:widecode[frames.back().id].wt&65535;
            if(q.delta){x+=q.delta;k=point(x);}
        }
    }
    template<Method M>bool run(Encode&e){
        for(auto&q:e.order)if(!path<M>(e,q.second))return false;
        return end==0&&paid==n;
    }
    wide core()const{return wide(map.v.size())*16+4*narrow.size()+24*widecode.size()+12*tails.size();}
    wide total(const Encode&e)const{
        return core()+16*frames.capacity()+e.output.size()+e.slots.size()*sizeof(Encode::Chunk)
               +e.leaves.size()*4+e.order.size()*sizeof(std::pair<u,u>);
    }
};
}
