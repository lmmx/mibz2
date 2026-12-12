#include "stream.hpp"
using namespace arms;
// Independent dense image, and verification of the actual emitted program.
struct Truth{
    V dst,word,port;
    explicit Truth(const Data&d){
        V p(d.m);std::iota(p.begin(),p.end(),0);
        std::stable_sort(p.begin(),p.end(),[&](int x,int y){return d.letters[x]<d.letters[y];});
        dst.resize(d.m);word=port=dst;
        int t=0;
        for(auto w:d.bands)for(int j=w.source;t<w.end;j++,t++){
            int i=p[t];assert(d.dict.at(w.code).back()==d.letters[i]);
            dst[i]=j;word[i]=w.code;port[i]=t;
        }
    }
};
struct Sum{
    L d=0,a=0,m=0,n=0,small8=0,small16=0,small32=0,longest=0,ul=0,ur=0,eps=0;
};
V evaluate(const Data&d,const Program&p,const Truth&g,Sum&result){
    assert(int(p.e.size())==d.m&&p.mark!=-1);
    int n=p.v.size();
    V seen(n),taken(d.m),from(d.m,-1),trace;
    int v0=-1;
    for(int i=0;i<n;i++){
        auto h=p.v[i];assert(h.next>=0&&h.next<n);assert(!seen[h.next]++);
        int w=0,s=0;
        for(int id:{h.l,h.r}){
            int u=0;
            for(int j=id;j>=0;j=p.e.at(j).next){
                assert(!taken.at(j)++);
                if(p.mark==j)v0=i;
                int len=d.dict.at(p.e[j].word).size();
                s+=len;++u;++w;
            }
            if(id==h.l){result.d+=u;result.ul+=u==1;}
            else{result.a+=u;result.ur+=u==1;}
        }
        assert(w);result.m+=w;result.n+=s;
        result.small8+=s<=8;result.small16+=s<=16;result.small32+=s<=32;
        result.longest=std::max<L>(result.longest,s);result.eps+=h.l<0||h.r<0;
    }
    assert(v0>=0);
    // Recover every cycle, even unmarked ones, using the independent
    // order of true local minima for assigning their dense identities.
    V label(d.m,-1),pred(d.m);
    for(int i=0;i<d.m;i++)pred[g.dst[i]]=i;
    int next=0;
    for(int i=0;i<d.m;i++)if(i<=pred[i]&&i<=g.dst[i])label[i]=next++;
    assert(next==n);
    V origin(n,-1);
    for(int i=0;i<d.m;i++)if(label[i]>=0)origin[label[i]]=i;
    for(int i=0;i<n;i++){
        auto h=p.v[i];int v=origin[i];V l;
        for(int j=h.l;j>=0;j=p.e[j].next)l.push_back(j);
        for(auto it=l.rbegin();it!=l.rend();++it){
            v=pred[v];assert(g.word[v]==p.e[*it].word&&v>g.dst[v]);from[*it]=v;
        }
        v=origin[i];
        for(int j=h.r;j>=0;j=p.e[j].next){
            assert(g.word[v]==p.e[j].word&&g.dst[v]>=v);from[j]=v;v=g.dst[v];
        }
        assert(v>=g.dst[v]);
        int target=h.next,j=p.v[target].l;
        if(j>=0)assert(from[j]<0||from[j]==v);
        while(j>=0){
            assert(v>g.dst[v]&&g.word[v]==p.e[j].word);if(from[j]!=-1)assert(from[j]==v);from[j]=v;
            v=g.dst[v];j=p.e[j].next;
        }
        assert(v==origin[target]);
    }
    int x=v0,at=-1;
    do {
        auto h=p.v.at(x);
        for(int id:{h.l,h.r})for(int j=id;j>=0;j=p.e[j].next){
            if(p.mark==j)at=trace.size();
            trace.push_back(j);
        }
        x=h.next;
    }while(x!=v0);
    assert(at>=0);std::rotate(trace.begin(),trace.begin()+at,trace.end());
    int y=d.mark;
    for(int&j:trace){
        assert(from[j]==y&&p.e[j].word==g.word[y]);j=p.e[j].word;y=g.dst[y];
    }
    assert(y==d.mark);return trace;
}
void verify(const Data&d,const V&t,const Bytes&raw,U k){
    assert(int(t.size())==d.m);
    Bytes out,v;
    for(int j:t){
        auto&b=d.dict.at(j);out.insert(out.end(),b.rbegin(),b.rend());
    }
    assert(int(out.size())==d.n);
    int h=0,z=-1;
    for(auto i=out.rbegin();i!=out.rend();++i){
        int a=*i;
        if(h==4){v.insert(v.end(),a,z);z=-1;h=0;}
        else{v.push_back(a);h=a==z?h+1:1;z=a;}
    }
    assert(h!=4&&v.size()+4==raw.size());
    assert(std::equal(v.begin(),v.end(),raw.begin()+4)&&crc(v)==k);
}
int main(int argc,char**argv){
    assert(argc>=3);
    std::cout<<"block,m,bands,valleys,peaks,rise,fall,self,mixed,live,capacity,D,A,D1,A1,s8,s16,s32,largest,n";
    for(int j=0;j<8;j++)std::cout<<",g"<<j<<",v"<<j<<",one"<<j<<",wide"<<j;
    std::cout<<'\n';
    for(int i=0;i<(argc==4?atoi(argv[3]):431);i++){
        U k=key(argv[1],i);
        if(!std::filesystem::exists(argv[2]+std::string("/")+std::to_string(k)+".bands"))continue;
        auto d=Data::load(argv[2],k);
        Sweep v(d);Aud a(d.bands.size());Program p;v.emit(d,p,a);
        Sum z;auto t=evaluate(d,p,Truth(d),z);verify(d,t,file(stem(argv[1],i)+".block"),k);
        assert(z.n==d.n&&z.m==d.m&&a.closed==d.m&&a.self==0);
        std::cout<<i<<','<<d.m<<','<<d.bands.size()<<','<<a.valley<<','<<a.peak<<','<<a.rise<<','<<a.fall<<','<<a.self<<','<<a.mixed<<','<<a.peak_live<<','<<a.capacity<<','<<z.d<<','<<z.a<<','<<z.ul<<','<<z.ur<<','<<z.small8<<','<<z.small16<<','<<z.small32<<','<<z.longest<<','<<z.n;
        for(auto&u:a.tr)std::cout<<','<<u.change<<','<<u.vec8<<','<<u.one<<','<<u.wide;
        std::cout<<'\n';
    }
    return 0;
}
