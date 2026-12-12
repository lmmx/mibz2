#include "tolls.hpp"
using namespace residence;
constexpr u caps[]{512,576,4096,4672};
int main(int argc,char**argv){
    assert(argc==3);Picks plan[2];
    std::ifstream f(argv[1],std::ios::binary);assert(f);
    std::ofstream allocation(argv[2]);
    std::cout<<"i\tcap\tmiss";
    for(u d=1;d<=8;d++)std::cout<<"\td"<<d;
    for(u d=1;d<=8;d++)std::cout<<"\tw"<<d;
    std::cout<<'\n';
    for(u i=0;i<431;i++){
        u n;f.read((char*)&n,4);assert(f);
        Chain c;c.alloc(n*4);c.rows.resize(n);c.n=n;
        f.read((char*)c.rows.data(),n*4);assert(f);
        Intervals h;h.build(c);V<u> p[4];Scores best[4]{},width[4]{};
        for(u k=0;k<4;k++)h.best(c,caps[k],p[k]);
        plan[0].add(c,p[0],p[2],8,24);plan[1].add(c,p[1],p[3],6,14);
        if(c.lines>caps[0])for(u w:{1024,1536,2048,3072,4096,6144,8192,12288,16384,24576,32768,49152,65536,98304,131072,196608}){
            u toll=0;auto scores=tokens(c,h.previous,w,0,toll);
            for(u k=0;k<4;k++){
                u price=toll*caps[k];
                for(u j=0;j<8;j++){
                    u v=std::max(price,scores[j])-price;
                    if(v>best[k][j]){best[k][j]=v;width[k][j]=w;}
                }
            }
        }
        for(u k=0;k<4;k++){
            std::cout<<i<<'\t'<<caps[k]<<'\t'<<p[k].back();
            for(u j=0;j<8;j++){
                assert(best[k][j]<=p[k].back()*(j+1));
                std::cout<<'\t'<<best[k][j];
            }
            for(auto w:width[k])std::cout<<'\t'<<w;
            std::cout<<'\n';
        }
        if(i%50==0)std::cerr<<"through "<<i<<"\n";
    }
    assert(f.peek()==EOF);allocation<<"model\tn\tinner\touter\tcount\n";
    for(u m=0;m<2;m++)for(u z=1;z<=16;z++)for(u a=0;a<=z;a++)for(u b=0;b<=1;b++){
        auto q=plan[m].count[z][a][b];
        if(q)allocation<<m<<'\t'<<z<<'\t'<<a<<'\t'<<b<<'\t'<<q<<'\n';
    }
}
