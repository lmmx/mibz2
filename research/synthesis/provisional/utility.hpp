#pragma once
#include "model.hpp"
#include <numeric>
#include <array>
#include <cstring>
namespace provisional{
using namespace lead;
using I=int;
using std::min;
using std::max;
constexpr u mask=(1u<<30)-1;
constexpr u limit=(1u<<20)-1;
inline void overlap(const Delivery&d,Demand &a){
    a.derive(d,d.ticks);
    u next=0;
    for(u i=0;i<d.m;i++){
        u n=a.amount[i];
        a.ready[i+1]=a.ready[i]+d.ticks[i]-next;
        next=n&&n<4?1:n/32+std::popcount(n&31);
        a.bytes[i+1]=a.bytes[i]+next;
    }
}
inline u bit(u i){return 1u<<i;}
inline u take(u &a){assert(a);u p=std::countr_zero(a);a&=a-1;return p;}
struct Form{
    // For each order-sensitive line, the occupied words in required order.
    // A group head starts a new row of the order.
    u head=0,count=0;
    b perm[16]{};
    void read(const Slot&s){
        reorder::Hidden g;g.unpack(s.header(),s);
        for(u j=0;j<g.t;j++){
            head|=bit(count);
            u end=g.offset[j+1],begin=count;
            for(u k=begin;k<end;k++)perm[count++]=k;
            // Decode the group digit, observing only relative comparisons.
            wide digit=reorder::Hidden::rank(s,begin,end);
            u pool=(bit(end)-1)^(bit(begin)-1);
            for(u i=begin;i<end;i++){
                wide radix=fact(end-i-1);
                u r=digit/radix;digit%=radix;
                u t=pool;
                for(u k=0;k<r;k++)take(t);
                u id=take(t);pool^=bit(id);
                perm[id]=i;
            }
            assert(!digit&&!pool);
        }
        for(u i=1;i<count;i++)if(!(head&bit(i)))
            assert((s.a[perm[i-1]]&mask)<(s.a[perm[i]]&mask));
    }
    void fill(Slot&s,u have)const{
        u last=0;
        for(u i=0;i<count;i++){
            if(head&bit(i))last=0;
            auto &x=s.a[perm[i]];
            if(!(have&bit(perm[i])))x=(x&~mask)|last;
            assert((x&mask)>=last&&(x&mask)<=limit);
            last=(x&mask)+1;
        }
    }
    bool good(const Slot&s)const{
        for(u i=1;i<count;i++)if(!(head&bit(i)))
            if((s.a[perm[i-1]]&mask)>=(s.a[perm[i]]&mask))return false;
        return true;
    }
};
struct Given{
    const Delivery&d;
    const Demand&a;
    const Clock&t;
    const Link&z;
    const u power;
    V<u> owner,k,form;
    V<Form> forms;
    V<Slot> blank;
    u out_extra=0,extras=0;
    Given(const Delivery&d0,const Demand&a0,const Clock&t0,const Link&z0,u p=2):
        d(d0),a(a0),t(t0),z(z0),power(p),owner(16*d.s.size(),~0u),k(d.s.size()),form(d.s.size()),forms(1),blank(z.table){
        for(u v:d.cursor){
            u x=z.id[v];assert(v/16==x/16&&owner[x]==~0u);
            owner[x]=v;k[x/16]++;
            blank[x/16].a[x%16]|=mask;
        }
        for(u i:d.first){
            u l=d.cursor[i]/16;
            for(u j=0;j<16;j++)assert((owner[l*16+j]!=~0u)==(j<k[l]));
            if((blank[l].header()&255)>=248){
                form[l]=forms.size();forms.emplace_back();
                forms.back().read(z.table[l]);
                assert(forms.back().count==k[l]);
            }
        }
        for(u i=0;i<d.m;i++){
            if(a.bytes[i+1]>a.bytes[i]+1)out_extra+=a.bytes[i+1]-a.bytes[i]-1;
            if(a.bytes[i+1]>i+1)extras=max(extras,a.bytes[i+1]-i-1);
        }
    }
};
} // namespace provisional
