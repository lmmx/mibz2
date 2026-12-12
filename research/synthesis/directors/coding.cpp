#include "entry.hpp"
using namespace direct;
using std::cout;
int main(int argc,char** argv){
    if(argc!=2)return 1;
    unsigned W=10,seen=0;
    Report f;
    Table<10,3,WHOLE> t;
    int maxr[4][3]{},freq[4][3][256]{};
    for(int i=0;i<431;i++){
        Block b(argv[1],i);
        for(auto& tab:b.trees){
            if(*std::max_element(tab.lengths.begin(),tab.lengths.end())>int(Max))continue;
            t.build<false>(tab,f);
            for(unsigned j=0;j<(1u<<W);j++){
                auto r=t.root[j],n=r>>30;Group a;
                for(unsigned k=0;k<n;k++)a.add((r>>(6+8*k))&255,0);
                ++seen;
                for(unsigned k=0;k<a.h;k++){
                    int z=rank(a.ends[k+1]);
                    maxr[a.h][k]=std::max(maxr[a.h][k],z);
                    ++freq[a.h][k][z];
                }
            }
        }
    }
    cout<<"entries "<<seen<<"\n";
    for(int h=1;h<=3;h++)for(int k=0;k<h;k++) {
        cout<<h<<" "<<k<<" "<<maxr[h][k];
        for(int j:{128,64,32,16,8})cout<<" "<<std::accumulate(freq[h][k]+j,freq[h][k]+256,0);
        cout<<"\n";
    }
}
