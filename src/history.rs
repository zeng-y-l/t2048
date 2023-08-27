use std::collections::VecDeque;

pub struct History<T> {
    timeline: VecDeque<T>,
    max: usize,
}

impl<T> History<T> {
    pub fn new(max: usize) -> Self {
        let timeline = VecDeque::new();
        Self { timeline, max }
    }

    pub fn push(&mut self, value: T) {
        self.timeline.push_front(value);
        self.timeline.truncate(self.max);
    }

    pub fn pop(&mut self) -> Option<T> {
        self.timeline.pop_front()
    }
}

#[cfg(test)]
mod test {
    use super::History;
    use proptest::{prop_assert_eq, proptest};

    proptest!(
        #[test]
        fn test(val: Vec<u8>) {
            let mut h = History::new(val.len());

            h.push(114);
            for &val in &val {
                h.push(val);
            }
            prop_assert_eq!(h.timeline.len(), val.len());

            for &val in val.iter().rev() {
                prop_assert_eq!(h.pop(), Some(val));
            }
            prop_assert_eq!(h.pop(), None);
        }
    );
}
