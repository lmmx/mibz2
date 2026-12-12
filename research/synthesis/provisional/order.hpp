#pragma once
#include "utility.hpp"
namespace provisional{
// All true outgoing addresses are distinct within a group. Target and initial
// are increasing along perm. The latter is the minimum extension on less data.
struct Updates{
    u n=0,chunk[17]{};
    void plan(const Form&f,const Slot&begin,const Slot&target,u side){
        u prev=0;u stage=0;
        for(u pos=f.count;pos--;){
            u j=f.perm[pos];
            if(pos+1==f.count||(f.head&bit(pos+1))||
                    (target.a[j]&mask)<(begin.a[f.perm[pos+1]]&mask)){
                stage=0;
            }else{
                // Need the next greater address displaced at the same or
                // a previous store. This relation suffices by transitivity.
                assert(prev);
            }
            if(begin.a[j]==target.a[j]){
                prev=0;continue;
            }
            assert((begin.a[j]&mask)<(target.a[j]&mask));
            if(((stage^side)&1)!=(j>>3))stage++;
            assert(stage<17);
            chunk[stage]|=bit(j);
            n=max(n,stage+1);
            prev=1;
        }
        if(n&&!chunk[0]){
            --n;for(u i=0;i<n;i++)chunk[i]=chunk[i+1];
            chunk[n]=0;
        }
    }
    void apply(const Form&f,Slot&s,const Slot&target)const{
        for(u i=0;i<n;i++){
            auto temp=s;
            u group=chunk[i];assert(group);
            u half=std::countr_zero(group)>>3;
            while(group){
                u j=take(group);assert(j/8==half);
                temp.a[j]=target.a[j];
            }
            std::memcpy(s.a+8*half,temp.a+8*half,32);
            assert(f.good(s));
        }
        assert(!std::memcmp(&s,&target,sizeof(s)));
    }
};
inline Updates steps(const Form&f,const Slot&begin,const Slot&target){
    assert(f.good(begin)&&f.good(target));
    Updates a,b;a.plan(f,begin,target,0);b.plan(f,begin,target,1);
    return a.n<=b.n?a:b;
}
} // namespace provisional
