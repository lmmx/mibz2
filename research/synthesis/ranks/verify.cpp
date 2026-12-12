#include "cells.hpp"
using namespace ordercode;
long long tests=0,legal=0,periodic=0,binary=0;
Bytes check(const Cells& s,const vector<int>& d,int mark,int expected=-1){
    ++tests;
    auto a=s.action_of(d);
    auto c=s.make(d,mark);
    int n=c.n,m=s.m;
    vector<int> lf(n),value(n);vector<char> used(n);
    for(auto u:c.runs)for(int j=0;j<u.len;j++){
        lf[u.source+j]=u.dest+j;value[u.source+j]=u.symbol;
    }
    int matrix=0;
    for(int x=0;x<m;x++){
        int y=s.start[m]+x,k=m;
        while(true){
            assert(y>=s.start[k]&&y<s.start[k]+k&&!used[y]++);++matrix;
            int l=value[y];y=lf[y];
            if(l==s.tail)break;
            assert(l==s.letter(k));--k;
        }
        assert(y==s.start[m]+a[x]&&s.seq[a[x]]==k);
    }
    assert(matrix==n);Dense t(c);
    int x=mark,length=0,points=0;
    do{x=a[x];length+=m-s.seq[x]+1;++points;}while(x!=mark);
    assert(t.period==length&&(length==n)==(points==m));
    if(expected>=0)assert((points==m)==expected);
    if(points!=m){++periodic;return {};}
    ++legal;
    if(s.tail==1){++binary;return {};}
    Bytes result;
    vector<int> trace;
    do{
        for(int j=m;j>s.seq[a[x]];j--)result.push_back(s.letter(j));
        result.push_back(s.tail);trace.push_back(a[x]);x=a[x];
    }while(x!=mark);
    std::reverse(result.begin(),result.end());assert(int(result.size())==n);
    assert(t.scalar(c.primary)==result);
    // Read deletion times back from text. The cycle order assigns
    // them to their actual starting lanes.
    x=mark;int i=0;
    vector<int> p(m);
    for(int j=int(result.size())-1;j>=0;j--){
        ++i;if(result[j]!=s.tail)continue;
        p[i-1]=x;x=s.order[m-i+1];i=0;
    }
    assert(x==mark&&!i&&encode_order(p)==d);
    return result;
}
int main(int argc,char**argv){
    if(argc>1){
        std::mt19937 deck(7787);
        int m=1340;
        Cells s(m,true);
        auto a=cycle(m,deck);auto d=s.digits_of(a);
        auto b=check(s,d,0,1);
        auto c=s.make(d,0);
        std::cout<<"lanes "<<m<<" length "<<b.size()<<" runs "<<c.runs.size()<<" primary "<<c.primary<<" CRC "<<std::hex<<crc(b)<<"\n";
        if(argc==2){
            std::ofstream f(argv[1],std::ios::binary);
            f.write(reinterpret_cast<const char*>(b.data()),b.size());
            return !f;
        }
        auto v=read(argv[1]);
        assert(v.n==c.n&&v.primary==c.primary&&v.crc==crc(b)&&v.runs.size()==c.runs.size());
        for(int j=0;j<int(c.runs.size());j++){
            auto y=c.runs[j],z=v.runs[j];
            assert(y.len==z.len&&y.source==z.source&&y.dest==z.dest&&y.symbol==z.symbol);
        }
        std::cerr<<"bzip2 exact run column and mark\n";return 0;
    }
    for(int m=1;m<=8;m++)for(bool b:{false,true}){
        Cells s(m,b);
        vector<int> p(m);std::iota(p.begin(),p.end(),0);
        long long full=legal;
        do{check(s,encode_order(p),p[0]);}while(std::next_permutation(p.begin(),p.end()));
        long long fact=1;for(int j=2;j<m;j++)fact*=j;
        assert(legal-full==fact);
    }
    std::mt19937 deck(84);
    for(int i=0;i<4000;i++){
        int m=1+deck()%160;
        Cells s(m,i%2);
        auto a=cycle(m,deck);auto d=s.digits_of(a);assert(s.action_of(d)==a);
        check(s,d,deck()%m,1);
    }
    std::cout<<tests<<" tests, "<<legal<<" primitive, "<<binary<<" primitive binary layout, "<<periodic<<" short orbits\n";
}
