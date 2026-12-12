#include "direct.hpp"
using namespace receipt;
struct Fixture {
    Input temp;
    Table t;
    static string seed(){
        // Avoid any extra files. The tiny table constructor below needs
        // room for a five-bit initial depth and a single unchanged length.
        return __FILE__;
    }
    static Input initial(){
        Input x(seed().c_str());
        x.n=16;x.v[0]=8;
        return x;
    }
    Fixture():temp(initial()),t(temp,1,false){}
    void set(const V&v,int terminal){
        t.lengths=v;
        auto k=find(t.lengths.begin(),t.lengths.end(),terminal);
        assert(k!=t.lengths.end());
        iter_swap(k,t.lengths.end()-1);
        t.width=*max_element(v.begin(),v.end());
        t.codes.assign(v.size(),0);
        int u=0;
        for(int d=1;d<=t.width;d++){
            u*=2;
            for(int j=0;j<int(v.size());j++)if(t.lengths[j]==d)t.codes[j]=u++;
        }
        assert(u==(1<<t.width));
    }
};
int main(){
    Fixture f;
    I histograms=0,settings=0,exact=0,steps=0,over=0,raw=0,bank=0;
    int worst=0,worst8=0;
    V v,case1,case2;
    auto check=[&](int e,bool full){
        f.set(v,e);
        auto &x=f.t;
        for(int h=x.width;h>0;h--){
            Ceiling z(x,h);
            if(z.root<0||z.needed>16)continue;
            Accounting c;
            c.fit(z);
            if(c.base[8]>worst){worst=c.base[8];case1=x.lengths;}
            if(c.rounded[8]>worst8){worst8=c.rounded[8];case2=x.lengths;}
            if(c.base[8]>256)raw++;
            if(c.rounded[8]>256)over++;
            if(!full)return;
            settings++;
            if(c.rounded[8]<=256){
                auto m=make_unique<Machine>();m->build(x,z);
                verify(z,*m,steps);
                Capacity cap(z);
                auto s=cap.solve(8);
                Binding b;
                b.fill(cap,s,z,*m);
                b.check(z,*m,bank);
                exact++;
            }
            return;
        }
    };
    auto rec=[&](auto self,int depth,int open)->void{
        if(open+int(v.size())>10)return;
        for(int i=0;i<=open;i++){
            v.insert(v.end(),i,depth);
            if(i==open){
                if(v.size()>=3){
                    histograms++;
                    V lengths=v;lengths.erase(unique(lengths.begin(),lengths.end()),lengths.end());
                    for(int e:lengths)check(e,true);
                }
            }
            else self(self,depth+1,2*(open-i));
            v.resize(v.size()-i);
        }
    };
    rec(rec,1,2);
    cout<<"histograms "<<histograms<<" settings "<<settings<<" fits "<<exact<<" tests "<<steps<<" repacked "<<bank<<'\n';
    mt19937 g(1004717);
    for(int i=0;i<30000;i++){
        v.clear();int n=3+g()%146,rem=2;
        for(int d=1;rem;d++){
            int low=max(0,int(v.size())+2*rem-n);
            int count=g()%(rem+1);
            if(d==17)count=rem;
            count=max(count,low);
            if(count==rem&&int(v.size())+count<n&&d<17)count--;
            if(count<low)count=low;
            v.insert(v.end(),count,d);
            rem=2*(rem-count);
        }
        if(v.size()>=3)check(v[g()%v.size()],false);
    }
    cout<<"additional 30000 over256 "<<raw<<" over_rounded "<<over<<'\n';
    auto report=[](const char *label,int n,const V&v){
        cout<<label<<' '<<n<<" alpha "<<v.size()<<" terminal "<<v.back()<<" counts";
        for(int i=1;i<=*max_element(v.begin(),v.end());i++)cout<<' '<<count(v.begin(),v.end(),i);
        cout<<'\n';
    };
    report("raw",worst,case1);report("round",worst8,case2);
}
