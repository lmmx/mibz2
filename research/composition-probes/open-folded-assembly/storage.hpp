// Explicit modeled addresses. One worker, 1024 sets x four ways x 64 bytes.
#include <fstream>
#include <string>
#include <cstdint>
#include <map>
using U64=std::uint64_t;
enum Cost { EDGE,DICT,FLAGS,PROBE,PUBLISH,INIT,SLAB_WRITE,FLUSH_READ,
    FLUSH_WRITE,TAIL_READ,TAIL_WRITE,MAP_WRITE,MAP_READ,DESC_WRITE,DESC_READ,
    ASSEMBLY,DONOR,ASM_SCAN,DONOR_SCAN,OUTPUT,CRC,N_COST };
const char* names[]={"edge","dictionary","flags","probe","publication","initialise",
    "slab_write","flush_read","flush_write","tail_read","tail_write","mapping_write",
    "mapping_read","descriptor_write","descriptor_read","assembly_read","donor_read","assembly_scan","donor_scan","output_write","crc_read"};
constexpr U64 region(int n) { return U64(n)<<32; }
struct Memory {
    array<array<U64,4>,1024> sets{};
    array<U64,N_COST> fills{},touches{};
    U64 total()const { return std::accumulate(fills.begin(),fills.end(),U64(0)); }
    void touch(Cost k,U64 addr,int n) {
        if (!n) return;
        for(U64 line=addr/64,last=(addr+n-1)/64;line<=last;++line) {
            ++touches[k]; auto& ways=sets[line%1024]; U64 incoming=line+1; bool hit=false;
            for(auto& v:ways) { bool eq=v==line+1;std::swap(incoming,v);if(eq){hit=true;break;} }
            fills[k]+=!hit;
        }
    }
    void word(const Dictionary& d,int x) {
        int h=d.code[x];auto& e=d.entries[h];
        touch(DICT,region(1)+h,1);touch(DICT,region(2)+h*16,16);
        if(e.off>=0)touch(DICT,region(3)+e.off,e.bytes.size());
    }
};
struct Piece { int src,off,len,copy; };
static_assert(sizeof(Piece)==16);
struct Storage {
    Memory& mem; bool folded;
    array<vector<Byte>,A> packed;
    array<vector<int>,A> chunks;
    array<vector<Piece>,A> pieces;
    array<int,A> logical{},tail{},slot{};
    int next_chunk=0,next_tail=0;
    U64 copies=0,later=0,cross_slab=0,peak_bytes=0;
    Storage(Memory& m,bool f):mem(m),folded(f) {tail.fill(-1);mem.touch(INIT,region(7),16*16);}
    U64 map_addr(int seg,int idx) {return region(8)+seg*4096+idx*4;}
    U64 piece_addr(int seg,int idx) {return region(9)+seg*1024*1024+idx*16;}
    void flush(int seg) {
        mem.touch(FLUSH_READ,region(4)+slot[seg]*4096,4096);
        mem.touch(FLUSH_WRITE,region(5)+next_chunk*4096,4096);
        mem.touch(MAP_WRITE,region(7)+seg*16,16);
        mem.touch(MAP_WRITE,region(10)+next_chunk*2,2);
        if(!chunks[seg].empty())mem.touch(MAP_WRITE,region(10)+chunks[seg].back()*2,2);
        if(folded)mem.touch(MAP_WRITE,map_addr(seg,chunks[seg].size()),4);
        chunks[seg].push_back(next_chunk++);
    }
    void append(int seg,int row,const Graph& g) {
        int begin=packed[seg].size(),n=g.len[row],off=begin%4096;
        int left=n;
        if(n<=16 && off<=4080) {
            mem.touch(SLAB_WRITE,region(4)+slot[seg]*4096+off,16);
            if(off+n==4096)flush(seg);
        } else while(left) {
            int z=std::min(left,4096-off);
            mem.touch(SLAB_WRITE,region(4)+slot[seg]*4096+off,z);
            left-=z;off+=z;
            if(off==4096){flush(seg);off=0;}
        }
        packed[seg].insert(packed[seg].end(),g.text.begin()+g.pos[row],g.text.begin()+g.pos[row]+n);
        if(folded) {
            auto& v=pieces[seg];
            if(v.empty()||v.back().copy) v.push_back({seg,begin,n,0}); else v.back().len+=n;
            mem.touch(DESC_WRITE,piece_addr(seg,v.size()-1),16);
        }
        logical[seg]+=n;
    }
    void copy(int seg,int src,int off,int n) {
        assert(folded&&off>=0&&off+n<=int(packed[src].size()));
        pieces[seg].push_back({src,off,n,1});logical[seg]+=n;++copies;
        mem.touch(DESC_WRITE,piece_addr(seg,pieces[seg].size()-1),16);
    }
    void finish(int seg) {
        assert(tail[seg]<0);int n=packed[seg].size()%4096;
        tail[seg]=next_tail;next_tail+=n;
        mem.touch(TAIL_READ,region(4)+slot[seg]*4096,n);
        mem.touch(TAIL_WRITE,region(6)+tail[seg],n);
        mem.touch(MAP_WRITE,region(7)+seg*16,16);
    }
    std::pair<U64,int> locate(int src,int off,int remaining) {
        int idx=off/4096,local=off%4096;
        if(idx>=int(chunks[src].size())) {
            mem.touch(MAP_READ,region(7)+src*16,16);
            return {region(6)+tail[src]+local,std::min(remaining,int(packed[src].size())-off)};
        }
        int stop=idx+1;
        if(folded)mem.touch(MAP_READ,map_addr(src,idx),4);
        else mem.touch(MAP_READ,region(10)+chunks[src][idx]*2,2);
        while(stop<int(chunks[src].size())) {
            if(folded)mem.touch(MAP_READ,map_addr(src,stop),4);
            else mem.touch(MAP_READ,region(10)+chunks[src][stop]*2,2);
            if(chunks[src][stop]!=chunks[src][stop-1]+1)break;
            ++stop;
        }
        return {region(5)+chunks[src][idx]*4096+local,std::min(remaining,(stop-idx)*4096-local)};
    }
    vector<Piece> slices(const vector<int>& order) {
        vector<Piece> out;
        for(int seg:order) {
            mem.touch(MAP_READ,region(7)+seg*16,16);
            vector<Piece> v=folded?pieces[seg]:vector<Piece>{{seg,0,int(packed[seg].size()),0}};
            for(int i=0;i<int(v.size());++i) {
                auto p=v[i]; if(folded)mem.touch(DESC_READ,piece_addr(seg,i),16);
                if(p.copy) {cross_slab+=p.off/4096!=(p.off+p.len-1)/4096;}
                while(p.len) {
                    auto [addr,take]=locate(p.src,p.off,p.len);
                    // Consumption is priced by assemble(), interleaved with final output/CRC.
                    out.push_back({p.src,p.off,take,p.copy});p.off+=take;p.len-=take;
                    (void)addr;
                }
            }
        }
        return out;
    }
    void assemble(const vector<int>& order,const Graph& g,unsigned crc,std::ofstream& binary) {
        // slices() must not pre-touch future mapping state. Generate slices using a
        // disposable cache, then replay metadata immediately around each read below.
        Memory saved=mem;auto ps=slices(order);mem=saved;
        vector<Byte> audit;int produced=0,crc_pos=0,run=0,last=-1;
        for(int seg:order) {
            mem.touch(MAP_READ,region(7)+seg*16,16);
            auto v=folded?pieces[seg]:vector<Piece>{{seg,0,int(packed[seg].size()),0}};
            for(int i=0;i<int(v.size());++i) {
                auto p=v[i];if(folded)mem.touch(DESC_READ,piece_addr(seg,i),16);
                if(p.copy&&g.pos[g.anchor[p.src]]+p.off>int(audit.size()))++later;
                while(p.len) {
                    auto [addr,n]=locate(p.src,p.off,p.len);
                    // M2 scans for quads, then copies/expands. Charge a complete
                    // scan as a conservative envelope even when it stops early.
                    mem.touch(p.copy?DONOR_SCAN:ASM_SCAN,addr,n);
                    mem.touch(p.copy?DONOR:ASSEMBLY,addr,n);
                    int before=produced;
                    for(int z=0;z<n;++z) {
                        int b=packed[p.src][p.off+z];audit.push_back(b);
                        if(run==4){produced+=b;run=0;last=-1;}
                        else {++produced;run=b==last?run+1:1;last=b;}
                    }
                    mem.touch(OUTPUT,region(11)+before,produced-before);
                    if(produced-crc_pos>=32768){mem.touch(CRC,region(11)+crc_pos,produced-crc_pos);crc_pos=produced;}
                    p.off+=n;p.len-=n;
                }
            }
        }
        assert(run!=4&&audit==g.text);mem.touch(CRC,region(11)+crc_pos,produced-crc_pos);
        // Audit transport only: no reconstructed encoded buffer enters either assembler.
        auto put=[&](unsigned x){for(int i=0;i<4;++i)binary.put(char(x>>(8*i)));};
        put(g.text.size());put(crc);binary.write((const char*)g.text.data(),g.text.size());put(A);
        for(auto& v:packed){put(v.size());binary.write((const char*)v.data(),v.size());}
        put(ps.size());for(auto p:ps){put(p.src);put(p.off);put(p.len);}
        U64 bytes=next_chunk*4096+next_tail+4*4096+next_chunk*2+A*16;
        if(folded){bytes+=next_chunk*4;for(auto&v:pieces)bytes+=v.size()*16;}
        peak_bytes=bytes;
    }
};
