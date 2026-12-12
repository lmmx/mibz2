#pragma once
#include "../lengths/source.hpp"
#include <array>
#include <cstdint>
#include <limits>
namespace fibre {
using namespace codeword;
using std::array;
constexpr int W=32;
struct Slot {
    int width;
    const int *lens; // indexed by rank; null in width-only version
    int target;
    unsigned low; // permitted ranks strictly between 0 and W
    Slot()=default;
    Slot(int w,const int *len,int length,int sigma):width(w),lens(len),target(length),low(0){
        for(int j=1;j<std::min(W,sigma);j++)if(ok(j))low|=1u<<j;
    }
    bool ok(int r) const{return r>0&&(!lens||lens[r]==target);}
};
struct Label {
    int a,h,r;
    bool operator==(Label b) const{return a==b.a&&h==b.h&&r==b.r;}
};
struct Agree {
    static constexpr int missing=-2,diff=-1;
    int a=missing,h=missing,r=missing;
    static int add(int x,int y){return x==missing||x==y?y:diff;}
    void see(Label e){
        a=add(a,e.a);
        h=add(h,e.h);
        r=add(r,e.r);
    }
    bool stable()const{return a>=0&&h>=0;}
};
struct Action {
    // First d members of the exit order. Untouched slots follow in order.
    array<int,W> order{};
    int d=0;
    array<int,256> H{};
};
struct Cost {
    uint64_t nodes=0,dead=0,branches=0,fresh=0,fresh_bad=0,success=0;
};
struct Record {
    int n=0;
    array<Slot,W> slots;
    void push(Slot e){assert(n<W);slots[n++]=e;}
    // Project one representation as a reference. The reverse does not
    // take ranks or know the interpretation of any entry slot.
    Action evaluate(const int *rank,Label* y=nullptr)const{
        int s[256]; std::iota(s,s+256,0);
        Action a;
        for(int i=0;i<n;i++){
            int r=rank[i],h=s[r];
            assert(slots[i].ok(r));
            if(y)y[i]={h,a.H[h],r};
            a.d+=a.H[h]==0;
            a.H[h]+=slots[i].width;
            std::rotate(s,s+r,s+r+1);
        }
        std::copy(s,s+a.d,a.order.begin());
        return a;
    }
    template<class Mark>
    uint64_t undo(Action& a,int m,int d,Cost& q,Mark& mark)const {
        ++q.nodes;
        assert(d>=0&&m>=0&&m<=n);
        if(!m){assert(!d);return 1;}
        if(!d||d>m){++q.dead;return 0;}
        int t=m-1,k=a.order[0],h=a.H[k]-slots[t].width;
        if(h<0||(d==m&&h>0)){++q.dead;return 0;}
        a.H[k]=h;
        uint64_t count=0;
        if(h==0){
            // Untouched before the letter: all slots but the d-1
            // remaining live ones. Reinsert in its single sorted place.
            ++q.fresh;
            int r=d-1+k;
            for(int j=1;j<d;j++){r-=a.order[j]<k;a.order[j-1]=a.order[j];}
            if(slots[t].ok(r)){
                count=undo(a,t,d-1,q,mark);
                if(count){mark(t,Label{k,0,r});++q.success;}
            }else ++q.fresh_bad;
            for(int j=d-1;j>0;j--)a.order[j]=a.order[j-1];
            a.order[0]=k;
        }else{
            unsigned bits=slots[t].low&(~0u>>(W-d));
            int pos=0;
            while(bits){
                ++q.branches;
                int j=__builtin_ctz(bits);bits&=bits-1;
                for(;pos<j;pos++)a.order[pos]=a.order[pos+1];
                a.order[j]=k;
                auto more=undo(a,t,d,q,mark);
                if(more){
                    mark(t,Label{k,h,j});++q.success;
                    if(count>std::numeric_limits<uint64_t>::max()-more)
                        throw std::overflow_error("large fibre");
                    count+=more;
                }
            }
            for(int j=pos;j>0;j--)a.order[j]=a.order[j-1];
            a.order[0]=k;
        }
        a.H[k]+=slots[t].width;
        return count;
    }
    template<class Mark>
    uint64_t reverse(Action a,Cost& q,Mark mark)const{
        auto id=undo(a,n,a.d,q,mark);
        assert(id);
        return id;
    }
};
}
