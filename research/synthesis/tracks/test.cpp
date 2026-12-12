#include "functional.hpp"
#include <random>
#include <iostream>
namespace tapes {
long long n=0,states=0,requests=0,letters=0,slots=0,whole=0,reset=0,bulk=0;
void run(const Word& f,const vector<T>& d,bool exact=true){
    Plan z(f,d);auto a=z.emit(f,d);
    vector<Word> w(f.size());
    for(int i=0;i<int(f.size());i++){
        int s=i;
        for(int j=0;j<d[i];j++){assert(s>=0);w[i].push_back(s);s=f[s];}
        letters+=d[i];requests+=bool(d[i]);
    }
    assert(z.volume==a.size()&&a.check(w));
    if(exact){
        Greedy g(w);
        vector<int> occ(f.size());
        for(auto& v:g.bank.tape)for(int j:v)++occ[j];
        for(auto& v:a.tape)for(int j:v)--occ[j];
        assert(std::all_of(occ.begin(),occ.end(),[](int n){return !n;}));
    }
    ++n;states+=f.size();whole+=z.whole;reset+=z.reset;bulk+=z.extra;slots+=z.volume;
}
}
int main(){
    using namespace tapes;
    for(int k=1;k<=4;k++){
        Word f(k);
        vector<T> d(k);
        auto profiles=[&](auto self,int j)->void{
            if(j==k){run(f,d);return;}
            int i=j;
            for(int h=0;h<=4;h++){
                d[j]=h;self(self,j+1);
                if(i<0)break;
                i=f[i];
            }
        };
        auto enum_f=[&](auto self,int j)->void{
            if(j==k){profiles(profiles,0);return;}
            for(int i=-1;i<k;i++){f[j]=i;self(self,j+1);}
        };
        enum_f(enum_f,0);
    }
    std::mt19937 rng(9381);
    for(int t=0;t<12000;t++){
        int k=1+rng()%45;Word f(k);vector<T> d(k);
        for(int& v:f)v=int(rng()%(k+1))-1;
        for(int i=0;i<k;i++){
            int j=i,top=(t%3==0)?rng()%7:rng()%80;
            while(j>=0&&d[i]<top){++d[i];j=f[j];}
        }
        run(f,d);
    }
    {
        Word f={1,2,1,1,-1};vector<T> d={1000000000000LL,1000000000001LL,5,19,1};
        Plan x(f,d);assert(x.volume==1000000000022LL);
    }
    std::cout<<n<<" functional systems, "<<states<<" states and "<<requests<<" nonempty requests, "<<letters<<" requested, "<<slots<<" stored, "<<bulk<<" by bulk, "<<whole<<" whole cycles, "<<reset<<" reset cycles\n";
}
