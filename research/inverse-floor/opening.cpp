#include <vector>
#include <iostream>
#include <fstream>
#include <cassert>
#include <algorithm>
#include <cstdint>
using u=std::uint32_t;
struct Counts{
    u sizes[431]{},visits[431]{},hit[431][431]{};
    void run(std::ifstream&prog,std::ifstream&marks){
        std::vector<std::vector<u>> need(56250);
        u blocks=0;
        for(u i=0;i<431;i++){
            u n,h[4];prog.read((char*)h,sizeof(h));marks.read((char*)&n,4);
            assert(n==h[1]&&i==h[0]);
            std::vector<uint8_t>b((n+7)/8);marks.read((char*)b.data(),b.size());assert(marks);
            std::vector<u>a(16*((n+15)/16));prog.read((char*)a.data(),4*a.size());assert(prog);
            if(n<450000)continue;
            blocks++;
            for(u j=0;j<n;j+=16){
                u k=0;
                for(u x=j;x<std::min(n,j+16);x++)k+=(b[x/8]>>(x%8))&1;
                visits[i]+=k;
                for(u p=j;p<j+k;p++){
                    u t=(a[p]&0xfffff)>>4;
                    if(!t)continue; // even line zero completely free
                    u m=0;
                    for(u l=j;l<p;l++)m+=((a[l]&0xfffff)>>4)==t;
                    sizes[i]++;
                    need[j>>4].push_back((t<<13)|(m<<9)|i);
                }
            }
            assert(visits[i]-sizes[i]<=16);
        }
        assert(blocks==233);
        for(auto&v:need){
            std::sort(v.begin(),v.end());
            u from=0;
            for(u j=0;j<v.size();j++){
                u y=v[j]>>9;
                if(y!=(v[from]>>9))from=j;
                for(u h=from;h<j;h++){
                    u i=v[h]&511,k=v[j]&511;assert(i<k);
                    hit[i][k]++;hit[k][i]++;
                }
            }
        }
        std::cout<<"i\tk\tnonzero";
        for(u i=0;i<431;i++)if(sizes[i])std::cout<<"\t"<<i;
        std::cout<<'\n';
        for(u i=0;i<431;i++)if(sizes[i]){
            std::cout<<i<<'\t'<<visits[i]<<'\t'<<sizes[i];
            for(u j=0;j<431;j++)if(sizes[j])std::cout<<"\t"<<hit[i][j];
            std::cout<<'\n';
        }
    }
};
int main(int argc,char**argv){
    static Counts c;
    assert(argc==3);
    std::ifstream prog(argv[1],std::ios::binary),marks(argv[2],std::ios::binary);
    c.run(prog,marks);assert(prog.peek()==EOF&&marks.peek()==EOF);
}
