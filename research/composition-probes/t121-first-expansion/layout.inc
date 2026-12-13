// Caller supplies the same constructed route and full grammar for each arm.
const auto original = q.arena.children;
V new_id(original.size(), 0);
int next_id = 257;
V stack;
auto visit = [&](int handle) {
    stack.push_back(handle);
    while (!stack.empty()) {
        int current = stack.back();
        stack.pop_back();
        if (current <= 256 || new_id.at(current - 257)) continue;
        new_id[current - 257] = next_id++;
        auto [left, right] = original[current - 257];
        stack.push_back(right);
        stack.push_back(left);
    }
};
int cursor = root / 2;
do {
    const auto& rec = records.at(cursor);
    for (int k = 0; k < rec.n; ++k) visit(edge.at(rec.parts[k]).word);
    cursor = rec.next;
} while (cursor != root / 2);
// Keep unused nodes, and deterministically append them in their old order.
for (int& id : new_id) if (!id) id = next_id++;
if (identity_layout) iota(new_id.begin(), new_id.end(), 257);
auto remap = [&](int id) { return id <= 256 ? id : new_id.at(id - 257); };
for (size_t i = 0; i < original.size(); ++i) {
    auto [left, right] = original[i];
    q.arena.children[new_id[i] - 257] = {remap(left), remap(right)};
}
for (auto& step : edge) step.word = remap(step.word);
