// The generated header contains the original forward, reverse_place, wire_plain and walk_one.
#include "controls.hpp"
#include <chrono>

constexpr U window_shift = 12;
constexpr U window_size = 1U << window_shift;

static inline void copy_word(Byte* out, const Word& word) {
    U n = word.size;
    if (n == 1) {
        *out = *word.data;
        return;
    }
    // Both ends stay inside the interval; short scattered copies cannot overstore.
    #define ENDS(width) do { \
        std::memcpy(out, word.data, width); \
        std::memcpy(out+n-width, word.data+n-width, width); \
    } while (false)
    if (n < 4) ENDS(2);
    else if (n < 8) ENDS(4);
    else if (n < 16) ENDS(8);
    else if (n <= 32) ENDS(16);
    else std::memcpy(out, word.data, n);
    #undef ENDS
}

static inline void flush(U window, const U* tickets, U used, const Word* words, Byte* out) {
    auto* base = out + (window << window_shift);
    for (U i = 0; i < used; ++i) {
        U ticket = tickets[i];
        copy_word(base + (ticket & (window_size-1)), words[ticket >> window_shift]);
    }
}

// Batch=window_size holds every start in the window (one ticket per possible byte).
// Smaller batches reuse a bounded bank of slots as soon as it fills.
template<U Batch>
__attribute__((noinline)) void reverse_windows(const vector<Span>& spans, const Word* words, U bits,
        U mark, U n, W* H, Byte* out, U* used, U* slots) {
    H[mark] = n;
    for (auto it = spans.rbegin(); it != spans.rend(); ++it) {
        const auto& s = *it;
        U code = s.pack >> bits;
        for (U i = s.count; i > 0; --i) {
            U offset = s.len ? place(H, s.x+i-1) : 0;
            U window = offset >> window_shift;
            U count = used[window];
            U* bucket = slots + size_t(window)*Batch;
            bucket[count++] = (code << window_shift) | (offset & (window_size-1));
            if constexpr (Batch < window_size) {
                if (count == Batch) {
                    flush(window, bucket, count, words, out);
                    count = 0;
                }
            }
            used[window] = count;
        }
    }
    U windows = (n+window_size-1) >> window_shift;
    for (U window = 0; window < windows; ++window) {
        flush(window, slots + size_t(window)*Batch, used[window], words, out);
        used[window] = 0;
    }
}

__attribute__((noinline)) void reverse_positions(const vector<Span>& spans, U mark, U n, W* H) {
    H[mark] = n;
    for (auto it = spans.rbegin(); it != spans.rend(); ++it) {
        if (it->len) {
            for (U i = it->count; i > 0; --i) place(H, it->x+i-1);
        }
    }
}

__attribute__((noinline)) void reverse_tokens(const vector<Span>& spans, U bits, U mark,
        U m, W* H, uint16_t* tape) {
    H[mark] = m;
    for (auto it = spans.rbegin(); it != spans.rend(); ++it) {
        auto code = uint16_t(it->pack >> bits);
        if (!it->len) {
            tape[0] = code;
            continue;
        }
        for (U i = it->count; i > 0; --i) {
            U slot = place(H,it->x+i-1);
            tape[slot] = code;
        }
    }
}

__attribute__((noinline)) U expand_tokens(const uint16_t* tape, U m, const Word* words, Byte* out) {
    U offset = 0;
    for (U i=0; i<m; ++i) {
        const auto w = words[tape[i]];
        for (U j=0; j<w.size; j+=16) std::memcpy(out+offset+j,w.data+j,16);
        offset += w.size;
    }
    return offset;
}

template<class F> static double nanos(F f) {
    auto start = std::chrono::steady_clock::now();
    f();
    return std::chrono::duration<double,std::nano>(std::chrono::steady_clock::now()-start).count();
}

#include "locality.hpp"

struct Experiment {
    OutputLocality locality;
    std::string method;
    vector<W> H;
    vector<uint16_t> tape;
    vector<U> slots, used, edges;
    W blocks = 0, rows = 0, bytes = 0, max_ticket_bytes = 0;
    double walk_ns = 0, trial_ns = 0;
    U max_codes = 0;

    void run(const Graph& g) {
        if (method=="locality") {
            locality.count(g);
            ++blocks;
            return;
        }
        const U n = g.text.size(), m = g.m, mark = g.mark;
        U bits = 1;
        while ((1U << bits) < m) ++bits;
        vector<Span> stock, split;
        vector<U> queue;
        for (auto [start,count,code]:g.dict.spans) {
            U x = start, end = x+count, length = g.dict.entries[code].bytes.size();
            U pack = U(code) << bits;
            assert((pack >> bits) == U(code) && U(code) <= (UINT32_MAX >> window_shift));
            stock.push_back({x,U(count),pack,length});
            for (U i = x; i < end; ++i) queue.push_back(g.f[i]);
            if (mark < x || mark >= end) {
                split.push_back(stock.back());
            } else {
                if (x < mark) split.push_back({x,mark-x,pack,length});
                split.push_back({mark,1,pack,0});
                if (mark+1 < end) split.push_back({mark+1,end-mark-1,pack,length});
            }
        }
        const bool tokens = method=="tape" || method=="tokens_only";
        vector<U> expected_slots;
        max_codes = std::max<U>(max_codes,g.dict.entries.size());
        if (tokens) {
            assert(g.dict.entries.size() <= 65'536);
            for (auto& s:split) s.len = (s.len != 0);
            tape.resize(m);
            max_ticket_bytes = std::max<W>(max_ticket_bytes, 2ULL*m);
            expected_slots.resize(m);
            U x = mark;
            for (U slot=0; slot<m; ++slot) {
                assert(slot==0 || x!=mark);
                expected_slots[x] = slot;
                x = g.f[x];
            }
            assert(x==mark);
        }
        vector<vector<Byte>> padded;
        vector<Word> words;
        padded.reserve(g.dict.entries.size());
        for (const auto& entry:g.dict.entries) {
            U size = entry.bytes.size();
            auto& word = padded.emplace_back(entry.bytes);
            word.resize((size+15) & ~15U);
            words.push_back({word.data(),size});
        }
        if (H.size() < m) H.resize(m);
        edges.resize(m);
        U windows = (n+window_size-1) >> window_shift;
        U batch = method=="batch8" ? 8 : method=="batch32" ? 32 : method=="whole" ? window_size : 0;
        if (batch) {
            used.resize(windows);
            slots.resize(size_t(windows)*batch);
            max_ticket_bytes = std::max<W>(max_ticket_bytes, 4ULL*windows*(batch+1));
        }
        vector<Byte> control(n+16,0xa5), output(n+(tokens ? 16 : 0),0x5a);
        std::array<double,5> baseline{}, trial{};
        auto do_walk = [&](int rep) {
            U got = 0;
            baseline[rep] = nanos([&] {
                wire_plain(stock.data(),stock.size(),queue.data(),edges.data());
                got = walk_one(edges.data(),words.data(),bits,mark,control.data());
            });
            assert(got == n && std::equal(g.text.begin(),g.text.end(),control.begin()));
        };
        auto do_place = [&](int rep) {
            U out_size = 0;
            trial[rep] = nanos([&] {
                forward(split.data(),split.size(),queue.data(),H.data());
                if (method=="direct") {
                    reverse_place(split.data(),split.size(),words.data(),bits,mark,n,H.data(),output.data());
                } else if (method=="positions") {
                    reverse_positions(split,mark,n,H.data());
                } else if (tokens) {
                    reverse_tokens(split,bits,mark,m,H.data(),tape.data());
                    if (method=="tape") out_size = expand_tokens(tape.data(),m,words.data(),output.data());
                } else if (batch==8) {
                    reverse_windows<8>(split,words.data(),bits,mark,n,H.data(),output.data(),used.data(),slots.data());
                } else if (batch==32) {
                    reverse_windows<32>(split,words.data(),bits,mark,n,H.data(),output.data(),used.data(),slots.data());
                } else {
                    reverse_windows<window_size>(split,words.data(),bits,mark,n,H.data(),output.data(),used.data(),slots.data());
                }
            });
            if (method=="tape") assert(out_size==n);
            if (method!="positions" && method!="tokens_only")
                assert(std::equal(g.text.begin(),g.text.end(),output.begin()));
        };
        for (int rep = 0; rep < 5; ++rep) {
            if ((blocks+rep)%2) { do_walk(rep); do_place(rep); }
            else { do_place(rep); do_walk(rep); }
        }
        for (U x = 0; x < m; ++x) {
            if (tokens) {
                assert(H[x] == (x==mark ? m : expected_slots[x]));
                assert(tape[expected_slots[x]] == g.dict.code[x]);
            } else {
                assert(H[x] == (x==mark ? n : U(g.pos[x])));
            }
        }
        std::sort(baseline.begin(), baseline.end());
        std::sort(trial.begin(), trial.end());
        walk_ns += baseline[2];
        trial_ns += trial[2];
        ++blocks; rows+=m; bytes+=n;
    }
};

int main(int argc,char** argv) {
    if (argc<3) return 2;
    Experiment test;
    test.method = argv[1];
    if (test.method!="direct" && test.method!="positions" && test.method!="batch8" &&
        test.method!="batch32" && test.method!="whole" && test.method!="tape" && test.method!="tokens_only" && test.method!="locality") return 2;
    for (int f=2; f<argc; ++f) {
        std::ifstream file(argv[f],std::ios::binary);
        if (!file) return 2;
        vector<Byte> bytes((std::istreambuf_iterator<char>(file)),{});
        Reader in{bytes,0}; W magic=0;
        while (in.bit+48<bytes.size()*8) {
            magic=((magic<<1)|in.read(1))&0xffffffffffffULL;
            if (magic!=0x314159265359ULL) continue;
            Column c;
            try { c=unpack(in); } catch(Incomplete&) { break; }
            magic=0;
            if (c.n>=65536) { checked_bytes(c); test.run(Graph(c)); }
        }
    }
    if (test.method=="locality") {
        std::cout<<"blocks,compulsory,direct,batch8,batch32,whole\n"<<test.blocks<<','<<test.locality.compulsory;
        for (W fills:test.locality.fills) std::cout<<','<<fills;
        std::cout<<'\n';
        return test.blocks ? 0 : 1;
    }
    std::cout<<test.method<<','<<test.blocks<<','<<test.rows<<','<<test.bytes<<','
             <<test.max_ticket_bytes<<','<<test.walk_ns/1e6<<','<<test.trial_ns/1e6<<','
             <<test.trial_ns/test.walk_ns<<','<<test.max_codes<<'\n';
    return test.blocks ? 0 : 1;
}
