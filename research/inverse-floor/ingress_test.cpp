// Synthetic tests for formal names and an unannounced run-digit exponent.
// Direct comparison at every piece end against dense MTF and true ranks.
#include "ingress.hpp"
using namespace ingress;
wide lengths=0,cases=0,stops=0,chars=0;
void check(const Words&v,u alphabet,u policy){
    Front start;start.n=alphabet;
    for(u i=0;i<start.n;i++)start.s[i]=b(255-i);
    Boundary z(start);Front live=start;
    u power=0,n=0;
    std::array<u,256> hist{};
    V<Cell> cells;
    for(u i=0;i<=v.size();){
        u j=i+1;
        while(j<v.size()&&!(policy>>(j%32)&1))j++;
        j=std::min<u>(j,v.size());
        auto&c=cells.emplace_back();
        c.enter(0,1,0,true);auto h=hist;u before=n,carry=power;
        for(u k=i;k<j;k++){
            u x=v[k];c.action(x);
            b a=live.pop(x<2?0:x-1);
            u w=x<2?(1+x)<<power:1;
            n+=w;hist[a]+=w;
            power=x<2?power+1:0;
        }
        z.apply(c);stops++;
        assert(z.hist==hist&&z.x==n&&z.pow==power&&z.list==live);
        assert(c.row==before&&c.power==carry);
        for(u r=0;r<c.seed.size();r++)assert(h[c.names[r]]==c.seed[r]);
        if(j==i)break; // empty piece corresponding to an isolated end marker
        i=j;
    }
    z.finish(cells,cells.size());
    std::exclusive_scan(hist.begin(),hist.end(),hist.begin(),0u);
    live=start;power=0;u k=0;
    for(auto&c:cells){
        u d=0,k0=k;
        Bytes seen(alphabet,0);
        for(;k<v.size();){
            u x=v[k];b a=live.pop(x<2?0:x-1);
            if(!seen[255-a]){
                seen[255-a]=1;assert(d<c.seed.size()&&c.seed[d++]==hist[a]);
            }
            hist[a]+=x<2?(1+x)<<power:1;power=x<2?power+1:0;
            ++k;if((policy>>(k%32))&1)break;
        }
        assert(d==c.seed.size()&&(k0!=k||!d));
    }
    lengths+=v.size();chars+=n;cases++;
}
int main(){
    for(u m=1;m<=4;m++)for(u n=0,last=1;n<=6;last*=m+1,n++)
        for(u k=0;k<last;k++){
            Words v;
            for(u z=k,i=0;i<n;z/=m+1,i++)v.push_back(z%(m+1));
            for(u p=0;p<(1u<<n);p+=2)check(v,m,p);
        }
    for(u a=1;a<=256;a++){
        Words v;
        for(u j=0;j<a;j++)v.push_back(a);
        if(a==1)v.clear();
        for(u j=0;j<16;j++)v.push_back((a>>j)&1);
        check(v,a,0);check(v,a,~0u);check(v,a,0x44982951u);
    }
    std::cout<<"cases "<<cases<<" pieces "<<stops<<" symbols "<<lengths<<" rows "<<chars<<'\n';
}
