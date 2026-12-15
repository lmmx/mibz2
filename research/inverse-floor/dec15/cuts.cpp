// Reference ablation of the geometric guarantee, in the actual retained coordinate.
#define RULER_TEST
#include "ruler.cpp"
struct Cut {
    Graph g;
    V<u> ordinal;
    V<b> anchor;
    V<u> grp[5];
    void prepare(){
        ordinal.resize(g.m);
        anchor.assign(g.m,0);
        for(auto &v:g.q) for(u i=0;i<v.size();i++) ordinal[v[i]]=i;
        for(u i=0;i<96;i++)anchor[(g.root+i*g.m/96)%g.m]=1;
        for(u mode=0;mode<5;mode++){
            auto& idx=grp[mode]; idx.resize(g.m);
            for(auto [lo,h]:g.bands){
                u at=lo;
                for(u j=lo;j<h;j++){
                    auto ord=ordinal[j];
                    if(j>lo&&(
                        (mode>=1&&ord!=ordinal[j-1]+1)||
                        ((mode==2||mode==4)&&g.next[j]>>16!=g.next[j-1]>>16)||
                        ((mode==3||mode==4)&&ord/1008!=ordinal[j-1]/1008)))at=j;
                    idx[j]=at;
                }
            }
        }
    }
    void pay(u id,u source,u target,u step){
        auto &s=grp[source],&t=grp[target];
        u lit=0,full=0,common=0,inrange=0,veto=0,used=0,parts=0;
        V<b> join(g.m,0);
        for(u i=0;i<g.m;){
            u j=i+1;while(j<g.m&&s[j]==s[i])j++;
            if(g.size(i)==1){
                parts++;lit+=j-i;
                for(u x=i;x+step<=j;x+=step){
                    full+=step;
                    auto y=g.next[x],z=g.next[x+step-1];
                    if(t[y]!=t[z]||g.size(y)!=1)continue;
                    common+=step;
                    if((u(g.at(x,0))-43)>=64||(u(g.at(y,0))-43)>=64)continue;
                    inrange+=step;
                    for(u p=x;p<x+step;p++){
                        auto q=g.next[p];
                        if(anchor[q])veto++;else join[p]=1;
                    }
                }
            }
            i=j;
        }
        u x=g.root,total=0;
        do{
            if(join[x]){x=g.next[x];assert(!anchor[x]);used++;total++;}
            x=g.next[x];total++;
            assert(total<=g.m);
        }while(x!=g.root);
        assert(total==g.m);
        std::cout<<id;
        for(u a:{source,target,step,g.m,parts,lit,full,common,inrange,veto,used})std::cout<<'\t'<<a;
        std::cout<<'\n';
    }
    void run(u id,const Block&z,const Lap&l){
        if(z.n<100000)return;
        g.build(z,l,16);prepare();
        for(u x:{0,1,2,3,4}){
            for(u y:{0,1,2,3,4})pay(id,x,y,8);
        }
        for(u n:{1,2,4,16,32})pay(id,4,4,n);
    }
};
int main(int argc,char**argv){
    assert(argc==2);
    std::cout<<"id\tsource\ttarget\tstep\tm\tparts\tlit\tfull\tcommon\tinrange\tveto\tused\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){Cut().run(i,z,l);});
}
