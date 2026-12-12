#include "census.hpp"
using namespace receipt;
int main(int argc,char **argv){
    if(argc!=2)return 2;
    cout<<"block,book,bits,words,width,alpha,h,mask,k,all,raw,states,keys,rank,f6,f5,over,miss,missbits";
    for(int i=0;i<5;i++)cout<<",use"<<i;
    cout<<"\n";
    visit(argv[1],cin,[&](const Header& b){
        for(int i=0;i<int(b.t.size());i++){
            auto &x=b.t[i];if(x.lut.empty())continue;
            int lens[21]{},words=0,bits=0,done[5]{};
            for(int k=0;k<b.size();k++)if(i==b.sel[k/50]){
                int d=x.lengths[b.symbol[k]];
                lens[b.symbol[k]==b.eob?0:d]++;
                bits+=d;
                words++;
            }
            Book t;
            t.build(x.lengths);
            int minH=*min_element(x.lengths.begin(),x.lengths.end()-1);
            for(int j=x.width;j>=minH;j--){
                Ceiling z(x,j);
                int miss=lens[0], mb=lens[0]*x.lengths.back();
                for(int d=j+1;d<=x.width;d++)miss+=lens[d],mb+=d*lens[d];
                cout<<b.index<<','<<i<<','<<bits<<','<<words<<','<<x.width<<','<<x.lengths.size()<<','<<j
                    <<','<<z.mask()<<','<<z.needed<<','<<z.global<<','<<z.raw()<<','<<z.t.size()
                    <<','<<z.size<<','<<z.first[7]<<','<<z.tails[6]<<','<<z.tails[5]
                    <<','<<max(z.singleton[0],z.singleton[1])<<','<<miss<<','<<mb;
                for(int k=0;k<5;k++){
                    bool take=!done[k]&&z.choose(k);
                    cout<<','<<take;
                    if(take){done[k]=j;if(k==0)assert(t.ceiling==j);}
                }
                cout<<'\n';
                if(*min_element(done,done+5)>0)break;
            }
            assert(done[0]&&done[1]);
        }
    });
}
