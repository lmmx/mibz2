// Use incident wires and the current colours in one or more sweeps.
// A slow oracle for local decisions without a graph solver.
#define main original_cut_main
#include "cut.cpp"
#undef main
int main(int argc,char** argv){
    assert(argc==2);
    std::cout<<"block,seed,pass,short,thick,ports,objective,visits,changes\n";
    for(int b=0;b<431;++b){
        auto c=read(stem(argv[1],b));
        if(c.n<65536)continue;
        const auto& r=c.runs;int n=int(r.size());
        vector<int> ord(n);std::iota(ord.begin(),ord.end(),0);
        std::sort(ord.begin(),ord.end(),[&](int i,int j){return r[i].dest<r[j].dest;});
        vector<vector<std::pair<int,int>>> nbr(n);
        int j=0;
        for(int i=0;i<n;++i){
            int end=r[i].source+r[i].len;
            for(int x=r[i].source;x<end;){
                int v=ord[j],h=r[v].dest+r[v].len;
                int w=std::min(end,h)-x;
                if(v!=i){nbr[i].emplace_back(v,w);nbr[v].emplace_back(i,w);}
                x+=w;if(x==h)++j;
            }
        }
        for(int seed:{4,8,16}){
            vector<int> colour(n);
            for(int i=0;i<n;++i)colour[i]=r[i].len>seed;
            int visits=0,changes=0;
            for(int it=0;it<=3;++it){
                Price q;
                for(int i=0;i<n;++i){
                    if(it){
                        int gain=r[i].len-16;
                        for(auto [v,w]:nbr[i]) {gain+=8*w*(2*colour[v]-1);++visits;}
                        if(gain && colour[i]!=(gain>0)){++changes;colour[i]=gain>0;}
                    }
                    if(colour[i]) ++q.t;else q.s+=r[i].len;
                }
                for(int i=0;i<n;++i)if(colour[i])
                    for(auto [v,w]:nbr[i])if(!colour[v])q.p+=w;
                assert(q.p%2==0);q.p/=2;
                std::cout<<b<<','<<seed<<','<<it<<','<<q.s<<','<<q.t<<','<<q.p<<','<<q.val(16)<<','<<visits<<','<<changes<<'\n';
            }
        }
    }
}
