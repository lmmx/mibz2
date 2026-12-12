#pragma once
#include "../diagonal/test.hpp"
#include <random>
namespace ordercode {
using namespace diag;
// Digit i deletes the specified lane among the m-i survivors.
inline vector<int> decode(const vector<int>& d){
    vector<int> a(d.size()),p;
    std::iota(a.begin(),a.end(),0);
    for(int k:d){p.push_back(a[k]);a.erase(a.begin()+k);}
    return p;
}
inline vector<int> encode_order(const vector<int>& p){
    vector<int> a(p.size()),d;
    std::iota(a.begin(),a.end(),0);
    for(int v:p){
        auto j=std::find(a.begin(),a.end(),v);
        assert(j!=a.end());d.push_back(j-a.begin());a.erase(j);
    }
    return d;
}
struct Cells {
    int m,n,tail;
    vector<int> start,seq,order;
    explicit Cells(int width,bool alternating):m(width),n(width*(width+1)/2),tail(1+int(alternating)),start(m+1),order(m+1){
        if(alternating){
            for(int p:{0,1})for(int k=1;k<m;k++)if((k&1)==p)seq.push_back(k);
        }else for(int k=1;k<m;k++)seq.push_back(k);
        seq.push_back(m);
        int base=0,o=0;
        for(int k:seq){start[k]=base;order[k]=o++;base+=k;}
        assert(base==n);
    }
    int letter(int k)const{return tail==1?0:((k-1)&1);}
    Column make(const vector<int>& digits,int mark)const{
        Column c;c.n=n;c.primary=start[m]+mark;int at=0;
        auto put=[&](int a,int w){
            if(!w)return;
            if(c.runs.empty()||c.runs.back().symbol!=a)c.runs.push_back({at,0,w,a});
            else c.runs.back().len+=w;
            at+=w;
        };
        for(int k:seq){
            int d=digits[m-k],a=letter(k);
            put(a,d);put(tail,1);put(a,k-d-1);
        }
        auto mass=counts(c);
        for(auto& a:c.runs){a.dest=mass[a.symbol];mass[a.symbol]+=a.len;}
        assert(at==n&&int(c.runs.size())<=3*m);return c;
    }
    // Convert a desired action on the m-cell to deletion order,
    // then to ranks. The slow rank calculation is a fixture generator.
    vector<int> digits_of(const vector<int>& action)const{
        vector<int> p(m,-1);
        for(int i=0;i<m;i++)p[m-seq[action[i]]]=i;
        return encode_order(p);
    }
    vector<int> action_of(const vector<int>& d)const{
        auto p=decode(d);vector<int> x(m);
        for(int i=0;i<m;i++)x[p[i]]=order[m-i];
        return x;
    }
};
inline vector<int> cycle(int n,std::mt19937& deck){
    vector<int> b(n),a(n);std::iota(b.begin(),b.end(),0);
    std::shuffle(b.begin(),b.end(),deck);
    for(int i=0;i<n;i++)a[b[i]]=b[(i+1)%n];
    return a;
}
}
