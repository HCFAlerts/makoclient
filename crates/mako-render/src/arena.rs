#[derive(Debug)]
pub struct FreeList {
    free: Vec<(u32, u32)>,
    capacity: u32,
}

impl FreeList {
    pub fn new(capacity: u32) -> Self {
        Self {
            free: vec![(0, capacity)],
            capacity,
        }
    }

    pub fn alloc(&mut self, len: u32) -> Option<u32> {
        if len == 0 {
            return None;
        }
        let i = self.free.iter().position(|&(_, l)| l >= len)?;
        let (start, l) = self.free[i];
        if l == len {
            self.free.remove(i);
        } else {
            self.free[i] = (start + len, l - len);
        }
        Some(start)
    }

    pub fn free(&mut self, start: u32, len: u32) {
        if len == 0 {
            return;
        }
        let i = self.free.partition_point(|&(s, _)| s < start);
        self.free.insert(i, (start, len));
        if i + 1 < self.free.len() && self.free[i].0 + self.free[i].1 == self.free[i + 1].0 {
            self.free[i].1 += self.free[i + 1].1;
            self.free.remove(i + 1);
        }
        if i > 0 && self.free[i - 1].0 + self.free[i - 1].1 == self.free[i].0 {
            self.free[i - 1].1 += self.free[i].1;
            self.free.remove(i);
        }
    }

    pub fn free_total(&self) -> u32 {
        self.free.iter().map(|&(_, l)| l).sum()
    }

    pub fn used(&self) -> u32 {
        self.capacity - self.free_total()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allocates_sequentially_and_exhausts() {
        let mut f = FreeList::new(100);
        assert_eq!(f.alloc(40), Some(0));
        assert_eq!(f.alloc(60), Some(40));
        assert_eq!(f.alloc(1), None);
        assert_eq!(f.used(), 100);
    }

    #[test]
    fn freed_blocks_coalesce() {
        let mut f = FreeList::new(100);
        let a = f.alloc(30).unwrap();
        let b = f.alloc(30).unwrap();
        let c = f.alloc(30).unwrap();
        f.free(a, 30);
        f.free(c, 30);
        f.free(b, 30);
        assert_eq!(f.free, vec![(0, 100)]);
        assert_eq!(f.alloc(100), Some(0));
    }

    #[test]
    fn reuses_holes_first_fit() {
        let mut f = FreeList::new(100);
        let a = f.alloc(10).unwrap();
        let _b = f.alloc(10).unwrap();
        f.free(a, 10);
        assert_eq!(f.alloc(5), Some(0));
        assert_eq!(f.alloc(5), Some(5));
        assert_eq!(f.alloc(5), Some(20));
        assert_eq!(f.alloc(0), None);
    }
}
