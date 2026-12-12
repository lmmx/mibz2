#include "certify.hpp"
#include <random>
using namespace paid;
using std::cout;
int main(){
    std::mt19937 rng(20261212);
    Z instances=0,sets=0,savings=0;
    for(int m=0;m<=9;m++)for(int c=0;c<350;c++){
        ++instances;
        int n=1<<m;
        Bytes t(m);int basis=rng()%n;
        for(int i=0;i<m;i++)t[i]=(basis>>i)&1;
        int k=1+rng()%3;vector<Poly> p(k);Certificate v;
        for(auto& x:p){
            int r=1+rng()%12;
            for(int i=0;i<r;i++){
                Term a;
                for(int j=0;j<m;j++)if(rng()%3==0)a.push_back(j);
                x.add(a,int(rng()%7)-3);
            }
            v.add(x,t);
        }
        v.solve();
        int all=0,answer=m;
        for(int i=0;i<n;i++){
            bool valid=true;Bytes a(m);
            for(int j=0;j<m;j++)a[j]=(i>>j)&1;
            for(auto& x:p)valid&=x.eval(a)==x.eval(t);
            if(!valid){
                int flips=i^basis;
                if(__builtin_popcount(flips)==1)all|=flips;
            }
        }
        assert(__builtin_popcount(all)==int(v.forced.size()));
        for(int use=0;use<n;use++){
            ++sets;
            if(__builtin_popcount(use)>=answer)continue;
            int free=(n-1)^use;
            bool good=true;
            for(int flip=free;flip>0;flip=(flip-1)&free){
                Bytes a(m);
                for(int j=0;j<m;j++)a[j]=((flip^basis)>>j)&1;
                for(auto& x:p)good&=x.eval(a)==x.eval(t);
                if(!good)break;
            }
            if(good)answer=__builtin_popcount(use);
        }
        assert(answer==int(v.best.size()));savings+=v.possible.size()-answer;
        vector<Poly> t0=p;
        Reading r;r.solve(t0,[&](int id){return t.at(id);});
        for(int i=0;i<k;i++)assert(t0[i].e.empty()&&t0[i].v==p[i].eval(t));
    }
    cout<<"systems "<<instances<<" subsets "<<sets<<" global less minimum "<<savings<<"\n";
}
