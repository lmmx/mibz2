#include "../directors/entry.hpp"
#include <iostream>
using namespace direct;
int main(int argc,char**argv){
    if(argc<2)return 2;
    constexpr int H=14;
    using M=std::array<long,H>;
    struct Case{int b,k;M count{};};
    vector<Case> tests;
    for(int b:{8,9,10,11,12,14,16})for(int k:{3,4,5,7})tests.push_back({b,k});
    std::array<long,257> hits{},touched{};
    for(int id=0;id<431;id++){
        Block x(argv[1],id);
        for(int i:x.code)if(i>=2&&i<=int(x.alpha.size()))hits[i-1]++;
        for(auto&t:tests){
            auto&c=t.count;
            x.runs([&](const Tree&v,int a,int b){
                int i=a;
                while(i<b&&x.code[i]!=v.end()){
                    int d=i,h=0,far=0,z=0;
                    while(i<std::min(d+t.k,b)&&x.code[i]!=v.end()&&x.pos[i+1]-x.pos[d]<=t.b){
                        int j=x.code[i]-1;
                        h+=j>=1;far+=j>=16-t.k;z=std::max(z,j);i++;
                    }
                    if(i==d){c[0]++;c[1]+=x.code[i]-1>=16-t.k;i++;continue;}
                    c[2]++;c[3]+=h;c[4]+=far;c[5]+=far>0;c[6]+=far>1;c[7]+=!h;
                    c[8]+=z>=16;c[9]+=z>=29;c[10]+=h>=2;c[11]+=h>=3;c[12]+=h>=4;c[13]+=h>=5;
                }
            });
        }
    }
    std::cout<<"bits,k,slow,longhigh,groups,moves,high,touch,many,zero,gt15,gt28,two,three,four,five\n";
    for(auto&t:tests){std::cout<<t.b<<','<<t.k;for(auto z:t.count)std::cout<<','<<z;std::cout<<'\n';}
    for(int i=int(hits.size());i-->0;)touched[i]=hits[i]+(i<256?touched[i+1]:0);
    for(int i:{1,2,4,8,10,12,13,14,16,24,29,32,48,64,80,96})std::cerr<<i<<' '<<touched[i]<<'\n';
}
