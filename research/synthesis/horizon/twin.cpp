#include "stable.hpp"
using namespace stable;
using namespace diag;
int main(int argc,char** argv){
    int p=500000,a=600000;
    for(int b:{299969,299977}){
        string base=string(argv[1])+"/rot"+to_string(b);
        Bytes l(a,1);l.resize(a+b,0);
        auto c=from(l,p);Dense d(c);
        assert(d.period==a+b);
        auto plain=d.scalar(p).value();
        assert(int(plain.size())==c.n);
        if(argc==2){
            ofstream s(base,ios::binary);
            s.write((char*)plain.data(),plain.size());
        }else{
            auto coded=file(base+".bz2");
            Reader h{coded,80};auto z=unpack(h);
            assert(z.n==c.n&&z.primary==p&&z.runs.size()==2&&z.crc==crc(plain));
            assert(z.runs[0].symbol==1&&z.runs[0].len==a);
            assert(z.runs[1].symbol==0&&z.runs[1].len==b);
            assert(file(base+".check")==plain);
        }
        for(int k:{850000,a+b}){
            Front x;x.p=p;x.cap=900000;x.a0=0;
            x.append(1,p);x.append(1,1);x.append(1,a-1-p);x.append(0,k-a);
            Cert q(x);auto s=q.suffix();
            assert(q.f[1]==3&&q.b[2]==0&&q.y[1].l<=b+p&&q.y[1].h>=b+p);
            assert(equal(s.begin(),s.end(),plain.rbegin()));
            cout<<"p="<<p<<" b="<<b<<" k="<<k<<" exact="<<p+b<<" mark interval="<<q.y[1].l<<".."<<q.y[1].h;
            cout<<" raw="<<s.size()<<" safe="<<safe(s)<<" reverse ";
            for(int j=0;j<min(32,int(s.size()));j++)cout<<s[j];
            cout<<'\n';
        }
    }
}
