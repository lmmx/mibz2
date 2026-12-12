#include "room.hpp"
using namespace room;
struct Counter{
    wide count=0,mono=0,common=0,delta=0,compact=0,first=0,uniform=0,sing=0;
    wide fit[9]{},other[17]{},mono_miss=0;
    void see(const Line&line,u k){
        if(!k)return;
        u w[16],n[16],f[4]{},h[4][16]{},z[4]{};
        u bound=0;
        for(u j=0;j<k;j++){
            n[j]=1+((line.word[j]>>20)&3);
            w[j]=line.read(j,line.word[j]);
            f[n[j]]++;
            u shift=8*(3-n[j]);
            u v=w[j]>>shift;
            auto d=n[j];
            if(!z[d]||h[d][z[d]-1]!=v)h[d][z[d]++]=v;
            bound+=8*d;
        }
        u mx=*std::max_element(f+1,f+4);
        u firstbyte=0,range=0,dis=0,lo=~0u,hi=0;
        for(u d=1;d<=3;d++){
            for(u j=0;j<z[d];j++){
                auto v=h[d][j]<<(8*(3-d));
                lo=std::min(lo,v+((1u<<(8*(3-d)))-1));
                hi=std::max(hi,v);
            }
            dis+=z[d];
        }
        if(lo<hi)range=hi-lo;
        firstbyte=(lo>>16)==(hi>>16);
        count++;mono+=!range;common+=dis==1;delta+=range<256;compact+=range<65536;first+=firstbyte;
        uniform+=mx==k;sing+=mx+1>=k;
        // first 2+2 bits tag & cardinality tier, 4 bits exact k if not full.
        // Baseline: 4-bit length pair each, grouped equal lengths if desired.
        u t=4+(k==16?0:4)+8;
        u grouped=bound;
        for(u d=1;d<=3;d++)if(z[d]){
            u width=std::bit_width(h[d][z[d]-1]-h[d][0]);
            u direct=(f[d]-1)*8*d;
            u reduced=std::min(5+width*(f[d]-1),(f[d]-1)+(z[d]-1)*8*d);
            grouped-=direct;grouped+=std::min(direct,reduced);
        }
        u need=t+std::min(bound,grouped+6);
        if(!range)need=std::min(need,t+8*(f[3]?3:f[2]?2:1));
        if(!range&&mx==k)need=std::min(need,4u+24u);
        for(u v=0;v<=8;v++)fit[v]+=need<=512-(30-v)*k;
        if(need>512-30*k){other[dis]++;mono_miss+=!range;}
    }
    void print(u k){
        std::cout<<k;
        for(auto x:{count,mono,common,delta,compact,first,uniform,sing,mono_miss})std::cout<<'\t'<<x;
        for(auto x:fit)std::cout<<'\t'<<count-x;
        for(u j=1;j<=16;j++)std::cout<<'\t'<<other[j];
        std::cout<<'\n';
    }
};
int main(int argc,char**argv){
    assert(argc==2);std::ifstream f(argv[1],std::ios::binary);
    Counter s[17]{};
    for(u i=0;i<431;i++){
        u h[4];f.read((char*)h,sizeof(h));assert(f&&h[0]==i);
        auto n=h[1],x=h[2];V<Line> lines((n+15)/16);
        f.read((char*)lines.data(),64*lines.size());assert(f);
        Bytes k(lines.size(),0),seen(n,0);u left=n;
        while(left){
            assert(x<n&&!seen[x]);seen[x]=1;k[x>>4]++;
            u v=lines[x>>4].word[x&15],d=1+((v>>20)&3);
            assert(d<=3&&d<=left);left-=d;x=v&address;
        }
        assert(x==h[2]);
        for(u j=0;j<lines.size();j++){
            for(u a=0;a<k[j];a++)assert(seen[16*j+a]);
            s[k[j]].see(lines[j],k[j]);
        }
    }
    assert(f.peek()==EOF);
    std::cout<<"k\tactive\tmono\tcommon\tdelta\tcompact\tfirst\tunif\tsingle\tmixedmono";
    for(u i=0;i<=8;i++)std::cout<<"\tmiss"<<i;
    for(u i=1;i<=16;i++)std::cout<<"\tz"<<i;
    std::cout<<'\n';for(u i=1;i<=16;i++)s[i].print(i);
}
