#include "../couples/tiny.hpp"
using namespace adjacent;
struct Lines {
    int prev=-1,n=0,lines=0;
    void visit(int j){n++;lines+=j/16!=prev;prev=j/16;}
};
struct Trial {
    const Data& d;
    int root=-1,m,n=0;
    vector<int> name,source,edge,code;
    std::array<int,256> start{};
    Trial(const Data& d):d(d),m(d.m),name(m),source(m,-1),edge(m),code(m){
        for(auto a:d.letters)start[a]++;
        std::exclusive_scan(start.begin(),start.end(),start.begin(),0);
        auto p=start;
        for(int i=0;i<m;i++)name[i]=p[d.letters[i]]++;
        root=name[d.mark];
        int t=0;
        for(auto b:d.bands){
            for(int s=b.source;t<b.end;t++,s++){
                int v=name[s];
                assert(source[s]<0&&s<m);
                source[s]=t;
                edge[v]=t;code[v]=b.code;
                assert(b.code<2048);
                if(b.code<256)assert(t>=start[b.code]&&(b.code==255||t<start[b.code+1]));
            }
        }
        assert(t==m);
    }
    void solve(int id,bool chron,int grid){
        auto pos=start;
        vector<int> links(m,-1),words(m,-1),by(m,-1),consumed(m,0),in(m,0);
        int elect=0,offered=0,self=0,same=0,asc=0,stale=0;
        int nb=d.bands.size();
        for(int i=0;i<nb;i++)by[d.bands[i].source]=i;
        int x=0;
        Lines stores,names,reads;
        for(int j=0;j<nb;j++){
            int i=chron?by[x]:j;
            auto b=d.bands[i];
            int l=i?d.bands[i-1].end:0,r=b.end,a=b.code;
            int lim=(a>=16&&a<127)?(chron?std::clamp(pos[a],l,r):r):l;
            for(int t=l,s=b.source;t<r;t++,s++,x++){
                names.visit(s);
                int p=chron?pos[d.letters[s]]++:name[s];
                stores.visit(p);
                assert(links[p]==-1&&edge[p]==t&&name[s]==p&&source[s]==t);
                int w=a,to=t;
                if(a>=16&&a<127){
                    offered++;self+=p==t;
                    if(t<lim){
                        reads.visit(t);
                        assert(!chron||links[t]!=-1);
                        if(links[t]>=0 && words[t]<(chron?128:a) && (t-root)%grid){
                            w=a*128+words[t];to=links[t];
                            same+=a==words[t];asc+=a<words[t];
                            elect++;
                            assert(!consumed[t]++);
                        }
                    } else if(links[t]>=0){
                        stale++;
                    }
                }
                words[p]=w;links[p]=to;
            }
        }
        assert(x==m&&!consumed[root]);
        for(int p=0;p<m;p++){
            int t=edge[p],a=code[p];
            if(words[p]>=2048){
                assert(consumed[t]&&!consumed[p]&&words[t]<128);
                assert(a*128+code[t]==words[p]&&links[p]==edge[t]);
            }else assert(a==words[p]&&links[p]==t);
            if(!consumed[p])in[links[p]]++;
        }
        for(int p=0;p<m;p++)assert(consumed[p]+in[p]==1);
        if(id>=0)std::cout<<id<<","<<m<<","<<root<<","<<chron<<","<<elect<<","<<same<<","<<asc<<","<<offered<<","<<reads.n<<","<<reads.lines<<","<<names.lines<<","<<stores.lines<<","<<stale<<","<<self<<"\n";
    }
};
int main(int ac,char**av){
    if(ac==1){
        tiny([](const Data&d,Colour f,int k,bool){
            auto c=d;
            for(auto&v:c.letters)v+=16;
            for(auto&b:c.bands)b.code+=16;
            for(bool chron:{true,false})Trial(c).solve(-1,chron,f.h*k);
        });return 0;
    }
    assert(ac==3);
    std::cout<<"id,m,mark,chron,n,same,rise,offered,reads,read_lines,name_lines,store_lines,stale,self\n";
    for(int i=0;i<431;i++){
        auto h=key(av[1],i);
        if(!std::filesystem::exists(std::string(av[2])+"/"+std::to_string(h)+".bands"))continue;
        auto d=Data::load(av[2],h);
        Trial a(d);
        a.solve(i,false,512);a.solve(i,true,512);
    }
}
