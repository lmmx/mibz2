#include "optimize.hpp"
#include <iostream>
#include <random>
using namespace tworeg;
using namespace std;
int main(){
    mt19937 g(560119);
    Size trial=0,all=0,fit=0,ahead=0,alt=0,width=0;
    for(U n=1;n<=12;n++)for(int it=0;it<1000;it++){
        A q(n),stores(n+1);
        B speed(n);
        U f=0;
        for(U i=0;i<n;i++){
            q[i]=1+g()%(f+1);f=max(f,q[i]);speed[i]=1+g()%12;
            stores[i+1]=stores[i]+g()%4;
        }
        A h(f+1);
        for(U i=1;i<=f;i++){
            U a=min(f,i+1);h[i]=a+g()%(f+1-a);
        }
        A exact(n),desired(n);
        B early=earliest(speed);
        Cost c;
        for(U i=0;i<n;i++){
            exact[i]=c.start;
            desired[i]=it%2?exact[i]:i?desired[i-1]+1+g()%12:0;
            c.advance(speed[i],early[i]);
        }
        auto opt=best(q,h,speed,stores);
        width=max(width,Size(opt.width));
        auto gate=Constraints(desired,speed).match(q,h);
        U total=UINT32_MAX,possible=0;
        B united(n);
        for(U k=0;k<1u<<n;k++){
            B s(n);for(U j=0;j<n;j++)s[j]=(k>>j)&1;
            auto r=release(s);
            bool yes=true;
            A t(n);
            U tail=0,finish=0;
            for(U i=0;i<n;i++){
                t[i]=i?t[i-1]+1:0;
                if(r[i]!=n){
                    t[i]=max(t[i],U(t[r[i]]+speed[r[i]]));
                    yes&=desired[i]>=desired[r[i]]+speed[r[i]];
                }
                assert(exact[i]<=t[i]);
                tail=max(tail+1,t[i]+speed[i]);
                finish=max(finish,tail)+stores[i+1]-stores[i];
            }
            all++;
            if(!fits(q,h,s))continue;
            fit++;
            if(s[0])total=min(total,finish);
            if(yes){possible++;for(U j=0;j<n;j++)united[j]|=s[j];}
        }
        assert(total==opt.finish);
        assert(gate.empty()==!possible);
        if(!gate.empty())assert(gate==united);
        trial++;ahead+=!gate.empty();alt+=opt.s!=greatest(q,h);
    }
    cout<<"trials "<<trial<<" plans "<<all<<" admissible "<<fit<<" timelines "<<ahead<<" different "<<alt<<" frontier "<<width<<'\n';
}
