// Appended sink for dump.py: one binary file per marker, blocks concatenated.
#include <cstdio>
#include <cstdlib>
static void put32(FILE* f,uint32_t v){fwrite(&v,4,1,f);}
static void dump_block(int block,int sep,uint32_t crc,int m,int bits,const After& a,
    const vector<uint32_t>& edges,const vector<array<uint32_t,4>>& sends,const string& final){
    static FILE* files[256]={};
    if(!files[sep]){
        string p=string(getenv("DUMP_DIR"))+"/blocks-"+to_string(sep)+".bin";
        files[sep]=fopen(p.c_str(),"wb");assert(files[sep]);
    }
    FILE* f=files[sep];
    uint64_t h=1469598103934665603ull;
    for(unsigned char ch:final){h^=ch;h*=1099511628211ull;}
    put32(f,0x454e4453);put32(f,block);put32(f,crc);put32(f,m);put32(f,bits);
    put32(f,a.start);put32(f,a.closed);
    put32(f,a.prefix.offset);put32(f,a.prefix.length);put32(f,a.suffix.offset);put32(f,a.suffix.length);
    put32(f,a.pool.size());put32(f,a.table.size());put32(f,final.size());put32(f,sends.size());
    fwrite(&h,8,1,f);
    for(auto w:a.table){put32(f,w.offset);put32(f,w.length);}
    fwrite(a.pool.data(),1,a.pool.size(),f);
    fwrite(edges.data(),4,edges.size(),f);
    for(auto& x:sends)fwrite(x.data(),4,4,f);
    fflush(f);
}
