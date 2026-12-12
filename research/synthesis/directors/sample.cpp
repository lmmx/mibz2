#include "../lengths/source.hpp"
using namespace codeword;
using std::cout;
int main(int argc,char** argv){
    int i=1;
    if(argc<2)return 1;
    while(++i<argc){
        Block b(argv[1],atoi(argv[i]));
        cout<<"b "<<argv[i]<<" alpha "<<b.alpha.size()<<" sym "<<b.code.size()<<"\n";
        for(int g=0;g<(int)b.trees.size();++g){
            auto& t=b.trees[g];
            int ranks=0,sym=0,a=0,k=0,mx=0,r1=0,r2=0,sum=0,r16=0,r32=0;
            for(int j=0;j<int(b.code.size());j++){
                int x=b.code[j];
                if(b.which[j/50]==g) {
                    sym++;
                    sum+=t.lengths[x];
                    if(x>1){
                        ranks++;
                        k++;mx=std::max(k,mx);
                        r16+=x<=16;
                        r32+=x<=32;
                    }else {if(k>=8)a+=k;k=0;}
                    r1+=(x==1);r2+=(x==0);
                }else {if(k>=8)a+=k;k=0;}
            }
            cout<<g<<" n "<<sym<<" l "<<double(sum)/sym<<" lit "<<ranks<<" 16/32 "<<r16<<" "<<r32<<" a "<<a<<" mx "<<mx<<" digit "<<r2<<" "<<r1<<" Lens ";
            for(int l:t.lengths)cout<<(l<10?char('0'+l):char('A'+l-10));
            cout<<"\n";
        }
    }
}
