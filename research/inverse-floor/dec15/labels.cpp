#define RULER_TEST
#include "ruler.cpp"
#include <cstdio>
int main(int argc,char **argv){
    assert(argc==2);
    wide c[257][257]{},lit3[257]{};
    each(argv[1],[&](u,const Block &z,const Lap&l,const Bytes&){
        Graph g;g.build(z,l,16);
        auto id=[&](u x)->u{return g.size(x)==1 ? g.at(x,0):256;};
        for(u i=0;i<g.m;i++){
            u y=g.next[i];
            c[id(i)][id(y)]++;
            lit3[id(i)]+=id(y)!=256&&id(g.next[y])!=256;
        }
    });
    std::cout<<"a\tb\tcount\n";
    for(u i=0;i<=256;i++){
        for(u j=0;j<=256;j++)if(c[i][j])std::cout<<i<<'\t'<<j<<'\t'<<c[i][j]<<'\n';
        std::cout<<i<<"\t257\t"<<lit3[i]<<"\n";
    }
}
