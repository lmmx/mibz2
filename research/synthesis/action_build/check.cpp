#include "fill.hpp"
#include "../operands/state.hpp"
using namespace receipt;
namespace act=actions;
int main(int argc,char **argv){
    if(argc!=2)return 2;
    I books=0;
    auto compiler=make_unique<act::Compiler>();
    auto dict=make_unique<act::Dictionary>();
    auto formed=make_unique<act::Compiled>();
    cout<<"block,book,method,h,bits,words,miss,slots,tables,keys,pairs,atoms,patches\n";
    visit(argv[1],cin,[&](const Header &h){
        for(int g=0;g<int(h.t.size());g++){
            auto &r=h.t[g];if(r.lut.empty())continue;
            Y l(r.lengths.begin(),r.lengths.end());
            act::Codes c;c.set(l.data(),l.size());books++;
            for(int mode=0;mode<2;mode++){
                int top=compiler->match(c,mode);
                compiler->make(c,*formed,*dict);
                auto &t=compiler->tree;
                Ceiling z(r,top);
                for(int b=0;b<2;b++)assert(z.compact[b]==t.cols[b]);
                Accounting acc;acc.fit(z);
                int steps=0,repairs=0,atoms=0;
                for(int v=0;v<int(z.t.size());v++){
                    int d=z.t[v].depth;
                    repairs+=d>=7;
                    if(z.t[v].height>7)assert(z.t[v].by[7]<z.t[v].weight);
                }
                for(int j=0;j<c.n;j++)if(c.len[j]<=top&&c.symbol[j]!=c.eob)atoms+=min(7,c.len[j]);
                for(int a=0;a<2;a++){
                    for(int origin=0;origin<int(z.t.size());origin++){
                        auto &p=z.t[origin];if(p.bit>=0&&a!=p.bit)continue;
                        int u=-1;
                        // Identify each public prefix by depth and leftmost surviving leaf.
                        for(int j=0;j<c.open[p.depth];j++){
                            int i=c.layer[p.depth]+j;
                            if(t.t[i].count&&t.t[i].lo==p.lo){u=i;break;}
                        }
                        assert(u>=0);
                        int state=t.t[u].id;
                        int s=state+128*a;
                        assert(formed->depth[s]==p.depth&&dict->base[s]==p.lo);
                        for(int key=0;key<128;key++){
                            auto e=descent(z,origin,key);
                            int addr=key+128*a;
                            auto &row=formed->row[addr];
                            Byte tok[16],out[16];
                            memcpy(tok,&row.token,16);
                            memcpy(out,&row.next,16);
                            int k=tok[state&15],v=out[state&15];
                            assert(formed->counts[k]==e.hits);
                            assert(formed->count(U(k)*0x0101010101010101ULL)==8*e.hits);
                            U w=dict->lookup<false>(s,k);
                            assert(int(w>>56)==e.hits&&_bzhi_u64(w,8*e.hits)==e.value);
                            if(e.exit==-1)assert(v==128);
                            else{
                                int q=v+128*(key&1);
                                assert(v<128&&formed->depth[q]==z.t[e.exit].depth&&dict->base[q]==z.t[e.exit].lo);
                            }
                            steps++;
                        }
                    }
                }
                int miss=0,bits=0,n=0;
                for(int i=0;i<h.size();i++)if(h.sel[i/50]==g){
                    int d=r.lengths[h.symbol[i]];
                    miss+=h.symbol[i]==h.eob||d>top;
                    bits+=d;n++;
                }
                auto &dist=compiler->dist;
                cout<<h.index<<','<<g<<','<<mode<<','<<top<<','<<bits<<','<<n<<','<<miss<<','
                    <<(t.cols[0]+t.cols[1])<<','<<dict->n<<','<<dict->n*8*act::Needs::size(dist.blocks)
                    <<','<<steps<<','<<atoms<<','<<repairs<<'\n';
            }
        }
    });
    assert(books==1606);
}
