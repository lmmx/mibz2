#include "single.hpp"
#include <map>
using namespace markers;
std::map<std::pair<int,int>,std::tuple<int,int,Cuts>> records;
long long instances=0,n=0,runs=0,positions=0,work=0;
Column build(const vector<int>& d,int b,bool log){
    int m=d.size();Physical a(m,b);Route r(a);r.compile(d);
    Orders o(r);Fixed x(r);auto c=single(x,o);
    int j=0;
    if(m<500){
        // Independent small oracle for the three packet orders.
        auto tx=decode(o.x),py=decode(o.y),pz=decode(o.z);
        for(auto cell:a.order)if(!cell.side){
            int k=cell.k,l=a.width(k)-a.width(k-1);
            vector<int> rev(r.second.begin()+j,r.second.begin()+j+l);
            auto t=decode(rev);
            for(int u=0;u<l;u++){
                int time=(a.q-k)*a.b+t[u];
                assert(tx[time]==j+u&&py[m-1-(j+u)]==time&&pz[j+u]==m-1-(j+u));
            }
            j+=l;
        }
        assert(j==m);
    }
    auto v=records.emplace(std::make_pair(m,b),std::make_tuple(c.n,c.primary,counts(c)));
    assert(v.second||v.first->second==std::make_tuple(c.n,c.primary,counts(c)));
    ++instances;n+=c.n;runs+=c.runs.size();positions+=m;work+=o.work;
    if(log)std::cout<<m<<','<<b<<','<<a.q<<','<<a.n<<','<<r.jobs.size()<<','<<x.duration()<<','<<o.work<<','<<c.n<<','<<c.runs.size()<<','<<c.primary<<','<<c.n-m<<','<<m<<',';
    return c;
}
Bytes verify(const vector<int>& d,int b,const Column& c){
    int m=d.size();Dense y(c);
    assert(y.period==c.n);
    auto check=project(c,counts(c));
    assert(check.output==c.n-m&&!check.unfinished&&int(check.edits.size())==m);
    assert(check.stats.arcs==1&&check.stats.pairs==3*m&&check.stats.hits==m);
    for(int j=0;j<m;j++){
        int x=c.primary+j;
        assert(y.f[x]==2);
        for(int step=1;step<=4;step++){
            x=y.psi[x];assert(y.f[x]==17&&x==c.n-step*m+j);
        }
        assert(y.psi[x]==j&&y.f[j]==0);
        auto e=check.edits[j];assert(e.row==j&&e.value==17&&!e.copies);
    }
    auto raw=y.scalar(c.primary);
    assert(raw&&int(raw->size())==c.n-m);
    vector<int> offsets;
    for(int i=0;i<int(raw->size());i++)if((*raw)[i]==2){
        for(int l=1;l<=4;l++)assert(i+l<int(raw->size())&&(*raw)[i+l]==17);
        offsets.push_back(i+5);
    }
    auto p=one_per_lane(m,b,offsets);assert(p==decode(d));
    int k=0,l=0,t=c.primary;
    for(int i=0;i<c.n;i++){
        if(t<m){assert(t==(m-k)%m&&offsets[k]==l);++k;}else ++l;
        t=y.psi[t];
    }
    assert(k==m&&l==c.n-m&&t==c.primary);
    return std::move(*raw);
}
void test(const vector<int>& d,int b){auto c=build(d,b,false);verify(d,b,c);}
int main(int argc,char** argv){
    if(argc>1){
        if(argc<6)return 2;
        int m=std::stoi(argv[2]),b=std::stoi(argv[3]);
        if(m<1||m>2048||b<1||b>32||Physical(m,b).d+3+2*b>64)return 2;
        std::mt19937 g(std::stoi(argv[5]));vector<int> d;
        for(int k=m;k;k--)d.push_back(g()%k);
        auto c=build(d,b,true);auto bytes=verify(d,b,c);
        std::cout<<std::hex<<crc(bytes)<<"\n";
        if(std::string(argv[4])=="write"){
            std::ofstream f(argv[1],std::ios::binary);
            f.write(reinterpret_cast<const char*>(bytes.data()),bytes.size());
            return !f;
        }
        auto u=read(argv[1]);
        assert(u.n==c.n&&u.primary==c.primary&&u.runs.size()==c.runs.size()&&u.crc==crc(bytes));
        for(int j=0;j<int(u.runs.size());j++){
            auto a=c.runs[j],b=u.runs[j];
            assert(a.source==b.source&&a.dest==b.dest&&a.len==b.len&&a.symbol==b.symbol);
        }
        std::cerr<<"bzip2 exact including mark and CRC\n";return 0;
    }
    for(int k=1;k<=7;k++){
        vector<int> p(k);std::iota(p.begin(),p.end(),0);
        do{
            auto d=encode_order(p);
            for(int b=1;b<=k;b++)test(d,b);
        }while(std::next_permutation(p.begin(),p.end()));
    }
    std::mt19937 g(8370);
    for(int i=0;i<400;i++){
        int k=1+g()%155,b=1+g()%22;
        vector<int> d;
        for(int j=k;j;j--)d.push_back(g()%j);
        test(d,b);
        if(i&1){std::fill(d.begin(),d.end(),0);}else std::iota(d.rbegin(),d.rend(),0);
        test(d,b);
    }
    std::cout<<instances<<" laps in "<<records.size()<<" classes, "<<n<<" rows, "<<runs<<" runs, "<<positions<<" offsets, "<<work<<" tree touches\n";
}
