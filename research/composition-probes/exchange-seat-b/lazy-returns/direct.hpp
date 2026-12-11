// Price Seat A's up32 copy on the edges actually built by the lazy resolver.
// Caller supplies 32 bytes of mapped padding after both the pool and the output.
__attribute__((noinline)) static size_t emit_direct(const After& a, const vector<uint32_t>& edges,
                                               unsigned bits, char* out) {
    asm volatile("# count_lazy_direct");
    const uint32_t mask=(1u<<bits)-1;
    size_t pos=a.prefix.length;
    memcpy(out,a.pool.data()+a.prefix.offset,pos);
    int row=a.start;
    for(size_t i=1; i<edges.size(); ++i) {
        const auto edge=edges[row];
        const Word w=a.table[edge>>bits];
        for(int k=0;k<w.length;k+=32)
            memcpy(out+pos+k,a.pool.data()+w.offset+k,32);
        pos+=w.length;
        row=edge&mask;
    }
    if(row!=a.closed) abort();
    memcpy(out+pos,a.pool.data()+a.suffix.offset,a.suffix.length);
    return pos+a.suffix.length;
}
