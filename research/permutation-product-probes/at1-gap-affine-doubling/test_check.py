"""Focused checks for query semantics, interval rescue and malformed inputs."""
import unittest
from check import bwt, check_word, prepare, scalar, solve


class GapChecks(unittest.TestCase):
    def test_selected_trace(self):
        runs, primary, _ = bwt('abcabcxabcabcy')
        rows, cost = solve(runs, primary, [1])
        self.assertEqual(rows, [dict(head=1, span=7, next_head=0,
                                    source_head=0, source_offset=0, sa=7)])
        ref, _, _ = scalar(runs, primary)
        self.assertEqual(ref[1]['true_copy_prefix'], 6)
        self.assertEqual(cost['weighted_head_hops'], 6)
        self.assertEqual(cost['selected_outputs'], 1)

    def test_unequal_symbol_adjacent_images_are_not_gap_edges(self):
        item = check_word('abc')
        self.assertEqual([r['span'] for r in item['outputs']], [1, 1, 1])
        self.assertEqual([r['true_copy_prefix'] for r in item['outputs']], [None, 0, 0])

    def test_primary_inside_chain(self):
        word = 'baaaaaa'
        runs, primary, _ = bwt(word)
        self.assertNotEqual(primary, 0)
        item = check_word(word)
        self.assertTrue(any(r['sa']+r['span'] > len(word) for r in item['outputs']))
        for row in item['outputs']:
            if row['head']:
                h = row['source_head']
                head_pos = next(r['sa'] for r in item['outputs'] if r['head'] == h)
                _, _, sa = scalar(runs, primary)
                self.assertEqual((head_pos+row['source_offset']) % len(word), sa[row['head']-1])

    def test_affine_rescue_and_counterexample(self):
        item = check_word('a'*127+'b')
        self.assertEqual(sum(item['costs']['affine'][d]['final_pieces']
                             for d in ('forward', 'reverse')), 4)
        for m in (2, 4, 8, 16, 32, 64):
            item = check_word('a'*m+'b'+'a'*(m-1)+'b')
            self.assertEqual(item['runs'], [['b', 2], ['a', 2*m-1]])
            self.assertEqual(sum(item['costs']['affine'][d]['final_pieces']
                                 for d in ('forward', 'reverse')), 2*m+2)
            self.assertEqual(item['costs']['direct_gap_reference']['contractions'], 2*m)
            offset = [((m+1)*(x-2)) % (2*m+1) for x in range(1, 2*m+1)]
            self.assertTrue(all(offset[i+1]-offset[i] != offset[i+2]-offset[i+1]
                                for i in range(len(offset)-2)))

    def test_invalid_contracts(self):
        for records in ([], [['a', 0]], [['a', True]], [['a', 1], ['a', 2]], [['ab', 1]]):
            with self.assertRaises(ValueError):
                prepare(records)
        for records, primary, selected in (([['a', 3]], 0, None),
                                            ([['b', 1], ['a', 3]], 4, None),
                                            ([['b', 1], ['a', 3]], 0, [2])):
            with self.assertRaises(ValueError):
                solve(records, primary, selected)


if __name__ == '__main__':
    unittest.main()
