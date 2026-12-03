//! Position-aware input. Document mode can retain byte/surrogate-half bookmarks
//! and iterator equality without materializing a second document buffer.
pub trait Input {
    fn unit(&self, position: usize) -> Option<u16>;
    fn next(&self, position: usize) -> usize;
    fn previous(&self, position: usize) -> Option<usize>;
    fn same(&self, first: usize, second: usize) -> bool {
        first == second
    }
    fn advance(&self, mut position: usize, count: usize) -> usize {
        for _ in 0..count {
            position = self.next(position);
        }
        position
    }
    fn rewind(&self, mut position: usize, count: usize) -> Option<usize> {
        for _ in 0..count {
            position = self.previous(position)?;
        }
        Some(position)
    }
    fn values(&self, mut position: usize, end: usize) -> Option<Vec<u16>> {
        let mut output = Vec::new();
        while !self.same(position, end) {
            output.push(self.unit(position)?);
            position = self.next(position);
        }
        Some(output)
    }
}
