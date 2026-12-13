//! Position-aware input. Document mode can retain byte/surrogate-half bookmarks
//! and iterator equality without materializing a second document buffer.
pub trait Input {
    fn unit(&self, position: usize) -> Option<u16>;
    fn next(&self, position: usize) -> usize;
    /// Not always the inverse of `next`: in malformed UTF-8 it skips every trail byte,
    /// while `next` can stop between two of them.
    fn previous(&self, position: usize) -> Option<usize>;
    /// `previous`, unless `next` does not lead from there back to `position`.
    fn adjacent(&self, position: usize) -> Option<usize>;
    /// Where `next` came from when it reached `position` on its way from `origin`, which
    /// is before it. Keeps the positions of a malformed stretch in `visited`, so that
    /// going back all the way stays linear; pass the same list until `origin`.
    fn retreat(&self, origin: usize, position: usize, visited: &mut Vec<usize>) -> usize {
        if let Some(at) = visited.pop() {
            return at;
        }
        if let Some(at) = self.adjacent(position).filter(|at| *at >= origin) {
            return at;
        }
        // `next` never skips a byte that is not a trail byte, so it did stop at `previous`
        // if that is not before `origin`.
        let mut at = self.previous(position).map_or(origin, |at| at.max(origin));
        loop {
            let next = self.next(at);
            if next >= position {
                return at;
            }
            visited.push(at);
            at = next;
        }
    }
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
