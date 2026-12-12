#include "admissible.hpp"
#include <iostream>
#include <random>
using namespace tworeg;
using namespace std;
int main(){
    mt19937 g(325251);uint64_t tests=0,possible=0,exact=0;
    for(U n=2;n<=12;n++)for(int r=0;r<1000;r++){
        A q(n),t(n);
        B speed(n);
        U f=0;
        for(U i=0;i<n;i++){
            q[i]=1+g()%(f+1);f=max(f,q[i]);speed[i]=2+g()%12;
            if(i)t[i]=t[i-1]+(i==1?1:1+g()%14);
        }
        Constraints c(t,speed);tests++;
        if(!c.ok)continue;
        possible++;
        auto s=lax(q,c);auto w=triggers(q,s);
        for(U i=0;i<n;i++){
            assert((!s[i]||c.allowed[i])&&(!c.forced[i]||s[i]));
        }
        for(U k=1;k<(1u<<n);k+=2){
            B z(n);
            for(U i=0;i<n;i++)z[i]=(k>>i)&1;
            auto ready=release(z);
            bool fit=true;
            for(U i=0;i<n;i++)if(ready[i]!=n&&t[ready[i]]+speed[ready[i]]>t[i])fit=false;
            if(!fit)continue;
            auto y=triggers(q,z);exact++;
            for(U i=0;i<n;i++)assert(w[i]>=y[i]);
        }
    }
    cout<<"trials "<<tests<<" valid "<<possible<<" candidates "<<exact<<'\n';
}
