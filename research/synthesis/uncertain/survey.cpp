#include "../tally/inventory.hpp"
using namespace tally;
using std::cout;
int main(int argc,char** argv){
    if(argc<2)return 1;
    int n=argc>2?atoi(argv[2]):431;
    cout<<"block,k,total,absolute,tied,zero,diff,both,same_all,ambig_all,same_cand,cand_tied,nonzero,fixedhits,at0,width0,width1,width2,wmax\n";
    for(int i=0;i<n;i++){
        auto col=diag::read(stem(argv[1],i));
        for(int k:{2,8,32,128,512,2048}){
            Inv data(col,k);const Cuts& c=data.c;
            tally::Reader<Inv> d(data,true);
            Price m=0,ax=0,eq=0,ze=0,diff=0,both=0,all=0,xall=0,cand=0,slide=0,height=0,fixed=0,z=0,wid[4]{};
            for(int a:d.letters){
                auto u=d.power(a,4,0,false);Range t=u;
                bool stable=true,same=true;
                for(int b:d.letters){
                    auto v=d.power(a,4,c[b+1],false);++m;
                    int g=v.l-u.l,h=v.h-u.h;
                    bool full=u.l==u.h&&v.l==v.h;
                    same&=g==h;stable&=full;
                    ax+=full;eq+=!full&&g==h;ze+=!full&&g==h&&g==0;
                    diff+=g!=h;
                    both+=u.l!=u.h&&v.l!=v.h;
                    height+=full&&g>0;fixed+=full?g:0;
                    z+=full&&b==0&&g>0;
                    if(!full&&g==h) {
                        int q=u.h-u.l;
                        ++wid[q==1?0:q<=16?1:2];wid[3]=std::max<Price>(wid[3],q);
                    }
                    u=v;
                }
                all+=stable;xall+=!stable&&same;
                cand+=u.l==u.h&&t.l==t.h;
                slide+=u.l!=u.h&&u.l-t.l==u.h-t.h;
            }
            cout<<i<<","<<k<<","<<m<<","<<ax<<","<<eq<<","<<ze<<","<<diff<<","<<both<<","<<all<<","<<xall<<","<<cand<<","<<slide<<","<<height<<","<<fixed<<","<<z;
            for(auto v:wid)cout<<","<<v;
            cout<<"\n";
        }
    }
}
