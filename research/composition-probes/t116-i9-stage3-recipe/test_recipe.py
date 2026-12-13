"""Exercise the real forecast boundary, paired reducer and perf record checks off hardware."""

import json
from pathlib import Path
import struct
import tempfile
import unittest
from unittest.mock import Mock, patch

import capture
import physical
import score


class Stage3(unittest.TestCase):
    def test_schedule_preserves_pairs_and_blind_boundary(self):
        for phase, widths in score.WIDTHS.items():
            schedule = list(physical.schedule(phase))
            self.assertEqual(len(schedule), 12)
            self.assertEqual(list(physical.schedule(phase)), schedule)
            for _, jobs in schedule:
                self.assertEqual(set(jobs), {(job, k) for job in physical.OBSERVATIONS for k in widths})
                for (a, k), (b, j) in zip(jobs[::2], jobs[1::2]):
                    self.assertEqual(a, b)
                    self.assertEqual({k, j}, set(widths))

    def test_driver_checks_fold_and_work_before_timing(self):
        good = 'blocks 431 bytes 838800784 fold f352bf7c8f541e6b ms 1850.3\n'
        self.assertEqual(physical.driver_wall(good), 1850.3)
        with self.assertRaises(ValueError):
            physical.driver_wall(good.replace('431', '432'))

    def test_real_entry_with_missing_pmu_commits_before_holdout(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            out = root / 'target/t116-i9-stage3/run-example'
            out.mkdir(parents=True)
            (out / 'commit.txt').write_text('a' * 40)
            regime = dict(no_turbo='0', governor='powersave', siblings='2,12')
            score.write(out / 'host.json', {'regime': regime})
            def build(k, *args):
                if k == 16:
                    self.assertTrue((out / 'forecast-commit.txt').exists())
                    self.assertTrue((out / 'forecast.bundle').exists())
                return [k]
            def output(k, **kwargs):
                wall = {4: 101, 8: 100, 16: 103}[k]
                return f'blocks 431 bytes 838800784 fold f352bf7c8f541e6b ms {wall}.0\n'
            with (patch.object(physical, 'ROOT', root),
                  patch.object(physical, 'target', return_value=2),
                  patch.object(physical, 'facts', return_value=regime),
                  patch.object(physical, 'prepare', side_effect=build),
                  patch.object(physical.shutil, 'disk_usage', return_value=Mock(free=20 * 1024**3)),
                  patch.object(physical, 'output', side_effect=output),
                  patch.object(physical, 'source_files', return_value=[]),
                  patch.object(physical, 'sample_periods', side_effect=ValueError('unsupported'))):
                (root / 'windows/wikidata-20261019').mkdir(parents=True)
                (root / 'windows/wikidata-20261019/w00.bin').touch()
                physical.main(out)
            frozen = json.loads((out / 'forecast.json').read_text())
            test = json.loads((out / 'test-score.json').read_text())
            self.assertEqual(frozen['wall']['verdict'], 'FASTER')
            self.assertEqual(test['wall']['verdict'], 'SLOWER')
            self.assertEqual(test['F0']['inclusive'], 'unavailable')
            self.assertEqual(test['fresh_eight_over_training_eight_wall'], 1)
            self.assertEqual(frozen['phase_sha256'], score.sha(out / 'train.json'))

    def test_perf_data_contract_rejects_loss_throttle_and_wrong_event(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'perf.data'
            def make(types, cfg=1):
                data = bytearray(256 + 8*len(types))
                data[:8] = b'PERFILE2'
                struct.pack_into('<5Q', data, 16, 128, 128, 128, 256, len(types)*8)
                struct.pack_into('<II5Q', data, 128, 0, 112, cfg, 2000, 1, 0, 4|32)
                for i, event in enumerate(types):
                    struct.pack_into('<IHH', data, 256 + i*8, event, 0, 8)
                path.write_bytes(data)
            make([9])
            self.assertEqual(capture.inspect_record(path, 'instructions', 2000)['record_counts'][9], 1)
            for problem in (2, 5, 6, 13):
                make([problem, 9])
                with self.assertRaises(ValueError):
                    capture.inspect_record(path, 'instructions', 2000)
            make([9], 0)
            with self.assertRaises(ValueError):
                capture.inspect_record(path, 'instructions', 2000)

    @staticmethod
    def arm(k):
        vals = dict(cycles=8000000000, instructions=4*score.IR[k], pending=1200000000,
                    pending_cycles=400000000, stalls_l2=1900000000, stalls_l3=10000000,
                    uops_issued=4000000000, fb_full=1000000, l2_miss=42000000, l3_hit=40000000)
        samples = {key: {'period_sums': {'walk': v, 'flat': v}, 'samples': {'flat': 200000},
                         'enough_walk_samples': True, 'profiled_wall': 2000.} for key,v in vals.items()}
        return {'wall': 2000., 'process_wall': 2100., 'sampled': samples, 'total': vals}

    def rows(self, phase):
        return [{'pair': n, 'arms': {str(k): self.arm(k) for k in score.WIDTHS[phase]}}
                for n in range(12)]

    def test_zero_walk_weight_keeps_wall_through_sealed_holdout(self):
        outside = {'period_sums': {'all': 500, 'outside': 500}, 'samples': {'all': 1, 'outside': 1},
                   'enough_walk_samples': False, 'profiled_wall': 2000.}
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            out = root / 'out'
            out.mkdir()
            (out / 'commit.txt').write_text('a' * 40)
            locked = None
            for phase in score.WIDTHS:
                rows = self.rows(phase)
                for pair in rows:
                    for k, arm in pair['arms'].items():
                        arm['sampled']['instructions'] = outside
                        arm['sampled']['fb_full'] = outside
                        arm['wall'] = 2020. if k == '8' else 2000.
                score.write(out / (phase + '.json'), rows)
                result = score.reduce_phase(out, phase, locked)
                self.assertEqual(result['F0']['inclusive'], 'unavailable')
                if phase == 'train':
                    self.assertEqual(result['wall']['verdict'], 'SLOWER')
                    score.write(out / 'forecast.json', result)
                    locked = score.seal(out, root)
                    self.assertIn('forecast', locked['secant']['total'])
                else:
                    self.assertEqual(result['wall']['verdict'], 'FASTER')
                    self.assertIn('unavailable', result['conditional'])

    def test_f0_stops_on_clean_instructions_despite_other_event_overhead(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            rows = self.rows('train')
            for pair in rows:
                pair['arms']['8']['sampled']['instructions']['period_sums']['walk'] *= 2
                pair['arms']['4']['sampled']['fb_full']['profiled_wall'] *= 1.1
            score.write(out / 'train.json', rows)
            with self.assertRaisesRegex(ValueError, 'F0 build mismatch'):
                score.reduce_phase(out, 'train')
            self.assertFalse((out / 'forecast-commit.txt').exists())

    def test_missing_l2_price_does_not_erase_conditional_forecast(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            rows = self.rows('train')
            for pair in rows:
                del pair['arms']['4']['sampled']['l2_miss']
            score.write(out / 'train.json', rows)
            res = score.reduce_phase(out, 'train')
            self.assertIn('output', res['conditional'])
            self.assertIn('unavailable', res['K4_exposed_Ir_per_L2_miss'])

    def test_matched_counter_reduction_and_uncertainty(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            frozen = None
            for phase, widths in score.WIDTHS.items():
                rows = self.rows(phase)
                score.write(out / (phase + '.json'), rows)
                res = score.reduce_phase(out, phase, frozen)
                self.assertEqual(res['F0']['inclusive'], 'inside')
                self.assertEqual(res['F0']['flat'], 'inside')
                self.assertIn('output', res['conditional'])
                if phase == 'train':
                    frozen = res
                    self.assertEqual(res['conditional']['input']['builds']['4']['instructions'][0], score.IR[4])
                    self.assertIn('forecast', res['secant']['total'])
                else:
                    self.assertEqual(res['secant']['inclusive']['walk']['C']['status'], 'inside tolerance')
            rows[0]['arms']['16']['sampled']['instructions']['period_sums']['unresolved'] = score.IR[16]
            score.write(out / 'test.json', rows)
            res = score.reduce_phase(out, 'test', frozen)
            self.assertEqual(res['F0']['inclusive'], 'unresolved')
            self.assertIn('unavailable', res['secant']['inclusive'])
            self.assertEqual(res['wall']['verdict'], 'UNRESOLVED')

    def test_group_requires_all_events_and_full_scheduling(self):
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / 'stat.csv'
            keys = capture.GROUPS[0]
            good = [f'120;;{capture.event_arg(k)}:uD;120000000;100.00;;' for k in keys]
            p.write_text('\n'.join(good))
            self.assertEqual(set(capture.parse_stats(p, keys)), set(keys))
            for bad in [good[:-1], good + good[:1], [s.replace('100.00', '99.00') for s in good]]:
                p.write_text('\n'.join(bad))
                with self.assertRaises(ValueError):
                    capture.parse_stats(p, keys)


if __name__ == '__main__':
    unittest.main()
