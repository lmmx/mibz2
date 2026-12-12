#include "decode.hpp"
using namespace codeword;
int main(int argc,char **argv) {
    if(argc<2)return 1;
    int n=argc==3?atoi(argv[2]):431;
    std::cout<<"block,cap,window,add,events,mass,steps,over,read,hidden,affine,erased,masserased,forced,would\n";
    for(int i=0;i<n;++i) {
        Block b(argv[1],i);auto ref=diag::read(stem(argv[1],i));
        for(int c:{2,5,9,17,258}) {
            vector<Pruned> p;
            for(auto& t:b.trees)p.emplace_back(t,c);
            for(int w:{0,8,10,12}) for(int a:{0,1}) {
                if((c==258&&a)||(c!=2&&c!=258&&w!=0&&w!=10))continue;
                Shape z(w,a);z.acquire(b,p);
                auto [h,m,f,u]=z.verify(b,ref);
                std::cout<<i<<','<<c<<','<<w<<','<<a<<','<<z.width.size()<<','<<ref.n<<','<<z.steps<<','<<z.over<<','<<z.paidbits<<','<<z.amb<<','<<z.add<<','<<h<<','<<m<<','<<f<<','<<u<<'\n';
            }
        }
    }
}
