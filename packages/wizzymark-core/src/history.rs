#[derive(Debug, Clone, PartialEq, Eq)]
pub struct History<T: Clone> {
    past: Vec<T>,
    future: Vec<T>,
    max_depth: usize,
}

impl<T: Clone> History<T> {
    pub fn new(max_depth: usize) -> Self {
        Self {
            past: Vec::new(),
            future: Vec::new(),
            max_depth: max_depth.max(1),
        }
    }

    pub fn push(&self, snapshot: T) -> Self {
        let mut next_past = self.past.clone();
        next_past.push(snapshot);
        if next_past.len() > self.max_depth {
            let overflow = next_past.len() - self.max_depth;
            next_past.drain(0..overflow);
        }
        Self {
            past: next_past,
            future: Vec::new(),
            max_depth: self.max_depth,
        }
    }

    pub fn undo(&self, current: T) -> Option<(Self, T)> {
        let mut next_past = self.past.clone();
        let previous = next_past.pop()?;
        let mut next_future = self.future.clone();
        next_future.push(current);
        Some((
            Self {
                past: next_past,
                future: next_future,
                max_depth: self.max_depth,
            },
            previous,
        ))
    }

    pub fn redo(&self, current: T) -> Option<(Self, T)> {
        let mut next_future = self.future.clone();
        let restored = next_future.pop()?;
        let mut next_past = self.past.clone();
        next_past.push(current);
        Some((
            Self {
                past: next_past,
                future: next_future,
                max_depth: self.max_depth,
            },
            restored,
        ))
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }
}
