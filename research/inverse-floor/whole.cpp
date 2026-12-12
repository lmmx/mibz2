#include "whole.hpp"
using namespace burst;
using namespace std;
void report(const Frame&f,Whole&q,u h,u block,bool eager){
    u long1=0,long2=0,maxlen=0,calls=0,reps=0,peak=0,kept=0;
    wide flat=0,direct_mass=0,indirect_mass=0,weighted=0;
    V<u> seen(q.p.size(),0);
    for(u i=0;i<q.p.size();i++)if(q.p[i].a!=256){
        auto z=q.rules[i];maxlen=max(maxlen,z.len);
        u n=0,last=inf;
        for(u x=z.link;x!=inf;x=q.child[x].next){
            indirect_mass+=q.p[i].w;
            if(last==q.child[x].id)reps++;
            last=q.child[x].id;n++;
        }
        peak=max(peak,n);calls+=n;
    }
    for(auto b:q.bands){
        u len=0;
        for(u j=b.begin;j<b.end;j++){
            auto x=q.direct[j];auto z=q.rules[x.id];
            if(!seen[x.id]++){flat+=z.len;kept++;}
            long1+=z.len>=16;direct_mass+=b.w;len+=z.len;
        }
        long2+=len>=16;weighted+=len*b.w;
    }
    assert(direct_mass+indirect_mass==f.n-f.m&&weighted==f.n-f.m);
    cout<<block<<'\t'<<h<<'\t'<<eager<<'\t'<<f.n<<'\t'<<f.m<<'\t'<<f.thick<<'\t'<<q.page.size()<<'\t'<<q.bands.size()
        <<'\t'<<q.used<<'\t'<<calls<<'\t'<<q.init<<'\t'<<q.final_gap<<'\t'<<q.direct.size()<<'\t'<<q.eval<<'\t'<<q.dirs
        <<'\t'<<q.levels<<'\t'<<peak<<'\t'<<reps<<'\t'<<kept<<'\t'<<q.chars<<'\t'<<flat<<'\t'<<long1<<'\t'<<long2
        <<'\t'<<maxlen<<'\t'<<direct_mass<<'\t'<<indirect_mass<<'\n';
}
void small(const Input&src,u h){
    Frame f(src,h);Whole q(f);assert(q.build(f,false));
    V<u> next(f.m),id(f.m,inf);
    for(u i=0;i<q.bands.size();i++){
        auto b=q.bands[i];
        for(u x=0;x<b.w;x++){assert(id[b.dst+x]==inf);id[b.dst+x]=i;next[b.dst+x]=f.letter[b.v+x];}
    }
    u j=f.mark;Bytes out;V<Use> body;
    while(out.size()<f.n){
        auto b=q.bands[id[j]];body.clear();
        for(u i=b.begin;i<b.end;i++)q.expand(q.direct[i].id,q.direct[i].x,body);
        for(u x=body.size();x>0;x--)out.push_back(f.parts[body[x-1].id].a);
        out.push_back(b.a);j=next[j];
    }
    out.resize(f.n);assert(out==src.truth);
}
void tiny(){
    u count=0;
    for(u z:{2,3})for(u n=1,end=z;n<=(z==2?11:7);n++,end*=z)for(u value=0;value<end;value++){
        Input s;s.n=n;
        Bytes a(n);V<u>psi(n);iota(psi.begin(),psi.end(),0u);
        for(u i=0,x=value;i<n;i++,x/=z){
            a[i]=x%z;
            if(i&&a[i]==a[i-1])s.r.back()+=256;
            else s.r.push_back(256+a[i]);
        }
        stable_sort(psi.begin(),psi.end(),[&](u x,u y){return a[x]<a[y];});
        for(u p=0;p<n;p++){
            u k=p;s.p=p;s.truth.clear();
            for(u i=0;i<n;i++){k=psi[k];s.truth.push_back(a[k]);}
            for(u h:{1,2,4,8,16}){small(s,h);count++;}
        }
    }
    cerr<<count<<" tiny layouts\n";
}
int main(int argc,char**argv){
    tiny();
    assert(argc==3);ifstream in(argv[1],ios::binary),truth(argv[2],ios::binary);assert(in&&truth);
    Input src;u block=0;
    cout<<"block\th\teager\tn\tm\tH\tpages\tbands\tused\tcalls\tinit\tfinalgap\tdirect\teval\tdirscan\tdepth\tpeak\trepeat\tkept\tallwords\tflat\tlonghit\tlongword\tmaxlen\tfirst_mass\tchild_mass\n";
    while(src.read(in,truth)){
        for(u h:{8,16}){
            Frame f(src,h);Trace t(f,src.truth);
            f.row.clear();f.row.shrink_to_fit();
            for(bool eager:{false,true}){
                Whole q(f);assert(q.build(f,eager));q.verify(f,t);report(f,q,h,block,eager);
            }
        }
        block++;
    }
    cerr<<block<<" verified\n";
}
