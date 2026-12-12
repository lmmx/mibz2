#include "../couples/geometry.hpp"
#include <iostream>
using namespace adjacent;
using L=long long;
struct Count {
    L m=0,w=0,max1=0,max2=0,max3=0,group=0,pieces=0,direct=0,across=0,
      singletons=0,same=0,jumps=0,lanes=0,mtf=0;
    void run(const Data&d,int h){
        m+=d.m; vector<int> b;int j=0;
        for(auto q:d.bands){for(;int(b.size())<q.end;)b.push_back(j);++j;}
        int cur[256]{},len[256]{},last[256],t=0;
        std::fill_n(last,256,-1);
        for(int u:d.letters)++cur[u];
        for(int&x:cur){int a=x;x=t;t+=a;}
        int prev=-1;
        for(int i=0;i<d.m;i+=h){
            ++w;
            int z=std::min(h,d.m-i),k=0,keys[256],old=-1;bool u=false;
            int r=0;
            for(int l=i;l<i+z;l++){
                int a=d.letters[l];
                if(!len[a]++) keys[k++]=a;
                else u|=a!=old;
                if(a!=old)++r;
                if(a!=prev)++jumps;
                int v=b[cur[a]++];
                if(v!=last[a]){last[a]=v;++across;}
                if(len[a]==1||l==i||b[cur[a]-2]!=v)++pieces;
                old=prev=a;
            }
            max1+=k<=1;max2+=k<=2;max3+=k<=3;
            group+=k;direct+=r;same+=!u;mtf+=u*z;
            for(int j=0;j<k;++j){
                int&n=len[keys[j]];singletons+=n==1;lanes+=(n+7)/8;n=0;
            }
        }
    }
    void print(int h){
        std::cout<<h<<" "<<m<<" "<<w<<" "<<max1<<" "<<max2<<" "<<max3<<" "<<group<<" "<<pieces<<" "<<direct<<" "<<across<<" "<<singletons<<" "<<same<<" "<<jumps<<" "<<lanes<<" "<<mtf<<"\n";
    }
};
int main(int argc,char**argv){
    assert(argc==3);
    Count c[8];int n=0;
    for(int i=0;i<431;++i){
        auto k=key(argv[1],i);
        if(!std::filesystem::exists(argv[2]+std::string("/")+std::to_string(k)+".bands"))continue;
        auto d=Data::load(argv[2],k);++n;
        for(int j=0;j<8;++j)c[j].run(d,8<<j);
    }
    assert(n==233);
    std::cout<<"h m windows le1 le2 le3 groups pieces runs band_letter single unchanged natural vec8 permuted\n";
    for(int j=0;j<8;++j)c[j].print(8<<j);
}
