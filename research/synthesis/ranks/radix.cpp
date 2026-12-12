#include "radix.hpp"
using namespace ordercode;
long long trials=0,sites=0,runs=0,steps=0;
int maximum=0;
void same(const Column& c,const Column& v){
    assert(v.n==c.n&&v.primary==c.primary&&v.runs.size()==c.runs.size());
    for(int j=0;j<int(c.runs.size());j++){
        auto y=c.runs[j],z=v.runs[j];
        assert(y.len==z.len&&y.source==z.source&&y.dest==z.dest&&y.symbol==z.symbol);
    }
}
Bytes verify(const vector<int>& d,const Layout& a,const Column& c){
    int n=c.n,m=d.size();
    Dense y(c);assert(y.period==c.n);
    vector<int> lf(n);
    for(int j=0;j<n;j++)lf[y.psi[j]]=j;
    vector<int> start(a.base+1);
    for(auto x:a.jobs)start[x.tag+1]+=x.k;
    std::partial_sum(start.begin(),start.end(),start.begin());
    for(auto x:a.jobs)for(int j=0;j<x.k;j++){
        int u=x.at+j;
        for(int t=0;t<1+2*a.depth;t++)u=lf[u];
        assert(u==start[x.tag]+j);
    }
    for(int k=1;k<=m;k++)for(int t=0;t<k;t++){
        for(int side:{0,1}){
            int y=a.loc[side][k]+t;
            for(int u=0;u<1+2*a.depth;u++)y=lf[y];
            if(!side){
                int x=d[m-k];
                assert(y==(x==t?a.loc[1][k]+t:a.loc[0][k-1]+t-(t>x)));
            }else if(k==m)assert(y==a.loc[0][m]+(t+1)%m);
            else assert(y==a.loc[1][k+1]+t+(t>=d[m-1-k]));
        }
    }
    auto b=*y.scalar(c.primary);
    assert(int(b.size())==c.n&&a.recover(b)==decode(d));
    return b;
}
void check(const vector<int>& d,bool full){
    Layout a(d);Lift v(a);auto c=v.render();
    same(c,Lift(a).render(true));
    ++trials;sites+=c.n;runs+=c.runs.size();steps+=v.r.work;
    maximum=std::max(maximum,int(c.runs.size())/a.m);
    if(full)verify(d,a,c);
}
int main(int argc,char**argv){
    if(argc>1){
        if(argc<3)return 2;
        int m=std::stoi(argv[2]);
        if(m<1||m>4096)return 2;
        std::mt19937 deck(88);
        vector<int> d;
        for(int k=m;k>0;k--)d.push_back(deck()%k);
        Layout a(d);Lift v(a);auto c=v.render();
        if(m<=500)same(c,Lift(a).render(true));
        std::cout<<m<<','<<a.n<<','<<a.jobs.size()<<','<<a.depth<<','<<c.n<<','<<c.runs.size()<<','<<c.primary<<','<<v.r.groups<<','<<v.r.streams<<','<<v.r.work;
        if(std::string(argv[1])=="dry"){std::cout<<",0\n";return 0;}
        auto b=verify(d,a,c);
        std::cout<<','<<std::hex<<crc(b)<<"\n";
        if(argc==3){
            std::ofstream f(argv[1],std::ios::binary);
            f.write(reinterpret_cast<const char*>(b.data()),b.size());
            return !f;
        }
        auto q=read(argv[1]);same(c,q);assert(q.crc==crc(b));
        std::cerr<<"bzip2 exact run column and mark\n";return 0;
    }
    for(int k=1;k<=8;k++){
        vector<int> p(k);std::iota(p.begin(),p.end(),0);
        do{check(encode_order(p),true);}while(std::next_permutation(p.begin(),p.end()));
    }
    std::mt19937 r(341);
    for(int i=0;i<1000;i++){
        vector<int> d;
        for(int k=2+r()%220;k>0;k--)d.push_back(r()%k);
        check(d,i<100);
    }
    std::cout<<trials<<" columns, "<<trials-900<<" dense comparisons, "<<sites<<" sites, "<<runs<<" runs, "<<steps<<" before coalescing, peak floor(r/m) "<<maximum<<"\n";
}
