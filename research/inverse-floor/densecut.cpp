#include "intervals.hpp"
#include <numeric>
using namespace residence;
struct Audit{
    V<u> p[4],when;Chain c;Intervals h;
    void one(u i,const Block&z,const Lap&l,std::ofstream&out){
        auto n=z.n;
        when.resize(n);
        for(u x=0;x<n;x++)when[l.when[x]]=x;
        assert(when[0]==z.p);
        for(u mode=0;mode<3;mode++){
            c={};c.alloc(n*4);
            for(u y=0;y<n;y++){
                u j=mode==0?y:mode==1?(y?n-y:0):n-y-1;
                u x=when[j];
                assert(l.psi[x]==when[(j+1)%n]);
                c.see(x>>4,true);
            }
            if(!mode){
                out.write((const char*)&n,4);
                out.write((const char*)c.rows.data(),c.rows.size()*4);assert(out);
            }
            h.build(c);
            u caps[]={512,576,4096,4672};
            std::cout<<i<<'\t'<<mode<<'\t'<<n<<'\t'<<c.lines;
            for(u k=0;k<4;k++){
                h.best(c,caps[k],p[k]);
                if(k)for(u t=1;t<=n;t++)assert(p[k][t]-p[k][t-1]<=p[k-1][t]-p[k-1][t-1]);
                std::cout<<'\t'<<p[k].back();
            }
            for(u k=0;k<4;k++){
                u dead=0;
                for(u j=1;j<=n;j++)if(p[k][j]!=p[k][j-1]){
                    u t=h.next[j];
                    if(!t||p[k][t]!=p[k][t-1])dead++;
                }
                std::cout<<'\t'<<dead;
            }
            std::cout<<'\n';
        }
    }
};
int main(int argc,char**argv){
    assert(argc==3);Audit z;
    std::ofstream out(argv[2],std::ios::binary);
    std::cout<<"i\tmode\tn\tlines\ta\ta2\tb\tb2\tx\tx2\ty\ty2\n";
    each(argv[1],[&](u i,const Block&b,const Lap&l,const Bytes&){z.one(i,b,l,out);});
}
