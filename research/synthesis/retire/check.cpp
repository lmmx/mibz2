#include "retire.hpp"
using namespace debit;
using std::cout;
void checkraw(const Column& c,const Bytes& raw,const string& file) {
    Dense d(c);assert(d.period==c.n);
    int p=c.primary,last=0,k=0;
    Bytes output;
    for(Byte a:raw){
        assert(a==d.f[p]);p=d.psi[p];
        if(k==4){
            output.insert(output.end(),a,Byte(last));k=0;
        }else{
            k=(k&&a==last)?k+1:1;last=a;output.push_back(a);
        }
    }
    assert(k!=4&&crc(output)==c.crc);
    auto ref=diag::file(file+".block");
    assert(output.size()+4==ref.size()&&std::equal(output.begin(),output.end(),ref.begin()+4));
}
template<int W> void test(Source u,int i,const Column& ref,const string& file) {
    Source v=u;
    Pool<W> a(u.n);v.write<false>(a);
    Pool<W> q(u.n);u.write<true>(q);
    assert(a.output==q.output&&a.c.calls==q.c.calls&&a.c.visits==q.c.visits&&a.c.area==q.c.area);
    assert(a.c.peek-q.c.peek==a.c.opens-q.c.opens);
    assert(q.c.depth==q.c.maxopen&&q.c.opens==q.c.pos);
    assert(a.c.maxopen==q.c.maxopen);
    checkraw(ref,q.output,file);
    auto& c=q.c;
    cout<<i<<","<<W<<","<<u.n<<","<<c.first<<","<<c.calls<<","<<c.opens<<","<<c.pos<<","<<c.volume<<","<<c.starts<<","<<c.parts<<","<<c.debits<<","<<c.credits<<","<<c.local<<","<<c.saved<<","<<c.visits<<","<<c.peak<<","<<q.bytes()<<","<<c.area<<","<<c.retained<<","<<c.high<<","<<c.maxopen<<","<<c.depth<<","<<c.peek<<","<<c.scanned<<","<<c.open_debits<<","<<a.c.opens<<","<<a.c.depth<<","<<a.c.peek<<","<<a.c.scanned<<"\n";
}
int main(int argc,char**argv) {
    if(argc<2)return 1;
    cout<<"block,W,n,fresh,calls,defs,positive,volume,starts,pieces,debits,credits,local,saves,visits,peak,space,area,baseline,ref,maxopen,depth,peek,scan,open_debits,old_defs,old_depth,old_peek,old_scan\n";
    for(int i=0;i<(argc>2?atoi(argv[2]):431);i++){
        Block b(argv[1],i);
        vector<Pruned> p;
        for(auto& t:b.trees)p.emplace_back(t,2);
        Shape z(0,false);
        z.acquire(b,p);
        Source u;
        u.layout(z.width,b.p);u.resolve(b,z);
        string path=stem(argv[1],i);
        auto ref=diag::read(path);
        test<16>(u,i,ref,path);
        test<32>(u,i,ref,path);
        test<64>(u,i,ref,path);
    }
}
