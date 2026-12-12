#include "ribbon.hpp"
#include <random>
using namespace ranges;
using std::cout;
U valid=0,checks=0,joins=0,varying=0,arbitrary=0,trials=0,best=0;
void check(System s,int n,const Bytes& expected,int k,int policy,int flip){
    Stack bank;
    int quiet=0;
    for(int h=0;;h++){
        assert(h<3000);best=max(best,U(h+1));
        if((!h&&flip==2)||(h&&flip!=0))s=s.reversed();
        Contraction t(bank,s,k,policy);
        t.build();
        auto p=t.project(flip!=0);
        auto b=t.bill;
        if(policy==2){
            for(int i:p.d.L){
                auto a=p.d.e[i];
                if(a.w<2)continue;
                View v=p.x[i];
                for(int j=1;j<a.w;j++)if(!bank.equal(v,v.cut(j))){++varying;break;}
            }
        }
        assert(p.read(bank,n)==expected);
        joins+=b.mass;++checks;
        quiet=!b.mass&&!b.allowed?quiet+1:0;
        s=std::move(p);
        if(quiet>=(flip?2:1)||s.size()==s.d.n)break;
    }
    ++trials;
}
void test(const Column& c){
    auto d=diag::Dense(c);if(d.period!=c.n)return;
    ++valid;
    Bytes ref;for(int p=c.primary,k=0;k<c.n;k++,p=d.psi[p])ref.push_back(d.f[p]);
    for(int j=0;j<3;j++)for(int f=0;f<3;f++){
        System s;s.load(c,f!=0);check(std::move(s),c.n,ref,1,j,f);
    }
}
int main(){
    diag::synthetic(test);
    std::mt19937 rng(97173);
    for(int it=0;it<1000;it++){
        int n=10+rng()%191;
        // A primitive independent interval exchange. Reverse direction
        // at the mark before any contraction to isolate both ports.
        vector<int> ranks(n),next(n);
        std::iota(ranks.begin(),ranks.end(),0);
        if(it%3)std::shuffle(ranks.begin(),ranks.end(),rng);
        for(int i=0;i<n;i++)next[ranks[i]]=ranks[(i+1)%n];
        System q;q.d.n=n;q.d.p=ranks.front();
        for(int i=0;i<n;i++)q.push(next[i],i,1,{i+1,0});
        q.f_order();
        Bytes ref(ranks.rbegin(),ranks.rend());
        for(int f:{0,1,2}) {
            Stack start;
            Contraction t(start,q,1,2);t.build();auto p=t.project(true);
            assert(p.read(start,n)==ref);
            // Exercise the first coalescence as part of this full run.
            check(q,n,ref,1,2,f);
        }
        ++arbitrary;
    }
    cout<<"full "<<valid<<" arbitrary "<<arbitrary<<" trials "<<trials<<" checks "<<checks<<" joins "<<joins<<" variable "<<varying<<" rounds "<<best<<"\n";
}
