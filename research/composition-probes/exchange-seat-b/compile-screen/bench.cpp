// Trusted transient corpus from replay.py. Time only construction of the phrase pool.
#include "scalar.cpp"
#define After Screened
#include "screened.hpp"
#undef After
#include <chrono>
#include <algorithm>
#include <cstdio>

struct Call {
    size_t offset;
    int len;
    bool delimiter;
};

template<class Compiler>
static double measure(int sep, const vector<Call>& calls, const vector<char>& input,
                      const string& expected, const vector<Word>& words) {
    double best = 1e30;
    for (int rep = 0; rep < 7; ++rep) {
        Compiler c(sep);
        auto start = chrono::steady_clock::now();
        for (const Call& call : calls)
            c.table.push_back(c.compile(input.data()+call.offset, call.len, call.delimiter));
        auto stop = chrono::steady_clock::now();
        if (c.pool != expected || c.table.size() != words.size()) abort();
        for (size_t i = 0; i < words.size(); ++i)
            if (c.table[i].offset != words[i].offset || c.table[i].length != words[i].length) abort();
        best = min(best, chrono::duration<double, milli>(stop - start).count());
    }
    return best;
}

int main() {
    double scalar[2]{}, screened[2]{};
    int32_t code;
    int blocks = 0;
    while (fread(&code, sizeof(code), 1, stdin) == 1) {
        int sep = code;
        if (sep != 58 && sep != 44) abort();
        vector<Call> calls;
        vector<char> input(1);
        while (true) {
            if (fread(&code, sizeof(code), 1, stdin) != 1) abort();
            if (code < 0) break;
            size_t offset = input.size();
            int n = code / 2;
            input.resize(offset+n);
            if (fread(input.data()+offset, 1, n, stdin) != size_t(n)) abort();
            calls.push_back({offset,n,bool(code % 2)});
        }
        After oracle(sep);
        for (const auto& call : calls)
            oracle.table.push_back(oracle.compile(input.data()+call.offset, call.len, call.delimiter));
        auto run = [&](auto tag, double* total) {
            total[sep == 44] += measure<decltype(tag)>(sep, calls, input, oracle.pool, oracle.table);
        };
        if (blocks / 2 % 2) run(Screened(sep), screened);
        run(After(sep), scalar);
        if (!(blocks / 2 % 2)) run(Screened(sep), screened);
        ++blocks;
    }
    if (blocks != 466) abort();
    for (int i = 0; i < 2; ++i)
        printf("marker %d scalar %.2f ms screened %.2f ms\n", i ? 44 : 58, scalar[i], screened[i]);
}
