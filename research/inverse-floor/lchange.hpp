#include "unamb.hpp"
#include <map>
#include <bit>
using namespace unamb;
#pragma once
struct Member{wide L,word;};
struct Forest{
    V<u> p;u n;
    explicit Forest(u m):p(m),n(m){std::iota(p.begin(),p.end(),0u);}
    u get(u i){
        while(p[i]!=i){p[i]=p[p[i]];i=p[i];}
        return i;
    }
    void join(u a,u c){
        a=get(a);c=get(c);
        if(a!=c){p[a]=c;n--;}
    }
};
struct Necklace{
    V<u> sa;
    Bytes word;
    Member row;
    bool build(u n,u s,u h){
        word.resize(n);sa.resize(n);
        row.word=row.L=0;
        for(auto&x:word){x=h%s;h/=s;row.word=row.word*4+x;}
        auto less=[&](u i,u j){
            for(u k=0;k<n;k++){
                u y=word[(i+k)%n],z=word[(j+k)%n];
                if(y!=z)return y<z;
            }
            return false;
        };
        for(u j=1;j<n;j++)if(!less(0,j))return false;
        std::iota(sa.begin(),sa.end(),0u);
        std::sort(sa.begin(),sa.end(),less);
        for(u x:sa)row.L=row.L*4+word[(n+x-1)%n];
        return true;
    }
};
std::string digits(wide x,u n){
    std::string z(n,'0');while(n){z[--n]+=x%4;x/=4;}return z;
}
