#include "fixed.hpp"
#include <map>
using namespace markers;
using Sizes=std::tuple<int,int,Cuts>;
std::map<std::pair<int,int>,Sizes> records;
long long tests=0,valid=0,edits=0,sites=0,total=0;
void same(const Column& x,const Column& y){
    assert(x.n==y.n&&x.primary==y.primary&&x.runs.size()==y.runs.size());
    for(int j=0;j<int(x.runs.size());j++){
        auto a=x.runs[j],b=y.runs[j];
        assert(a.source==b.source&&a.symbol==b.symbol&&a.len==b.len&&a.dest==b.dest);
    }
}
Bytes verify(const vector<int>& d,const Column& c,int k){
    int m=d.size();
    auto y=counts(c);
    auto z=records.emplace(std::make_pair(m,k),Sizes(c.n,c.primary,y));
    assert(z.second||z.first->second==Sizes(c.n,c.primary,y));
    auto v=project(c,y);++tests;
    assert(!v.unfinished&&int(v.edits.size())==2*m&&v.output==c.n-2*m);
    for(int i=0;i<2*m;i++){
        auto e=v.edits[i];assert(e.value==11&&e.row==i&&!e.copies);
    }
    auto t=Dense(c);
    assert(t.period==c.n);
    auto u=t.scalar(c.primary);assert(u&&int(u->size())==v.output);
    vector<int> offsets;
    for(int j=0;j<int(u->size());j++)if((*u)[j]==6){
        for(int t=1;t<=4;t++)assert(j+t<int(u->size())&&(*u)[j+t]==11);
        offsets.push_back(j+5);
    }
    auto p=from_offsets(m,k,offsets);assert(p==decode(d));
    // Compute the very same coordinates by taking cumulative
    // emitted lengths at the count rows in the true marked lap.
    int j=c.primary,h=0,l=0;
    for(int i=0;i<c.n;i++){
        if(j<2*m)assert(offsets[h++]==l);else ++l;
        j=t.psi[j];
    }
    assert(h==2*m&&l==v.output);edits+=h;
    return std::move(*u);
}
Column make(const vector<int>& d,int k,bool log=false){
    int m=d.size();Physical a(m,k);Route r(a);r.compile(d);
    Fixed x(r);auto g=x.make();
    auto c=diagonal(g,m);
    ++valid;sites+=c.n;total+=c.runs.size();
    if(log)std::cout<<m<<','<<k<<','<<a.q<<','<<a.n<<','<<r.jobs.size()<<','<<r.w.bins<<','<<r.w.cross<<','<<x.v.size()<<','<<x.steps<<','<<x.duration()<<','<<c.n<<','<<c.runs.size()<<','<<c.primary<<','<<c.n-2*m<<','<<2*m<<',';
    return c;
}
int main(int argc,char**argv){
    if(argc>1){
        if(argc<4)return 2;
        int m=std::stoi(argv[2]),b=std::stoi(argv[3]);
        if(m<1||m>2048||b<1||b>32)return 2;
        if(Physical(m,b).d+3+2*b>64)return 2;
        if(argc<5&&std::string(argv[1])!="dry")return 2;
        std::mt19937 deck(argc>5?std::atoi(argv[5]):712);
        vector<int> d;
        for(int k=m;k;k--)d.push_back(deck()%k);
        auto c=make(d,b,true);
        if(std::string(argv[1])=="dry"){std::cout<<"0\n";return 0;}
        auto y=verify(d,c,b);std::cout<<std::hex<<crc(y)<<"\n";
        if(std::string(argv[4])=="write"){
            std::ofstream g(argv[1],std::ios::binary);
            g.write(reinterpret_cast<const char*>(y.data()),y.size());return !g;
        }
        auto v=read(argv[1]);same(v,c);assert(v.crc==crc(y));
        std::cerr<<"exact bzip2 column and deleted counts\n";return 0;
    }
    for(int k=1;k<=7;k++){
        vector<int> p(k);std::iota(p.begin(),p.end(),0);
        do{
            auto d=encode_order(p);
            for(int b=1;b<=k;b++)verify(d,make(d,b),b);
        }while(std::next_permutation(p.begin(),p.end()));
    }
    std::mt19937 deck(34);
    for(int i=0;i<560;i++){
        int m=1+deck()%130,b=1+deck()%17;
        vector<int> d;
        for(int k=m;k>0;k--)d.push_back(deck()%k);
        verify(d,make(d,b),b);
        for(int& x:d)x=0;
        verify(d,make(d,b),b);
    }
    std::cout<<valid<<" layouts, "<<tests<<" exact permutations from "<<edits<<" edit offsets across "<<records.size()<<" fixed histograms, "<<total<<" runs, "<<sites<<" sites\n";
}
