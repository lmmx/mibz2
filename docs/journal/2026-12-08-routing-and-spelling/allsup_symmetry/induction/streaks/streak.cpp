// Build via run.py, which adds the batched shadow to the scalar oracle.
#define main prior_main
#include "lane_reuse.cpp"
#undef main
using namespace std;
int main(int argc,char** argv) {
    int block=0;
    cout<<"block,crc,m,steps,rules,short_rules,bands,ties,batches,singles,max_batch,wrapped,rotations,rotated_ties,direct_sets,strict_x,strict_y,phases_x,phases_y,rotations_x,rotations_y,single_x,single_y,combined,strict_wrapped,strict_reentry\n";
    for(int i=1;i<argc;++i) {
        ifstream src(argv[i],ios::binary);assert(src);
        vector<Byte> data((istreambuf_iterator<char>(src)),{});
        Reader in{data,0};uint64_t win=0;
        while(in.bit+48<data.size()*8) {
            win=((win<<1)|in.read(1))&0xffffffffffffULL;
            if(win!=0x314159265359ULL)continue;
            Column c;
            try{c=unpack(in);}catch(Incomplete&){break;}
            win=0;if(c.n<65536)continue;
            checked_bytes(c);
            Graph g(c);
            auto& d=g.dict;
            cout<<++block<<','<<c.crc<<','<<g.m<<','<<d.steps<<','<<d.rules<<','<<d.short_rules
                <<','<<d.bands<<','<<d.ties<<','<<d.batches<<','<<d.singles<<','<<d.max_batch
                <<','<<d.wrapped<<','<<d.rotations<<','<<d.rotated_ties<<','<<d.direct_sets
                <<','<<d.strict_steps[0]<<','<<d.strict_steps[1]
                <<','<<d.strict_phases[0]<<','<<d.strict_phases[1]
                <<','<<d.strict_rotations[0]<<','<<d.strict_rotations[1]
                <<','<<d.strict_single[0]<<','<<d.strict_single[1]<<','<<d.combined
                <<','<<d.strict_wrapped<<','<<d.strict_reentry<<'\n';
        }
    }
    return !block;
}
