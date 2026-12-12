#include "word.hpp"
using namespace word;
using namespace diag;
long long trials=0,words=0,ops=0,rows=0,fields=0;
void verify(const Bytes& L,const vector<int>& G,int w,int mode=0,int block=-1,int a=-1){
    Bytes flags;vector<int> sort=G;std::sort(sort.begin(),sort.end());
    Hist hist;
    for(int i=0;i<int(G.size());i++){
        int x=sort[i];
        flags.push_back(G[i]>x);
        if(hist.empty()||hist.back().first!=x)hist.emplace_back(x,0);
        ++hist.back().second;
    }
    Bits input(L);
    auto b=backward(input,hist,w,[&](int lo,int hi,U v){
        for(int i=lo;i<hi;i++)assert(flags[i]==((v>>(hi-1-i))&1));
    });
    assert(diag::crc(flags)==b.crc);
    trials++;ops+=b.steps;words+=b.terms;rows+=L.size();fields+=b.bits;
    if(mode)cout<<mode<<','<<block<<','<<a<<','<<b.n<<','<<b.z<<','<<b.sweeps<<','<<b.terms<<','<<b.steps<<','<<b.read<<','<<b.peak<<','<<b.bits<<','<<b.ones<<','<<b.crc<<'\n';
}
bool binary(const Bytes& l,int w,int mode=0){
    Column c=from(l,0);Dense d(c);
    if(d.period!=c.n)return false;
    int z=count(l.begin(),l.end(),0);
    if(!z)return false;
    vector<int> g(z,-1);
    for(int j=0;j<z;j++){
        int x=d.psi[j],a=0;
        while(x>=z){x=d.psi[x];a++;}
        assert(g[x]<0);g[x]=a;
    }
    verify(l,g,w,mode);
    return true;
}
// Delete the maximum letter of a real BWT. Other letters need
// not be sorted together. All steps within the top bucket are
// still given by the order of the maximum-letter mask.
void outer(const Column& c,int block,bool flip){
    vector<Byte> l(c.n);
    for(auto t:c.runs)fill_n(l.begin()+(flip?c.n-t.source-t.len:t.source),t.len,flip?255-t.symbol:t.symbol);
    Byte a=*max_element(l.begin(),l.end());
    int z=c.n-count(l.begin(),l.end(),a);if(!z)return;
    vector<int> g(z,-1);
    Dense d(from(l,0));
    for(int i=0;i<z;i++){
        int j=d.psi[i],u=0;
        while(j>=z){j=d.psi[j];++u;}
        assert(g[j]<0);g[j]=u;
    }
    for(auto& b:l)b=b==a;
    verify(l,g,64,flip?2:1,block,flip?255-a:a);
}
int main(int argc,char**argv){
    if(argc>1){
        cout<<"mode,block,a,n,z,D,terms,sweeps,bits_read,peak,space,count,crc\n";
        if(argc>2){
            for(int i=1;i<argc;i++){
                auto v=file(argv[i]);bool ok=binary(v,64,3);assert(ok);
            }
        }else for(int i=0;i<431;i++){
            auto c=read(stem(argv[1],i));outer(c,i,false);outer(c,i,true);
        }
    }else{
        mt19937 gen(77009);
        for(int n=1;n<=18;n++){
            Bytes l(n);
            for(int t=0;t<(1<<n);t++){
                for(int j=0;j<n;j++)l[j]=(t>>j)&1;
                binary(l,1+gen()%64);
            }
        }
        for(int i=0;i<6000;i++){
            int n=1+gen()%6000,limit=1+gen()%100;
            vector<int> G(n);int height=0;
            for(int& v:G){
                v=gen()%limit;if(gen()%2==0)v=0;
                height=max(height,v);
            }
            if(i%250==1)G[0]=height=1000;
            Bytes L;
            vector<int> h;
            for(int j:G){L.push_back(!!j);if(j)h.push_back(j);}
            for(int t=1;t<=height;t++){
                vector<int> next;
                for(int j:h){
                    L.push_back(j>t);
                    if(j>t)next.push_back(j);
                }
                h.swap(next);
            }
            verify(L,G,(i%64)+1);
        }
        for(int w:{1,7,31,63,64}){
            vector<int> g(1250);
            iota(g.begin(),g.end(),1);shuffle(g.begin(),g.end(),gen);
            Bytes l(g.size(),1);
            for(int h=1;h<=1250;h++)for(int v:g)if(v>=h)l.push_back(v>h);
            verify(l,g,w);
        }
    }
    cerr<<trials<<" trials "<<rows<<" bits "<<words<<" X groups "<<ops<<" Y groups "<<fields<<" counter bits\n";
    return 0;
}
