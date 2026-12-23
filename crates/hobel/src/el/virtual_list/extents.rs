//! Fenwick sums of measured or estimated row extents. Each slot stores
//! the sum of the power-of-two block ending at its one-based index.
//! Accumulate in f64 so measuring a row out of order doesn't introduce
//! point-scale rounding drift near the end of a long list.

#[derive(Debug, Default)]
pub(super) struct Extents(Vec<f64>);

impl Extents {
    pub(super) fn len(&self) -> usize {
        self.0.len()
    }

    pub(super) fn reset(&mut self, heights: &[f32], gap: f32) {
        self.0.clear();
        self.0.reserve(heights.len());
        for &h in heights {
            self.push(h + gap);
        }
    }

    /// Complete the new block from its already stored sub-blocks. Appending
    /// n rows takes O(n) total, without scanning previously appended rows.
    pub(super) fn push(&mut self, extent: f32) {
        let mut i = self.len();
        let start = (i + 1) & i;
        let mut sum = f64::from(extent);
        while i > start {
            sum += self.0[i - 1];
            i &= i - 1;
        }
        self.0.push(sum);
    }

    pub(super) fn replace(&mut self, row: usize, old: f32, new: f32) {
        let delta = f64::from(new) - f64::from(old);
        let mut i = row + 1;
        while i <= self.len() {
            self.0[i - 1] += delta;
            i += i.isolate_lowest_one();
        }
    }

    pub(super) fn prefix(&self, mut end: usize) -> f32 {
        let mut sum = 0.0;
        while end > 0 {
            sum += self.0[end - 1];
            end &= end - 1;
        }
        sum as f32
    }

    /// Count consecutive row ends satisfying the predicate. Binary lifting
    /// descends one bit at a time with one cached sum per level.
    pub(super) fn ends_while(&self, keep: impl Fn(f32) -> bool) -> usize {
        if self.0.is_empty() {
            return 0;
        }
        let mut bit = 1usize << self.len().ilog2();
        let mut count = 0;
        let mut sum = 0.0;
        while bit != 0 {
            let next = count + bit;
            if next <= self.len() {
                let candidate = sum + self.0[next - 1];
                if keep(candidate as f32) {
                    count = next;
                    sum = candidate;
                }
            }
            bit >>= 1;
        }
        count
    }

    pub(super) fn starts_while(&self, keep: impl Fn(f32) -> bool) -> usize {
        if !keep(0.0) {
            return 0;
        }
        (1 + self.ends_while(keep)).min(self.len())
    }
}

#[cfg(test)]
#[path = "extents_tests.rs"]
mod tests;
