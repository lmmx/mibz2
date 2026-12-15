#define RULER_TEST
#include "ruler.cpp"
// Count literal-pair increasing and affine pieces, without any visitation order.
struct Pairing {
    Graph g;
    V<u> band;
    static int side(u x,u option) {
        if(option==1)return (x&1);
        if(option==2)return (x>='0'&&x<='9');
        if(option==3)return (x>=56);
        if(option==4)return (x*0x9e3779b9u)>>31;
        if(option==6)return (x>=48&&x<53);
        return 0;
    }
    void run(u id,const Block&z,const Lap&l){
        g.build(z,l,16);
        band.resize(g.m);
        u singles=0,mutual=0;
        for(u k=0;k<g.bands.size();k++){
            auto [a,h]=g.bands[k];
            for(u x=a;x<h;x++){
                band[x]=k;
                singles+=(g.size(x)==1);
                mutual+=(g.size(x)==1&&g.size(g.next[x])==1);
            }
        }
        // 0 and 5 are overlapping diagnostic sets. All other contrasts
        // select independent pairs by the letter alone.
        for(u option:{0,1,2,3,4,5,6}){
            u parts=0,affine=0,bsafe=0,one=0,fine=0,pass=0;
            u runs[9]{},cover[9]{};
            std::set<u> pairs;
            for(auto [a,h]:g.bands){
                if(g.size(a)!=1)continue;
                u src=g.at(a,0);
                if(option&&option!=5&&!side(src,option))continue;
                pass+=h-a;
                u i=a;
                while(i<h){
                    u y=g.next[i], c=g.at(y,0);
                    if(g.size(y)!=1||side(c,option)||(option==5&&c==src)){i++;continue;}
                    u j=i+1;
                    while(j<h&&g.size(g.next[j])==1&&g.at(g.next[j],0)==c)j++;
                    pairs.insert(256*src+c);
                    parts++;one+=i+1==j;
                    bsafe+=j-i;
                    for(u k=0;k<9;k++)if(j-i>=1u<<k)runs[k]+=j-i;
                    // Adjacent partner ranks needn't be consecutive. For
                    // endpoint-only certification, split on partner band.
                    for(u f=i;f<j;){
                        u t=f+1;while(t<j&&band[g.next[t]]==band[g.next[f]])t++;
                        fine++;
                        for(u k=0;k<9;k++)if(t-f>=1u<<k)cover[k]+=t-f;
                        f=t;
                    }
                    for(u t=i;t<j;t++){
                        u x=g.next[g.next[t]];
                        if(t==i||x!=g.next[g.next[t-1]]+1)affine++;
                        assert(t==i||x>g.next[g.next[t-1]]);
                    }
                    i=j;
                }
            }
            std::cout<<id;
            for(u v:{option,g.m,singles,mutual,pass,bsafe,parts,one,affine,fine,u(pairs.size())})std::cout<<'\t'<<v;
            for(u x:runs)std::cout<<'\t'<<x;
            for(u x:cover)std::cout<<'\t'<<x;
            std::cout<<'\n';
        }
    }
};
int main(int argc,char**argv){
    assert(argc==2);
    std::cout<<"id\toption\tm\tsingle\tadjacent\teligible_left\tboth\tparts\tones\taffine\tfine\tdict";
    for(auto c:{"r","f"})for(int k=0;k<9;k++)std::cout<<'\t'<<c<<(1<<k);
    std::cout<<'\n';
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){Pairing().run(i,z,l);});
}
