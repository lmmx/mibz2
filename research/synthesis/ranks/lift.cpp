#include "lift.hpp"
using namespace ordercode;
long long tests=0,sites=0,records=0;
void test_map(const vector<int>& d,const Script& s){
    auto f=s.materialize();int m=d.size();
    for(int k=1;k<=m;k++){
        int h=d[m-k];
        for(int j=0;j<k;j++){
            int v=j==h?B(k)+j:A(k-1)+j-(j>h);
            assert(f[A(k)+j]==v);
            int r=k==m?A(k)+(j+1)%m:B(k+1)+j+(j>=d[m-k-1]);
            assert(f[B(k)+j]==r);
        }
    }
    int x=A(m);
    for(int j=0;j<s.n;j++){assert(!j||x!=A(m));x=f[x];}
    assert(x==A(m));
}
Bytes verify(const vector<int>& d,const Script& s,const Column& c){
    auto f=s.materialize();
    Dense y(c);assert(y.period==c.n);
    // The forward dynamics at C0 follows the inverse macro
    // permutation. Its next first-return word is 0 (12)^i.
    for(int i=0;i<int(s.d.size());i++){
        auto t=s.d[i];
        for(int j=0;j<t.w;j++){
            int end=t.target+j,v=end;
            for(int k=0;k<2*i+3;k++){
                assert(y.f[v]==(k==0?0:k%2?1:2));
                v=y.psi[v];
                if(k<2*i+2)assert(v>=s.n);
            }
            assert(v<s.n&&f[v]==end);
        }
    }
    auto b=*y.scalar(c.primary);
    assert(int(b.size())==c.n);
    assert(recover(b,s,d.size())==decode(d));
    return b;
}
void check(const vector<int>& d,bool full){
    int m=d.size();Script s;s.inverse_pair(d);
    test_map(d,s);
    auto c=s.render(A(m));
    ++tests;sites+=c.n;records+=c.runs.size();
    assert(c.runs.size()<=2*s.d.size()+2);
    if(full)verify(d,s,c);
}
int main(int argc,char**argv){
    if(argc>1){
        if(argc<3)return 2;
        int m=std::stoi(argv[2]);
        if(m<1||m>4096)return 2;
        std::mt19937 deck(88);
        vector<int> d;
        for(int k=m;k>0;k--)d.push_back(deck()%k);
        Script s;s.inverse_pair(d);
        auto c=s.render(A(m));
        auto b=verify(d,s,c);
        std::cout<<m<<','<<s.n<<','<<s.d.size()<<','<<c.n<<','<<c.runs.size()<<','<<c.primary<<','<<std::hex<<crc(b)<<"\n";
        if(argc==3){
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
    for(int k=1;k<=8;k++){
        vector<int> p(k);std::iota(p.begin(),p.end(),0);
        do{check(encode_order(p),true);}while(std::next_permutation(p.begin(),p.end()));
    }
    std::mt19937 r(341);
    for(int i=0;i<3000;i++){
        vector<int> d;
        for(int k=2+r()%64;k>0;k--)d.push_back(r()%k);
        check(d,i<500);
    }
    std::cout<<tests<<" full macro actions, "<<tests-2500<<" also compared in ternary lift; "<<sites<<" ternary sites described by "<<records<<" runs\n";
}
