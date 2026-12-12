#include "cross.hpp"
using namespace cut;
struct Result{
    // All leaves begun or completed in the low byte. Retain the first
    // completion by *offset* in the subtree of the entry state.
    array<int,K>x{};int count=0,at=0;bool end=false;
    bool operator==(const Result&z)const{
        return x==z.x&&count==z.count&&at==z.at&&end==z.end;
    }
};
struct Labels {
    const Model&m;V order,pos,start;
    explicit Labels(const Model&r):m(r){
        pos.resize(m.t.end()+1);start.resize(m.depth.size());add(0);
        assert(order.size()==pos.size());
        for(U j=1;j<order.size();j++){
            int x=order[j-1],y=order[j];
            assert(m.t.lengths[x]<=m.t.lengths[y]);
            assert(m.t.lengths[x]!=m.t.lengths[y]||x<y);
        }
    }
    void add(int s){
        if(s<0){pos[~s]=order.size();order.push_back(~s);return;}
        start[s]=order.size();for(auto j:m.f.child[s])add(j);
    }
    Result eval(int s,int b)const{
        Result v;v.at=-m.depth[s];int state=s;
        for(int j=0;j<K;j++){
            state=m.f.child[state][(b>>(K-j-1))&1];
            if(state<0){
                int y=~state;
                v.x[v.count]=v.count?y:pos[y]-start[s];
                ++v.count;v.at=j+1;state=0;
                if(y==m.t.end()){v.end=true;break;}
            }
        }
        return v;
    }
};
int main(int argc,char**argv){
    assert(argc>=2);
    L n=0,tree=0,pair=0,seen=0,reuse=0,first=0,later=0,delta=0,left=0,deep=0;
    for(int i=0;i<(argc>2?atoi(argv[2]):431);i++){
        Block b(argv[1],i);V mass(b.trees.size());
        for(int j=0;j<int(b.code.size());j++)mass[b.which.at(j/50)]++;
        for(int j=0;j<int(b.trees.size());++j)if(mass[j]){
            Model m(b.trees[j]);Low z(m);Labels l(m);++tree;
            std::map<std::pair<int,int>,int> ref;
            for(int a=0;a<int(m.depth.size());a++){
                auto r=z.r[a+1];auto it=ref.emplace(std::pair<int,int>(r.z,r.a0),a);
                int v=it.first->second;
                ++n;if(a!=v)++pair;
                if(m.depth[a]!=m.depth[v])++deep;
                for(int y=0;y<N;y++){
                    auto x=l.eval(a,y);auto h=l.eval(v,y);++seen;
                    assert(x==h);
                    if(v==a)continue;
                    ++reuse;
                    if(x.count){
                        ++first;later+=x.count-1;
                        int i0=l.start[a]+x.x[0],i1=l.start[v]+h.x[0];
                        assert(i0>=0&&i0<int(l.order.size())&&i1>=0&&i1<int(l.order.size()));
                        if(l.order[i0]!=l.order[i1])++delta;
                    }else ++left;
                }
            }
        }
    }
    std::cout<<"trees "<<tree<<" internal "<<n<<" merged "<<pair<<" unequalDepth "<<deep
             <<" state_byte "<<seen<<" inherited "<<reuse<<" first "<<first<<" changed "<<delta<<" later "<<later<<" none "<<left<<'\n';
}
