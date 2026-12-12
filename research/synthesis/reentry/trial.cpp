#include "ribbon.hpp"
using namespace ranges;
using std::cout;
void run(int i,const Column& c,int k,int policy,int flip,const Bytes& expected){
    System s;s.load(c,flip!=0);
    Stack bank;
    int stopped=0;
    for(int h=0;;h++){
        assert(h<128);
        if((!h&&flip==2)||(h&&flip!=0))s=s.reversed();
        Contraction t(bank,s,k,policy);
        t.build();
        System p=t.project(flip!=0);
        auto b=t.bill;
        cout<<i<<","<<k<<","<<policy<<","<<flip<<","<<h<<","<<b.n<<","<<b.r<<","<<b.units<<","<<b.wide<<","<<b.heads<<","<<b.calls<<","<<b.equal<<","<<b.tests<<","<<b.mass<<","<<b.fragments<<","<<b.align<<","<<b.allowed<<","<<b.rejected<<","<<b.after<<","<<b.names<<","<<b.nextunits<<","<<b.nextwide<<","<<b.hnodes<<","<<b.vnodes<<","<<b.hterms<<","<<b.vterms<<","<<b.compare<<","<<b.maxw<<"\n";
        if(!b.mass&&!b.allowed)++stopped;else stopped=0;
        s=std::move(p);
        if(stopped>=(flip?2:1)||s.size()==s.d.n)break;
    }
    auto raw=s.read(bank,c.n);
    assert(raw==expected);
}
int main(int argc,char**argv){
    if(argc<2)return 1;
    cout<<"block,k,policy,reverse,round,n,r,units,wide,heads,calls,equal,tests,mass,fragments,align,allowed,rejected,after,names,nextunits,nextwide,hnodes,vnodes,hterms,vterms,compare,maxw\n";
    for(int i=0;i<(argc>2?atoi(argv[2]):431);i++){
        Column c=diag::read(stem(argv[1],i));
        diag::Dense d(c);
        auto decoded=d.scalar(c.primary);auto ref=diag::file(stem(argv[1],i)+".block");
        assert(decoded&&decoded->size()+4==ref.size()&&crc(*decoded)==c.crc
                &&std::equal(decoded->begin(),decoded->end(),ref.begin()+4));
        Bytes expected;
        for(int j=0,x=c.primary;j<c.n;j++,x=d.psi[x])expected.push_back(d.f[x]);
        for(int k:{1,8})for(int pol=0;pol<=2;pol++)for(int flip:{0,1,2})
            if(k==1||(pol==2&&flip<2))run(i,c,k,pol,flip,expected);
        cout.flush();
    }
}
