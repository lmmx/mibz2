int main(int argc,char** argv) {
    check(argc==6);
    vector<Run> runs;
    {
        ifstream f(argv[1],ios::binary);
        string L((istreambuf_iterator<char>(f)),{});
        check(!L.empty());
        runs=encode_runs(L);
        runs.shrink_to_fit();
    }
    int mark=stoi(argv[2]);
    Stats m;
    m.depth=stoi(argv[3]);
    compact=string(argv[4])=="compact";
    check(compact || string(argv[4])=="bounded");
#ifdef PROFILE
    CALLGRIND_ZERO_STATS;
#else
    size_t base=live;
    peak=base;
#endif
    auto result=decode(runs,mark,m);
    END_PHASE("release");
    check(int(result.size())==m.n);
#ifndef PROFILE
    size_t extra=peak-base, input=runs.capacity()*sizeof(Run);
    check(grammar+roots+literal_bytes+(compact?batches:0)==result.size());
    cout<<batches<<' '<<parts<<' '<<roots<<' '<<grammar<<' '<<literal_bytes<<' '
        <<ranges<<' '<<external_bytes<<' '<<extra<<' '<<input<<'\n';
#endif
    ofstream f(argv[5],ios::binary);
    f.write(result.data(),result.size());
    check(bool(f));
}
