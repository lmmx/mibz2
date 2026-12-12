#include "rowline.hpp"
using namespace residence;
int main(int argc,char**argv){
    assert(argc==4);std::ifstream f(argv[1],std::ios::binary),m(argv[2],std::ios::binary);
    std::ofstream hist(argv[3]);
    std::cout<<"block\tn\tk\thash\tlines\tactive\tmono\twide\tpair\tbase\tbulk\tpoor\tpoor2\textra\tpeak\tpeak2\tdistinct\tword_changes\n";
    u table[17][17][25]{};Marked p;
    for(u i=0;i<431;i++){
        p.receive(f,m,0);u active=0,mono=0,full=0,pair=0,base=0,bulk=0,poor=0,other=0,extra=0,peak=0,peak2=0,dist=0,changes=0;
        u prior=inf;
        for(u a=0;a<p.n;a+=16){
            LineContent s;s.read(p,a);
            if(!s.k)continue;
            u k=s.k,h=s.dis,d=std::bit_width(s.hi-s.lo);
            table[k][h][d]++;active++;mono+=h==1;full+=k==16;pair+=(s.lo>>8)==(s.hi>>8);
            u count=0,explicitBits=0,deltaBits=0;
            for(u j=0;j<k;j++){
                dist+=s.w[j]!=prior;prior=s.w[j];
                explicitBits+=8*s.n[j];changes+=j&&s.w[j]!=s.w[j-1];
                if(j&&s.w[j]!=s.w[j-1]){
                    u l=std::bit_width(s.w[j]-s.w[j-1]);
                    count++;
                    deltaBits+=l+2u*std::bit_width(l)-2;
                }
            }
            u header=22*k+6;
            u A=header+std::min({24+d*(k-1),24+k-1+(h-1)*24,explicitBits});
            u B=header+std::min({24+d*(k-1),24+k-1+deltaBits,explicitBits});
            base+=A<=512;bulk+=k<=10;
            poor+=A>512;other+=B>512;extra+=std::max(512u,B)-512;
            peak=std::max(peak,A);peak2=std::max(peak2,B);
            assert(count+1==h);
        }
        std::cout<<i<<'\t'<<p.n<<'\t'<<p.k<<'\t'<<p.hash;
        for(u v:{(p.n+15)/16,active,mono,full,pair,base,bulk,poor,other,extra,peak,peak2,dist,changes})std::cout<<'\t'<<v;
        std::cout<<'\n';
    }
    assert(f.peek()==EOF&&m.peek()==EOF);
    hist<<"k\tdistinct\tbits\tcount\n";
    for(u k=1;k<=16;k++)for(u h=1;h<=k;h++)for(u d=0;d<=24;d++)if(table[k][h][d])
        hist<<k<<'\t'<<h<<'\t'<<d<<'\t'<<table[k][h][d]<<'\n';
}
