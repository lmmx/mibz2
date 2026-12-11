// Counterfactual input. All setup here is outside the measured functions.
struct SuppliedPiece { int source, end, delta, symbol, parent; };
vector<SuppliedPiece> supplied;
supplied.reserve(pieces);
vector<int> owner(c.n);
for (const Run& run : c.runs) {
    const int run_end=run.source+run.len;
    for (int x=run.source; x<run_end;) {
        const int end=min(run_end, x<first ? first : x<last ? last : c.n);
        fill(owner.begin()+x,owner.begin()+end,int(supplied.size()));
        supplied.push_back({x,end,run.dest-run.source,run.symbol,-1});
        x=end;
    }
}
assert(int(supplied.size())==pieces);
for (auto& piece : supplied) {
    if (piece.symbol==sep) continue;
    const int lo=owner[piece.source+piece.delta];
    if (lo==owner[piece.end-1+piece.delta]) piece.parent=lo;
}
