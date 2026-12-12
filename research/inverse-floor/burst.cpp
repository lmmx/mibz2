#include "burst.hpp"
using namespace burst;
using namespace std;
struct Region{u a=0,b=0,q=0;};
struct Probe{
    wide look=0,hits=0,steps=0,skipped=0,units=0,cover=0,force=0,words=0;
};
enum Mode{Whole,Centre,Major,Global,Best,First,Last,Full,Count};
const char*name[]={"whole","centre","major","global","best","first","last","full"};
void run(u blk,u h,const Frame&f,const Trace&t){
    Routes r(f,t);auto&v=t.path;
    // Labels for infinity, and number of classes for a separate size bound.
    V<u> label(v.size());u suffix=0;
    for(u j=0;j<f.parts.size();j++)if(f.parts[j].a<256)
        r.classes(r.head[j],r.head[j+1],inf,[&](u a,u b){
            for(u i=a;i<b;i++)label[r.ids[i]]=suffix;
            suffix++;
        });
    for(u w:{2u,4u,8u,16u,32u,inf}){
        V<array<Region,5>> policy(f.parts.size());
        u classes=0;
        for(u j=0;j<f.parts.size();j++){
            auto s=f.parts[j];if(s.a==256)continue;
            auto&z=policy[j];
            u start=r.head[j],end=r.head[j+1];assert(start<end);
            u common=w;
            for(u q=start;q+1<end;q++)common=min(common,r.common[r.ids[q]]);
            z[Whole]={start,end,common};
            u widest=0,freq=0;u m=s.from+s.w/2;
            r.classes(start,end,w,[&](u a,u b){
                classes++;
                auto left=v[r.ids[a]].x;auto size=r.size(a,b);
                if(left<=m&&m-left<size)z[Centre]={a,b,w};
                if(size>widest){z[Global]={a,b,w};widest=size;}
                if(b-a>freq){z[Best]={a,b,w};freq=b-a;}
            });
            assert(z[Centre].a<z[Centre].b);
            z[Major]={start,end,w};
            if(w<inf){
                u a=start,b=end;
                for(u k=1;k<=w&&a+1<b;k++){
                    u pick=0,x=0,y=0;
                    r.classes(a,b,k,[&](u c,u d){
                        u n=r.size(c,d);if(n>pick){pick=n;x=c;y=d;}
                    });
                    a=x;b=y;
                }
                z[Major]={a,b,w};
            }
        }
        for(int mode=0;mode<Count;mode++){
            if((mode>=First&&w<inf)||(mode==Major&&w==inf))continue;
            V<bool> seen(suffix,false);V<u> last(f.parts.size(),inf);
            Probe p{};
            if(mode<First){
                for(u j=0;j<f.parts.size();j++)if(f.parts[j].a<256){
                    auto z=policy[j][mode];
                    if(z.q==0)continue;
                    p.cover+=r.size(z.a,z.b);p.force+=z.b-z.a;
                    auto i=r.ids[z.a];
                    p.words+=min(z.q,v[i].stop-i);
                }
            }
            for(auto b:t.bands){
                for(u i=b.begin;i<b.end;){
                    ++p.look;
                    auto j=v[i].j;u n=0;
                    if(mode<First){
                        auto z=policy[j][mode];
                        if(z.a<=r.rank[i]&&r.rank[i]<z.b)n=min(b.end-i,z.q);
                    }else if(mode==Full){
                        if(seen[label[i]])n=b.end-i;
                        else seen[label[i]]=true;
                    }else{
                        if(last[j]==label[i])n=b.end-i;
                        else if(last[j]==inf||mode==Last)last[j]=label[i];
                    }
                    if(n){
                        ++p.hits;p.steps+=n;p.skipped+=n-1;
                        if(n==1)++p.units;
                    }
                    i+=max(n,1u);
                }
            }
            assert(p.look+p.skipped==t.visits());
            if(mode==Full)assert(p.look-p.hits==suffix);
            cout<<blk<<'\t'<<h<<'\t'<<(w==inf?0:w)<<'\t'<<name[mode]<<'\t'
                <<f.n<<'\t'<<f.m<<'\t'<<f.thick<<'\t'<<t.bands.size()<<'\t'<<t.visits()<<'\t'
                <<classes<<'\t'<<suffix<<'\t'<<p.look<<'\t'<<p.hits<<'\t'<<p.steps<<'\t'
                <<p.units<<'\t'<<p.cover<<'\t'<<p.force<<'\t'<<p.words<<'\n';
        }
    }
}
int main(int argc,char**argv){
    assert(argc==3);ifstream in(argv[1],ios::binary),truth(argv[2],ios::binary);
    assert(in&&truth);
    Input src;u block=0;
    cout<<"block\th\tw\tmode\tn\tm\tH\tbands\tvisits\tclasses\tsuffix\tlook\thits\tsteps\tunit\tcover\tforce\twords\n";
    while(src.read(in,truth)){
        for(u h:{8,16}){
            Frame f(src,h);Trace t(f,src.truth);run(block,h,f,t);
        }
        ++block;
    }
    cerr<<"blocks verified "<<block<<"\n";
}
