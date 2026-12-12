#include "rotation.hpp"
#include <deque>
#include <iostream>
#include <map>
#include <bit>
using namespace rotor;
using namespace std;
struct Test{
    uint64_t schedules=0,orders=0,checks=0,trials=0,valid=0,miss=0,strict=0,wild=0;
    void rotate(U n){
        A labels(n);iota(labels.begin(),labels.end(),0u);
        for(U bits=0;bits<1u<<n;bits++){
            B s(n);
            for(U i=0;i<n;i++)s[i]=(bits>>i)&1;
            auto g=owner(s),when=release(s);
            auto t=labels;
            for(U i=0;i<n;i++)t[i]=(g[i]+1)%n;
            auto v=t;sort(v.begin(),v.end());assert(v==labels);
            B target(n);
            for(U i=0;i<n;i++)target[(i+1)%n]=s[i];
            U a=0,b=(first(s)+1)%n;
            A source(n,n);
            U extra=0;
            for(U i=0;i<n;i++){
                assert(a==i&&when[i]==source[i]);
                U z=t[a];
                assert(bool(target[z])==bool(s[i]));
                if(z>i&&g[i]>=i&&!(s[i]&&g[i]==i))source[z]=i;
                if(s[i]){
                    U len=g[i]>i?g[i]-i:n+g[i]-i;
                    extra+=len;
                    a=b;b=z;
                }else a=z;
            }
            assert(a==0&&(!bits||b==(first(s)+1)%n));
            assert(extra==(bits?n:0));schedules++;
        }
    }
    void test(const A &q,U m,const A&h,bool ordered){
        ++orders;
        auto s=greatest(q,h);auto e=recent(q,h);
        U n=q.size(),mask=0;
        for(U j=0;j<n;j++)mask|=U(s[j])<<j;
        U united=0;
        for(U i=0;i<(1u<<n);i++){
            B v(n);
            for(U j=0;j<n;j++)v[j]=(i>>j)&1;
            trials++;
            if(!fits(q,h,v))continue;
            united|=i;
            valid++;
        }
        if(united!=mask||!fits(q,h,s))abort();
        bool gap=true;
        for(U i=1;i<m;i++)gap&=h[i]>i;
        if(ordered&&gap){
            assert(fits(q,h,e)&&e[0]&&s[0]);
            strict+=e!=s;
            checks++;
        }
    }
    void all(U n){
        A q(n);
        auto gen=[&](auto self,U i,U m)->void{
            if(i<n){
                for(U a=1;a<=m+1;a++){q[i]=a;self(self,i+1,max(m,a));}
                return;
            }
            for(U w=0;w<=m;w++)test(q,m,range(m,w),true);
            if(n<=5){
                A h(m+1);
                auto hh=[&](auto inner,U x)->void{
                    if(x<=m){
                        for(U v=x;v<=m;v++){h[x]=v;inner(inner,x+1);}
                        return;
                    }
                    test(q,m,h,true);
                    A z=q;reverse(z.begin(),z.end());
                    test(z,m,h,false);wild++;
                };
                hh(hh,1);
            }
        };
        gen(gen,0,0);
    }
};
int main(){
    Test t;
    for(U n=1;n<=17;n++)t.rotate(n);
    for(U n=1;n<=8;n++)t.all(n);
    cout<<"rotations "<<t.schedules<<" horizons "<<t.orders<<" flipped "<<t.wild
        <<" candidates "<<t.trials<<" valid "<<t.valid<<" causal "<<t.checks<<" strict "<<t.strict<<'\n';
}
