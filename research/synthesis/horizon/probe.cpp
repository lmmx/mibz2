#include "stable.hpp"
using namespace stable;
using namespace diag;
struct Total {
    long long F=0,B=0,FD=0,BD=0,fw=0,bw=0,chain=0,runs=0,cl=0,suffix=0,sure=0;
};
Total proof(const Front& x,const vector<int>& true_y,const Bytes& raw,const Bytes& out){
    Cert z(x);
    Total v;
    v.runs=z.y.size();
    for(int i=0;i<int(x.r.size());i++){
        auto t=x.r[i];
        auto u=z.y[i];
        assert(u.l<=true_y[i]&&true_y[i]<=u.h);
        if(t.a!=x.a0&&z.fdir[i]>=0){
            auto j=x.r[z.fdir[i]];int e=true_y[i]+t.w;
            assert(j.x<e&&e<=j.x+j.w);
            ++v.FD;
            if(z.f[i]>=0){
                assert(j.x<=true_y[i]);++v.F;v.fw+=t.w;
                if(z.f[z.f[i]]>=0)++v.chain;
            }
        }
        if(z.bdir[i]>=0&&x.r[z.bdir[i]].a!=x.a0){
            int j=z.bdir[i];int e=t.x+t.w;
            assert(true_y[j]<e&&e<true_y[j]+x.r[j].w);++v.BD;
            if(z.b[i]>=0){
                assert(true_y[j]<=t.x);++v.B;v.bw+=t.w;
            }
        }
        if(t.a==x.a0)++v.cl;
    }
    auto tail=z.suffix();
    v.suffix=tail.size();v.sure=safe(tail);
    assert(equal(tail.begin(),tail.end(),raw.rbegin()));
    assert(equal(tail.begin(),tail.begin()+v.sure,out.rbegin()));
    return v;
}
void run(const Column& c,const Bytes& out,int block,int cap){
    vector<int> obs={100000,20000,5000,1000,256,128,64,32,24,20,0};
    Front x;
    x.p=c.primary;x.cap=cap;x.a0=256;
    for(auto t:c.runs)x.a0=min(t.symbol,x.a0);
    vector<int> true_y;
    Dense d(c);Bytes raw;int i=c.primary;
    for(int j=0;j<c.n;j++){raw.push_back(d.f[i]);i=d.psi[i];}
    size_t u=0;int n=c.runs.size();
    for(int j=0;j<n-1;j++){
        auto t=c.runs[j];
        // Split this L domain at the mark, without any knowledge
        // of the next wire other than that this one is closed.
        if(t.source<=x.p&&x.p<t.source+t.len){
            int left=x.p-t.source,right=t.len-1-left;
            if(left){x.append(t.symbol,left);true_y.push_back(t.dest);}
            x.append(t.symbol,1);true_y.push_back(t.dest+left);
            if(right){x.append(t.symbol,right);true_y.push_back(t.dest+left+1);}
        }else{x.append(t.symbol,t.len);true_y.push_back(t.dest);}
        auto report=[&](int h){
            auto z=proof(x,true_y,raw,out);
            cout<<block<<','<<c.n<<','<<n<<','<<h<<','<<j+1<<','<<x.n<<','<<cap-x.n<<','<<z.runs<<','<<z.cl<<','<<z.FD<<','<<z.BD<<','<<z.F<<','<<z.B<<','<<z.fw<<','<<z.bw<<','<<z.chain<<','<<z.suffix<<','<<z.sure<<'\n';
        };
        while(u<obs.size()&&cap-x.n<=obs[u])report(obs[u++]);
        if(j==n-2)report(-1);
    }
}
int main(int argc,char** argv){
    cout<<"block,n,R,h,j,k,delta,wires,a0,Fdir,Bdir,F,B,Fmass,Bmass,F2,raw,safe\n";
    for(int i=0;i<431&&argc>1;i++){
        auto p=stem(argv[1],i);auto c=read(p);
        if(c.n<10000)continue;
        auto y=file(p+".block");y.erase(y.begin(),y.begin()+4);
        run(c,y,i,900000);
    }
}
