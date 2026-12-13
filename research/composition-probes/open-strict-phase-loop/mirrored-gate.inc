            if !SPIRALS && L::STRIDE == 4 && x != y {
                if aw > bw && bw > 0 && aw - bw > 1 {
                    let p = Narrow::prev(self.a, y, 1);
                    if p != x {
                        let second = self.width(p);
                        if second > 0 && second < aw - bw
                            && (self.a.len() - self.top) / RULE >= (aw - 1) as usize
                        {
                            self.strict_range::<1>(x, y, aw, &mut left, &mut taken);
                            continue;
                        }
                    }
                } else if bw > aw && aw > 0 && bw - aw > 1 {
                    let p = Narrow::prev(self.a, x, 0);
                    if p != y {
                        let second = self.width(p);
                        if second > 0 && second < bw - aw
                            && (self.a.len() - self.top) / RULE >= (bw - 1) as usize
                        {
                            self.strict_range::<0>(y, x, bw, &mut left, &mut taken);
                            continue;
                        }
                    }
                }
            }
