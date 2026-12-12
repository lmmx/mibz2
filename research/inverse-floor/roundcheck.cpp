#include "sandwich.hpp"
using namespace sandwich;
struct Check {
    // Build a second eligibility oracle without the run index or
    // propagation from shared intervals. Classify all suffixes in
    // nondecreasing distance to the nearest following reset.
    V<u> lf,depth,freq,seq,tag,sizes;
    Widths w;
    void direct(const Block&z,const Lap&l,u a){
        lf.resize(z.n);
        for(u x=0;x<z.n;x++)lf[l.psi[x]]=x;
        depth.resize(z.n);
        for(u y=0;y<a;y++){
            u i=y,d=0;
            do{i=lf[i];depth[i]=++d;}while(i>=a);
        }
        u hi=*std::max_element(depth.begin(),depth.end());
        freq.assign(hi+1,0);for(u d:depth)freq[d]++;
        std::exclusive_scan(freq.begin(),freq.end(),freq.begin(),0u);
        seq.resize(z.n);
        for(u x=0;x<z.n;x++)seq[freq[depth[x]]++]=x;
        tag.resize(z.n);sizes.assign(1,0);
        u letter=~0u,child=~0u;
        for(auto i:seq){
            auto j=l.psi[i],c=j<a?0:tag[j];
            if(letter!=z.l[j]||child!=c){
                sizes.push_back(0);letter=z.l[j];child=c;
            }
            tag[i]=sizes.size()-1;
            if(i>=a)sizes.back()++;
        }
        w.budget.resize(z.n);for(u x=0;x<z.n;x++)w.budget[x]=x<a?~0u:sizes[tag[x]];
    }
    Dual d;ScaledDual<2> verify;Lattice adj;
    std::ifstream witness,graph;
    Bracket b;
    Bytes flag,side;
    u changed=0,splits=0,dual=0,count=0;
    void run(u i,const Block&z,const Lap&l){
        u a=(z.n+39)/40;direct(z,l,a);
        // Establish the global bound directly, without price 3,
        // price 4, a restricted graph or a lookup of chosen moves.
        verify.load(w,1,z.l,l.psi,a);
        auto v=verify.solve(7);verify.verify(w,1,z.l,l.psi,v);dual+=v.cost;
        // Expand the positions already fixed at price three and the
        // small supplied correction onto the raw ranks.
        d.load(w,1,z.l,l.psi,a);
        auto r=d.solve(3);d.verify(w,1,z.l,l.psi,r);adj.solve(d);
        b.read(graph);assert(b.f.block==i);flag.resize(b.f.m);
        witness.read((char*)flag.data(),flag.size());assert(witness);
        for(u j=0;j<flag.size();j++){
            auto x=b.terms[j].rank;
            assert(flag[j]<=1&&x>=a&&x<z.n&&w.budget[x]>1&&!adj.side[x]);
            adj.side[x]=flag[j];
        }
        u total=0,cuts=0,moved=0;
        auto take=[&](u x){return w.budget[x]>1&&!adj.side[x];};
        for(u x=0;x<z.n;x++){
            if(take(x)){total++;assert(x<a||take(l.psi[x]));}
            else assert(x>=a);
            if(x>a)cuts+=take(x)!=take(x-1)&&z.l[x]==z.l[x-1];
            moved+=adj.side[x]!=0;
        }
        assert(total+moved==verify.full&&2*moved+7*cuts>=v.cost);
        count+=total;changed+=moved;splits+=cuts;
        std::cout<<i<<'\t'<<total<<'\t'<<moved<<'\t'<<cuts<<'\t'<<v.cost<<'\n';
    }
};
int main(int argc,char**argv){
    assert(argc==4);Check q;q.graph.open(argv[2],std::ios::binary);q.witness.open(argv[3],std::ios::binary);
    std::cout<<"i\tlive\tmoved\tcuts\tdual\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){q.run(i,z,l);});
    assert(q.witness.peek()==EOF&&q.graph.peek()==EOF);
    u max_loss=(q.count+q.changed)/100;
    u need=(q.dual-2*max_loss+6)/7;
    std::cerr<<"eligible "<<q.count+q.changed<<" coverage "<<q.count<<" loss "<<q.changed<<" cap "<<max_loss<<'\n';
    std::cerr<<"dual 2*removed+7*cuts >= "<<q.dual<<" lower "<<need<<" attained "<<q.splits<<'\n';
    assert(q.changed<=max_loss&&need==q.splits);
}
