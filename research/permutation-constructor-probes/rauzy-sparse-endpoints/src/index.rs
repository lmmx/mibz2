//! Safe fixed-size endpoint dictionaries. At most r keys are live per tiling.
const NONE: u32 = u32::MAX;
pub trait Endpoint {
    fn new(rows: usize, runs: usize) -> Self;
    fn get(&self, row: usize) -> u32;
    fn set(&mut self, row: usize, value: u32);
    fn len(&self) -> usize;
    fn bytes(&self) -> usize;
}
pub struct Dense(Vec<u32>);
impl Endpoint for Dense {
    fn new(rows: usize, _: usize) -> Self {
        Self(vec![NONE; rows])
    }
    fn get(&self, row: usize) -> u32 {
        self.0[row]
    }
    fn set(&mut self, row: usize, value: u32) {
        self.0[row] = value;
    }
    fn len(&self) -> usize {
        self.0.len()
    }
    fn bytes(&self) -> usize {
        self.0.capacity() * 4
    }
}

/// 64-bit slot: nonzero (row+1) in the upper half, letter in the lower half.
/// Capacity >= 2r; no tombstones, resizing, allocator calls or unsafe access in steps.
pub struct Sparse {
    slots: Vec<u64>,
    rows: usize,
    mask: usize,
    shift: u32,
}
impl Sparse {
    fn bucket(&self, row: usize) -> usize {
        ((row as u32).wrapping_mul(0x9e37_79b9) >> self.shift) as usize
    }
    fn key(slot: u64) -> usize {
        ((slot >> 32) - 1) as usize
    }
    fn erase(&mut self, mut hole: usize) {
        let mut next = (hole + 1) & self.mask;
        while self.slots[next] != 0 {
            let home = self.bucket(Self::key(self.slots[next]));
            // Move if the probe from home passes the hole before reaching next.
            if (hole.wrapping_sub(home) & self.mask) < (next.wrapping_sub(home) & self.mask) {
                self.slots[hole] = self.slots[next];
                hole = next;
            }
            next = (next + 1) & self.mask;
        }
        self.slots[hole] = 0;
    }
}
impl Endpoint for Sparse {
    fn new(rows: usize, runs: usize) -> Self {
        let capacity = (runs.checked_mul(2).unwrap().max(4)).next_power_of_two();
        assert!(capacity <= (1usize << 31));
        Self {
            slots: vec![0; capacity],
            rows,
            mask: capacity - 1,
            shift: 32 - capacity.trailing_zeros(),
        }
    }
    fn get(&self, row: usize) -> u32 {
        assert!(row < self.rows);
        let mut i = self.bucket(row);
        loop {
            let slot = self.slots[i];
            if slot == 0 {
                return NONE;
            }
            if Self::key(slot) == row {
                return slot as u32;
            }
            i = (i + 1) & self.mask;
        }
    }
    fn set(&mut self, row: usize, value: u32) {
        assert!(row < self.rows);
        let mut i = self.bucket(row);
        loop {
            let slot = self.slots[i];
            if slot == 0 {
                if value != NONE {
                    self.slots[i] = (((row as u64) + 1) << 32) | value as u64;
                }
                return;
            }
            if Self::key(slot) == row {
                if value == NONE {
                    self.erase(i);
                } else {
                    self.slots[i] = (((row as u64) + 1) << 32) | value as u64;
                }
                return;
            }
            i = (i + 1) & self.mask;
        }
    }
    fn len(&self) -> usize {
        self.rows
    }
    fn bytes(&self) -> usize {
        self.slots.capacity() * 8
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deletes_preserve_wrapped_probe_chains() {
        let mut sparse = Sparse::new(2000, 32);
        let mut dense = Dense::new(2000, 32);
        let mut active = Vec::new();
        let mut seed = 17u32;
        for turn in 0..20000u32 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            if active.len() == 32 || turn % 3 == 0 && !active.is_empty() {
                let j = seed as usize % active.len();
                let row = active.swap_remove(j);
                dense.set(row, NONE);
                sparse.set(row, NONE);
            } else {
                let row = seed as usize % 2000;
                if dense.get(row) == NONE {
                    active.push(row);
                }
                dense.set(row, turn);
                sparse.set(row, turn);
            }
            for row in 0..2000 {
                assert_eq!(dense.get(row), sparse.get(row), "turn {turn} row {row}");
            }
        }
    }
}
