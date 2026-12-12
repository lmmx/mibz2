#pragma once
#include "descent.hpp"
#include <bit>
namespace burst {
// One thin piece per real unswallowed source with letter in to.
// Group only their image-side entrances for the endpoint projection.
inline void grouped(Ink&q,const Input&s,u h){
    q.n=s.n;q.mark=inf;q.m=0;q.p.clear();q.page.clear();
    for(auto&v:q.entrances)v.clear();
    std::array<u,256> count{},pos{};
    for(u a:s.r)count[a&255]+=a>>8;
    std::exclusive_scan(count.begin(),count.end(),pos.begin(),0u);
    auto part=[&](u x,u a,u w){
        if(!w)return;
        u y=pos[a];pos[a]+=w;
        if(w<=h){
            if(s.p-x<w){q.mark=q.p.size();assert(x==s.p&&w==1);}
            auto&v=q.entrances[a];
            if(!v.empty()&&v.back().x+v.back().w==y)v.back().w+=w;
            else v.push_back({y,w});
            q.p.push_back({x,a,w,256,0,0});q.m+=w;
        }else q.p.push_back({x,y,w,a,0,0});
    };
    u i=0;
    for(u a:s.r){
        u w=a>>8,j=a&255;
        if(s.p-i<w){
            auto k=s.p-i;part(i,j,k);part(s.p,j,1);part(s.p+1,j,w-k-1);
        }else part(i,j,w);
        i+=w;
    }
    assert(i==s.n&&q.mark!=inf);
    u j=0;
    for(u x=0;x<s.n;x+=16){
        while(x>=q.p[j].from+q.p[j].w)j++;
        q.page.push_back(j);
    }
}
// S=0: fixed dense elementary names with independent written bit.
// S>0: allocate room only for touched slabs. No receipt lists.
template<u S>struct Delta {
    static constexpr u sh=S?S:6,len=1u<<sh;
    using Mask=std::conditional_t<(sh<=4),uint16_t,std::conditional_t<(sh<=5),u,wide>>;
    V<Mask> mask;
    V<u> regs,slot;
    u issued=0,rows=0,touched=0,changed=0,slabs=0;
    void setup(u n){
        mask.assign(n/len+1,0);
        if constexpr(S)slot.resize(mask.size());
        if(regs.size()<n+len)regs.resize(n+len);
        issued=rows=touched=changed=slabs=0;
    }
    void put(u x,u name){
        ++issued;
        auto i=x>>sh,j=x&(len-1);
        Mask bit=Mask(1)<<j;
        auto m=mask[i];
        if(!m){
            if constexpr(S)slot[i]=slabs*len;
            ++slabs;
        }
        auto at=S?slot[i]+j:x;
        if(m&bit)regs[at]^=name;
        else{
            mask[i]=m|bit;regs[at]=name;touched++;
        }
    }
    void flip(u x,u w,u name){put(x,name);put(x+w,name);}
    template<class F>void read(F visit){
        u val=0,prev=0;
        for(u i=0;i<mask.size();i++){
            auto bits=mask[i];
            while(bits){
                u j=std::countr_zero(bits);
                auto x=(i<<sh)+j;
                auto delta=regs[S?slot[i]+j:x];
                bits&=bits-1;
                if(!delta)continue;
                ++changed;
                if(val&&x>prev){visit(prev,x-prev,val);rows+=x-prev;}
                prev=x;val^=delta;
            }
        }
        assert(!val);
    }
    wide bytes(u n)const{
        return mask.size()*sizeof(Mask)+4*(S?slabs*len+slot.size():n+1);
    }
};
struct Fragment {u start,n,key;};
struct Order {
    V<Fragment> f;
    V<u> remaining;
    u gaps=0,letters=0,alive=0,active=0,runs=0,m=0,mark=0;
    void begin(const Ink&q){
        f.clear();remaining.resize(q.p.size());
        for(u i=0;i<q.p.size();i++)remaining[i]=q.p[i].w;
        gaps=letters=alive=active=runs=m=0;mark=inf;
    }
    void end(const Ink&q,const Descent&z){
        for(u i=0;i<q.p.size();i++){
            auto&p=q.p[i];
            if(i==q.mark)mark=m;
            if(p.a==256){m+=p.w;continue;}
            if(z.links[i].prior!=inf){assert(remaining[i]==p.w);remaining[i]=0;}
            if(auto w=remaining[i]){
                active++;alive+=w;letters+=p.len;
            }
            m+=remaining[i];
        }
        assert(mark<m&&q.m+alive==m);
        u last=inf,total=0;
        for(auto r:f){runs+=last!=r.key;last=r.key;total+=r.n;}
        assert(total==m);
    }
};
template<u S>struct Project : Order{
    Delta<S> d;
    void init(const Ink&q){
        begin(q);d.setup(q.n);
        for(u a=0;a<256;a++)for(auto t:q.entrances[a]){
            d.flip(t.x,t.w,a+1);gaps++;
        }
    }
    void skip(u k,u x,u w){
        assert(remaining[k]>=w);remaining[k]-=w;
        d.flip(x,w,k+257);
    }
    void seal(u k,u x,u w){d.flip(x,w,k+257);}
    void collect(const Ink&q,const Descent&z){
        d.read([&](u x,u len,u val){f.push_back({x,len,val});});
        end(q,z);
    }
};
}
