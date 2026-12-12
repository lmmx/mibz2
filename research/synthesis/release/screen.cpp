#include "cert.hpp"
using namespace release;
int main(int argc,char**argv){
    if(argc<3)return 2;
    std::cout<<"block,n,m,final,mode,groups,firstEnd,markRow,markEnd,gate,d,prefix,raw,delivered,suffix,backRaw,paths,segments,r1,r64,r1K,r64K,rhalf,rall,crc\n";
    for(int j=0;j<(argc>3?atoi(argv[3]):431);j++){
        auto hash=key(argv[1],j);
        if(!std::filesystem::exists(argv[2]+std::string("/")+std::to_string(hash)+".bands"))continue;
        Data d=Data::load(argv[2],hash);
        Order a;a.load(d);
        Bytes gold=file(stem(argv[1],j)+".block");
        assert(crc(a.output)==hash&&a.output.size()+4==gold.size()&&std::equal(a.output.begin(),a.output.end(),gold.begin()+4));
        int m=a.m,tot=a.bytes.back(),t=a.Z[0];
        Curve c(a);
        for(int mode:{-2,-1,0,1,8,32,256,1024}){
            if(mode<0)c.fixed(mode==-1);else c.ask(mode);
            for(int gate:{0,1,100,1000,5000,7500,9000,9900,9990,9999,10000,-2,-1}){
                int k=gate<0?m+gate:int(1LL*gate*m/10000);
                int p=c.reaches(k),s=c.before(k);
                int paths=m-std::count_if(c.ready.begin(),c.ready.end(),[k](int t){return t<=k;});
                std::cout<<j<<","<<a.n<<","<<m<<","<<tot<<","<<mode<<","<<c.groups<<","<<a.first<<","<<t<<","<<a.part[t]<<","<<gate<<","<<k
                 <<","<<p<<","<<a.raw[p]<<","<<a.bytes[p]<<","<<s<<","<<a.n-a.raw[m-s]<<","<<paths<<","<<Curve::at(c.complete,k)
                 <<","<<c.first(1)<<","<<c.first(64)<<","<<c.first(1024)<<","<<c.first(65536)<<","<<c.first(tot/2)<<","<<c.last()<<","<<hash<<"\n";
            }
        }
    }
}
