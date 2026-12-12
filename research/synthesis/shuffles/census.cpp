#include "../diagonal/test.hpp"
#include <iostream>
using namespace diag;
struct Sum {
    long count,runs,thin,within,from,into,unit,unitwithin,wide;
};
int main(int argc,char**argv){
    assert(argc>=2);
    Sum sum[262]{};
    for(int i=0;i<431;++i){
        auto c=read(stem(argv[1],i));
        if(c.n<450000)continue;
        Bytes f(c.n),kind(c.n);
        for(auto x:c.runs) {
            std::fill_n(f.begin()+x.dest,x.len,Byte(x.symbol));
            std::fill_n(kind.begin()+x.dest,x.len,Byte(x.len<=16?1+(x.len==1):0));
        }
        for(auto x:c.runs) {
            int a=x.symbol;
            int k=('0'<=a && a<='9')?256:('a'<=a && a<='f')?257:
                  ('g'<=a && a<='z')?258:('A'<=a && a<='Z')?259:(a>=128)?260:261;
            for(int m:{a,k}){
                auto& h=sum[m];
                h.count+=x.len;++h.runs;
                if(x.len>16) {h.wide+=x.len;continue;}
                h.thin+=x.len;h.unit+=x.len==1;
                for(int p=0;p<x.len;++p){
                    int y=x.source+p;
                    h.within+=kind[y]>0;
                    h.unitwithin+=x.len==1 && kind[y]==2;
                    h.from+=kind[y]>0 && f[y]>='0' && f[y]<='9';
                    h.into+=kind[y]>0 && f[y]>='a' && f[y]<='f';
                }
            }
        }
    }
    std::cout<<"i n runs thin stay digit hex unit oneafter wide\n";
    for(int i=0;i<262;++i) {
        auto h=sum[i];
        if(h.thin<200000 && i<256) continue;
        std::cout<<i<<' '<<h.count<<' '<<h.runs<<' '<<h.thin<<' '<<h.within<<' '
                 <<h.from<<' '<<h.into<<' '<<h.unit<<' '<<h.unitwithin<<' '<<h.wide<<'\n';
    }
}
