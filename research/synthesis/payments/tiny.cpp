#include "algebra.hpp"
#include <random>
using namespace paid;
using std::cout;
Z checks=0,worlds=0,feasible=0,full=0;
Bytes make(const Source& s,const Bytes& t){
    Bytes l(s.n);vector<int> w(s.n);
    for(int a:s.letters)for(auto r:s.q[a]){
        int i=r.bit<0||!t[r.bit]?r.b0:r.b1;
        for(int j=i;j<i+r.w;j++){
            l.at(j)=a;
            w.at(j)++;
        }
    }
    for(int x:w)assert(x==1);
    return l;
}
void trial(const Column& c,bool same,bool strict){
    Bytes t;
    Source x(c,same,strict,t);
    auto check=diag::from(make(x,t),c.primary);
    assert(check.runs.size()==c.runs.size());
    for(unsigned i=0;i<check.runs.size();i++)assert(check.runs[i].symbol==c.runs[i].symbol&&check.runs[i].len==c.runs[i].len);
    if(int(t.size())>12)return;
    ++checks;
    Results r;std::map<std::pair<int,int>,Poly> h;
    r.compute(x,t,[&](int a,int b,const Poly& v){h[{a,b}]=v;});
    auto &q=r.pay;
    std::array<Poly*,5> answer{&q.number,&q.delta,&q.reserve,&q.overlap,&q.seam};
    std::array<vector<Z>,5> values;
    for(int z=0;z<(1<<t.size());z++){
        ++worlds;
        Bytes v;for(unsigned i=0;i<t.size();i++)v.push_back((z>>i)&1);
        auto alt=diag::from(make(x,v),c.primary);
        if(strict)assert(alt.runs.size()==c.runs.size());
        Dense d(alt);
        std::map<std::pair<int,int>,int> counts;
        std::array<Z,5> a{};
        auto start=[&](int i){
            int b=d.f[i];
            for(int j=0;j<3;j++){i=d.psi[i];if(d.f[i]!=b)return false;}
            return true;
        };
        for(int i=0;i<c.n;i++)if(start(i)){
            int j=i;
            for(int k=0;k<4;k++){j=d.psi[j];a[4]+=j==c.primary;}
            int p=d.f[i],b=d.f[j];++counts[{p,b}];
            ++a[0];a[1]+=b-1;a[2]+=max(b-1,0);
            a[3]+=(b==p||start(j));
        }
        for(int p:x.letters)for(int b:x.letters){
            auto id=std::make_pair(p,b);assert(h[id].eval(v)==counts[id]);
        }
        for(int k=0;k<5;k++){
            assert(answer[k]->eval(v)==a[k]&&answer[k]->envelope()>=a[k]);values[k].push_back(a[k]);
        }
        if(!a[3]&&!a[4]&&d.period==c.n&&c.n>=4){
            ++feasible;auto z=d.scalar(c.primary);assert(z&&Z(z->size())==c.n+a[1]);
        }
        full+=d.period==c.n;
    }
    for(int k=0;k<5;k++){
        auto &a=values[k];std::set<int> support;
        for(unsigned j=0;j<t.size();j++)for(unsigned i=0;i<a.size();i++)if(a[i]!=a[i^(1<<j)]){support.insert(j);break;}
        assert(support==answer[k]->vars());
    }
}
int main(){
    auto run=[](const Column& c){for(bool same:{false,true})for(bool strict:{false,true})trial(c,same,strict);};
    for(int k:{2,3})for(int n=1,q=k;n<=(k==2?8:6);n++,q*=k)for(int i=0;i<q;i++){
        Bytes l;
        for(int j=0,t=i;j<n;j++,t/=k)l.push_back((t%k)*255/(k-1));
        auto c=diag::from(l,0);
        for(int p=0;p<n;p++){c.primary=p;run(c);}
    }
    std::mt19937 rng(20261212);
    for(int t=0;t<2500;t++){
        int n=7+rng()%18,k=2+rng()%6;
        Bytes l;
        for(int j=0;j<n;j++)l.push_back(Byte(rng()%k));
        run(diag::from(l,rng()%n));
    }
    cout<<"checked "<<checks<<" completions "<<worlds<<" single cycles "<<full<<" finished safe lengths "<<feasible<<"\n";
}
