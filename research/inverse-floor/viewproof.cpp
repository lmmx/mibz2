#include "views.hpp"
using namespace views;
using namespace probeproof;
struct Starts{
    Tags tags;
    V<u> rank,length;
    void build(const Block&z,const Lap&l,samegaps::Ledger&s){
        tags.build(z,l);
        rank.resize(z.n);length.assign(z.n,0);
        for(u x=0;x<z.n;x++)rank[l.when[x]]=x;
        auto&b=s.shape.reset;
        for(u j=0;j+1<b.size();j++)length[rank[b[j]]]=b[j+1]-b[j];
    }
};
struct Check{
    Target a,b0;
    Starts left,right;
    Mutation ex;
    samegaps::Ledger s,t;
    V<u> turn;
    Prices counts[4];
    u n=0,disagree=0;
    void run(u i,const Block&z,const Lap&l,const Bytes&data,const V<Certificate>&file,u k){
        if(file.empty())return;
        a.compute(z,l);s.bind(z,l);left.build(z,l,s);ex.start(z,data);
        auto src=a.fields(l);
        for(u j=0;j<4;j++)counts[j].reset(src[j].n);
        for(auto&r:file){
            n++;ex.change(z,l,r,data);
            auto&y=ex.other;auto&q=ex.one;
            b0.compute(y,q);t.bind(y,q);right.build(y,q,t);
            auto dst=b0.fields(q);
            for(u j=0;j<4;j++)assert(src[j].n==dst[j].n);
            turn.resize(z.n);std::iota(turn.begin(),turn.end(),0u);
            for(auto&h:ex.active){
                assert(left.tags.agreement(h,k)==k);
                assert(Profile::of(h,l,s).spelling);
                std::swap(turn[h.x],turn[h.x+1]);
            }
            assert(left.length==right.length);
            u total=0,bad=0,fields=0;
            for(u x=0;x<z.n;x++){
                assert(q.psi[x]==turn[l.psi[x]]);
                u u0=l.when[x],u1=q.when[x],d=left.length[x];
                assert(left.tags.tag[u0]==right.tags.tag[u1]);
                if(d){
                    assert(u0+d<=z.n&&u1+d<=z.n);
                    auto p=left.tags.tag.data()+u0,w=right.tags.tag.data()+u1;
                    // Each reset interval is either a named word
                    // or an entire literal gap. Even in the latter, a
                    // short thick sub-run may move internally.
                    auto named=[=](const u*h){
                        return d>=8&&std::all_of(h,h+d,[](u t){return t&256;});
                    };
                    if(std::memcmp(p,w,4*d)){
                        assert(!named(p)&&!named(w));
                        for(u h=0;h<d;h++)if(p[h]!=w[h]){
                            if(!bad)std::cerr<<"mismatch block "<<i<<" group "<<r.group<<" rank "<<x<<" length "<<d
                                 <<" offset "<<h<<" tags "<<p[h]<<' '<<w[h]<<" xor "<<(p[h]^w[h])<<'\n';
                            assert((p[h]^w[h])==256&&h>=k+1);
                            fields|=p[h]^w[h];bad++;
                        }
                    }
                    total+=d;
                }
            }
            assert(total==z.n&&a.c.names==b0.c.names&&a.c.uses==b0.c.uses);
            // Report every full-word mismatch separately. Check all
            // requested local annotations independently of atom length.
            if(bad){disagree++;std::cerr<<"different positions "<<bad<<" xor-fields "<<fields<<'\n';}
            // Verify the repeated lookahead at the switch targets too.
            for(auto&h:ex.active)for(u x:{h.x,h.x+1}){
                u z0=x,z1=x;
                for(u j=0;j<k;j++){
                    assert(left.tags.tag[l.when[z0]]==right.tags.tag[q.when[z1]]);
                    z0=l.psi[z0];z1=q.psi[z1];
                }
            }
            std::cout<<k<<'\t'<<i<<'\t'<<r.group<<'\t'<<ex.lo<<'\t'<<ex.hi<<'\t'
                     <<ex.flips<<'\t'<<s.shape.reset.size()-1<<'\t'<<bad<<'\t'<<fields;
            for(u j=0;j<4;j++)counts[j].add(src[j].v,dst[j].v,src[j].n,&std::cout);
            std::cout<<'\n';
        }
        std::cout.flush();
    }
};
int main(int argc,char**argv){
    assert(argc==4);
    u depth=std::stoul(argv[3]);
    auto f=probeproof::load(argv[2]);Check v;
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&data){
        v.run(i,z,l,data,f[i],depth);
    });
    std::cerr<<"checked "<<v.n<<" certificates for depth "<<depth<<" with "<<v.disagree<<" full annotation exceptions"<<'\n';
}
