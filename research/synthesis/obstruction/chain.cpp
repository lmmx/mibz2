#include "chain.hpp"
#include <fstream>
using namespace forced;
int main(int argc,char**argv){
    std::cout<<"alphabet,k,m,n,r,merges,mode,removed,many,most,products,literals,crc\n";
    int count=0;
    for(auto [a,k,m]:vector<std::tuple<int,int,int>>{{5,5,5},{5,5,22},{5,65,65},{5,65,786},{5,1025,1025},{13,325,325},{9,513,800},{10,730,730},{73,730,1230}}){
        Chain f(a,k,m);
        auto c=from(f.l,0);Dense d(c);auto x=d.scalar(0);assert(x);
        int tests=f.n<10000?30:3;
        for(int t=0;t<tests;t++){
            ++count;
            int mode=std::min(t,2);
            Peel p(c);assert(p.run(mode,31+t));
            auto z=p.h;
            assert(p.live==1&&z.most==m&&z.many==k&&z.alone==m+k-2&&z.moved==f.n-1);
            vector<int> dummy;assert(p.audit(c,false,dummy));
            if(t<=2)std::cout<<a<<','<<k<<','<<m<<','<<f.n<<','<<c.runs.size()<<','<<f.merges<<','<<mode<<','<<z.red<<','<<z.many<<','<<z.most<<','<<z.moved<<','<<x->size()<<','<<crc(*x)<<'\n';
        }
        if(a==73&&argc>1){
            assert(int(x->size())==f.n);
            Bytes flat;int s=0;
            for(int j=0;j<c.n;j++){flat.push_back(d.f[s]);s=d.psi[s];}
            assert(flat==*x);
            std::ofstream file(argv[1],std::ios::binary);
            for(auto b:*x)file.put(char(b));
        }
    }
    std::cerr<<count<<" tests\n";
    if(argc>2){
        Chain f(73,730,1230);auto c=read(argv[2]);
        auto v=from(f.l,0);
        assert(c.primary==0&&c.n==f.n&&c.runs.size()==v.runs.size());
        for(size_t j=0;j<c.runs.size();j++){
            auto x=c.runs[j],y=v.runs[j];
            assert(x.source==y.source&&x.dest==y.dest&&x.len==y.len&&x.symbol==y.symbol);
        }
        assert(c.crc==crc(*Dense(v).scalar(0)));
        std::cerr<<"bzip2 image identical, all "<<c.runs.size()<<" runs and CRC\n";
    }
}
