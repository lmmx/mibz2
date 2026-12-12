#include "payload.hpp"
#include <array>
using namespace payload;
constexpr u height=56250;
constexpr u word_mask=(1u<<20)-1;
struct Need{
    V<u> fixed,variable;
    u jobs=0,observed=0;
    void add(const V<u>&actual,const V<u>&grant){
        assert(!actual.empty());
        jobs++;observed+=actual.size();
        std::array<u,16> a{},g{};
        for(u i=0;i<actual.size();i++){
            assert(actual[i]<900000);
            fixed.push_back((i<<20)|actual[i]);
            a[i]=actual[i]>>4;g[i]=grant[i]>>4;
        }
        // Insertion sort the two short multisets independently.
        for(auto*v:{&a,&g}){
            for(u j=1;j<actual.size();j++){
                auto x=(*v)[j];auto p=j;
                while(p&&(*v)[p-1]>x){(*v)[p]=(*v)[p-1];p--;}
                (*v)[p]=x;
            }
        }
        assert(a==g);
        u same=0;
        for(u j=0;j<actual.size();j++){
            same=j&&a[j]==a[j-1]?same+1:0;
            variable.push_back((a[j]<<4)|same);
        }
    }
    void finish(u i){
        for(auto*v:{&fixed,&variable}){
            std::sort(v->begin(),v->end());
            v->erase(std::unique(v->begin(),v->end()),v->end());
        }
        std::array<u,16> count{};
        for(u v:fixed)count[v>>20]++;
        assert(variable.size()<=fixed.size()&&fixed.size()<=observed);
        std::cout<<i<<'\t'<<jobs<<'\t'<<observed<<'\t'<<variable.size()<<'\t'<<fixed.size();
        for(u n:count)std::cout<<'\t'<<n;
        std::cout<<'\n';
    }
};
struct Meter{
    std::ifstream grant,program;
    V<Need> req;
    V<u> actual,from,psi;
    Bytes mask;
    wide active=0,steps=0;
    u starts=0,inactive=0;
    Meter():req(height){}
    void run(u i,const Block&z){
        u n,h[4];grant.read((char*)&n,4);program.read((char*)h,sizeof(h));
        assert(n==z.n&&n&&h[0]==i&&n==h[1]&&z.crc==h[3]);
        mask.resize((n+7)/8);
        grant.read((char*)mask.data(),mask.size());assert(grant);
        auto keep=[&](u x){return (mask[x/8]>>(x%8))&1;};
        assert(keep(z.p));
        std::array<u,256> freq{};psi.resize(n);
        for(auto a:z.l)freq[a]++;
        std::exclusive_scan(freq.begin(),freq.end(),freq.begin(),0u);
        for(u j=0;j<n;j++)psi[freq[z.l[j]]++]=j;
        for(u first=0;first<n;first+=16){
            from.clear();actual.clear();
            for(u x=first;x<std::min(n,first+16);x++)if(keep(x)){
                auto y=psi[x];
                for(int a=1;a<3&&!keep(y);a++)y=psi[y];
                assert(keep(y));from.push_back(y);
            }
            u words[16];program.read((char*)words,64);assert(program);
            if(from.empty()){inactive++;continue;}
            active++;
            for(u j=0;j<from.size();j++){
                u y=words[j]&0x3fffffff;
                assert(y<=word_mask&&y<n);
                actual.push_back(y);starts+=!y;steps++;
            }
            req[first>>4].add(actual,from);
        }
    }
};
int main(int argc,char**argv){
    assert(argc==4);
    Meter m;m.grant.open(argv[2],std::ios::binary);m.program.open(argv[3],std::ios::binary);
    each(argv[1],[&](u i,const Block&z,const Lap&,const Bytes&){m.run(i,z);});
    assert(m.program.peek()==EOF&&m.grant.peek()==EOF);
    std::cout<<"line\tjobs\trecords\tfree\tfixed";
    for(u j=0;j<16;j++)std::cout<<"\tf"<<j;
    std::cout<<'\n';
    for(u j=0;j<height;j++)m.req[j].finish(j);
    std::cerr<<"steps "<<m.steps<<" targets_zero "<<m.starts<<" active "<<m.active<<" inactive "<<m.inactive<<'\n';
}
