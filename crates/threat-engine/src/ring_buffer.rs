/// A fixed-size ring buffer for recent pool transactions
pub struct RingBuffer<T> {
    buf: Vec<Option<T>>,
    head: usize,
    size: usize,
    capacity: usize,
}

impl<T: Clone> RingBuffer<T> {
    pub fn new(capacity: usize) -> Self {
        Self {
            buf: vec![None; capacity],
            head: 0,
            size: 0,
            capacity,
        }
    }

    pub fn push(&mut self, item: T) {
        self.buf[self.head] = Some(item);
        self.head = (self.head + 1) % self.capacity;
        if self.size < self.capacity { self.size += 1; }
    }

    pub fn iter_recent(&self) -> impl Iterator<Item = &T> {
        let start = if self.size < self.capacity {
            0
        } else {
            self.head
        };

        (0..self.size).map(move |i| {
            let idx = (start + i) % self.capacity;
            self.buf[idx].as_ref().unwrap()
        })
    }

    pub fn len(&self) -> usize { self.size }
}
