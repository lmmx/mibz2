#pragma once
#include "halos.hpp"
namespace burst {
// Q=union I(aaaa), D=psi^4 Q, E=psi D. Row is the cut BEFORE
// a byte. Alarm at D inspects the next byte, at E the last byte.
// No primary or emitted byte needed to derive either cut set.
struct EndTags {
    Halos diagonal;
    V<u> after;
    u fused=0,checks=0;
    static constexpr u flag=1u<<31;
    // General sparse select, with in-order targets. Their partition
    // into the 256 segments can be made once from the histogram.
    template<class Visitor>
    static void inverse(const Input&s,const V<u>&set,Visitor visit){
        if(set.empty())return;
        std::array<u,256> freq{},start{},index{},limit{};
        for(auto v:s.r)freq[v&255]+=v>>8;
        std::exclusive_scan(freq.begin(),freq.end(),start.begin(),0u);
        u j=0;
        for(u a=0;a<256;a++){
            index[a]=j;
            while(j<set.size()&&set[j]<start[a]+freq[a])++j;
            limit[a]=j;
        }
        assert(j==set.size());
        u x=0;
        for(auto v:s.r){
            u a=v&255,w=v>>8,end=start[a]+w;
            auto&b=index[a];
            while(b<limit[a]&&set[b]<end){
                u z=set[b++];assert(z>=start[a]);
                visit(x+(z-start[a]));
            }
            start[a]=end;x+=w;
        }
        assert(index==limit&&x==s.n);
    }
    void derive(const Input&s){
        diagonal.build(s,false);
        after.clear();
        inverse(s,diagonal.cut[3],[&](u v){after.push_back(v);});
        assert(after.size()==diagonal.cyclic&&std::is_sorted(after.begin(),after.end()));
    }
    // Mark thin terminals on the normal L scan. One extra bit per
    // flagged run; use a cursor even when the majority are ordinary.
    template<class Add> void parts(const Input&s,bool last,Add add){
        auto&v=last?after:diagonal.cut[3];
        u i=0,x=0;
        fused=0;checks=0;
        for(u a:s.r){
            u end=x+(a>>8);
            while(i<v.size()&&v[i]<end){
                ++checks;
                u j=i++;
                while(i<v.size()&&v[i]==v[i-1]+1&&v[i]<end)i++;
                if(v[j]!=x)add(x,v[j]-x,b(a),false);
                add(v[j],i-j,b(a),true);++fused;x=v[j]+i-j;
            }
            if(end!=x)add(x,end-x,b(a),false);
            x=end;
        }
        assert(x==s.n&&i==v.size());
    }
};
struct Threshold{
    // d is the offset of a possible count byte in the finite raw lap.
    u eligible=4;
    bool accept(u d){
        if(d<eligible)return false;
        eligible=d+5;return true;
    }
    bool missing(u n,bool alarm)const{return alarm&&n>=eligible;}
};
}

