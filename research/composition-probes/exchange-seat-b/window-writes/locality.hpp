// One cold 256 KiB, four-way LRU per block, containing output lines only.
// Oracle offsets are used solely to describe the issued destination addresses.
struct OutputLocality {
    std::array<W,4> fills{};
    W compulsory = 0;
    void count(const Graph& g) {
        std::array<U,4> capacity{1,8,32,window_size};
        for (size_t k=0; k<capacity.size(); ++k) {
            FourWay cache;
            vector<vector<U>> buckets((g.text.size()+window_size-1)/window_size);
            auto flush_bucket = [&](vector<U>& bucket) {
                for (U x:bucket) {
                    U pos=g.pos[x], end=pos+g.len[x]-1;
                    for (U line=pos/64; line<=end/64; ++line) fills[k]+=cache.miss(line);
                }
                bucket.clear();
            };
            for (auto it=g.dict.spans.rbegin(); it!=g.dict.spans.rend(); ++it) {
                auto [start,count,code]=*it;
                for (int j=count; j>0; --j) {
                    U x=start+j-1;
                    auto& bucket=buckets[U(g.pos[x])>>window_shift];
                    bucket.push_back(x);
                    if (bucket.size()==capacity[k]) flush_bucket(bucket);
                }
            }
            for (auto& bucket:buckets) flush_bucket(bucket);
        }
        compulsory+=(g.text.size()+63)/64;
    }
};
