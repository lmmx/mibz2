#include "../eliminate/join.hpp"
using namespace eliminate;
int main(int argc,char**argv){
 if(argc<2)return 2;
 int64_t unique=0,units=0,complex=0,named=0,width=0,exact=0,must=0,less=0,touch=0,longer=0,left=0,right=0,sum=0,ports=0;
 for(int i=0;i<431;i++){
    GraphInput a;a.load(diag::read(diag::stem(argv[1],i)));Graph g(a);
    ports+=g.arcs.size();
    for(auto&v:g.mark){
        int p=v.in.first,q=v.out.first,x=0,y=0,l=0,m=0,k=0;
        while(p<v.in.past||q<v.out.past){
            bool inp=x<=y,outp=y<=x;
            if(inp){x+=g.arcs[p++].len;l++;}
            if(outp){y+=g.arcs[q++].len;m++;}
            if(x==y){
                int w=x-k;k=x;
                sum+=w;
                if(l>1||m>1){
                    complex++;named+=l+m;width+=w;must+=std::min(l,m);
                    less+=std::max(l,m);
                    if(l==1||m==1){
                        touch++;longer+=w;
                        left+=l==1;right+=m==1;
                    }
                }else{unique++;units+=w==1;exact+=w;}
                l=m=0;
            }
        }
        assert(x==v.w&&y==x);
    }
 }
 std::cout<<"mass "<<sum<<" ports "<<ports<<" ties "<<unique<<" unit "<<units<<" mass "<<exact<<" complex "<<complex<<" mass "<<width<<" ends "<<named<<" fewer "<<must<<" more "<<less<<" solitary "<<touch<<" mass "<<longer<<" left "<<left<<" right "<<right<<'\n';
}
