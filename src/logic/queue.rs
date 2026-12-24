//! Work waiting for the network threads: a bounded line and a bounded set of jobs for later.

use std::collections::VecDeque;
use std::time::Instant;

pub struct Queue<T> {
    ready: VecDeque<T>,
    later: Vec<(Instant, T)>,
    ready_limit: usize,
    later_limit: usize,
}

impl<T> Queue<T> {
    pub fn new(ready_limit: usize, later_limit: usize) -> Queue<T> {
        Queue {
            ready: VecDeque::new(),
            later: Vec::new(),
            ready_limit,
            later_limit,
        }
    }

    /// Gives the job back when the line is full.
    pub fn push(&mut self, job: T) -> Result<(), T> {
        if self.ready.len() >= self.ready_limit {
            return Err(job);
        }
        self.ready.push_back(job);
        Ok(())
    }

    /// A job that must not start before `due`.
    pub fn push_at(&mut self, due: Instant, job: T) -> Result<(), T> {
        if self.later.len() >= self.later_limit {
            return Err(job);
        }
        self.later.push((due, job));
        Ok(())
    }

    /// The next job: the line comes first, then what is due.
    pub fn pop(&mut self, now: Instant) -> Option<T> {
        if let Some(job) = self.ready.pop_front() {
            return Some(job);
        }
        let due = self.later.iter().position(|(due, _)| *due <= now)?;
        Some(self.later.remove(due).1)
    }

    pub fn next_due(&self) -> Option<Instant> {
        self.later.iter().map(|(due, _)| *due).min()
    }

    pub fn clear(&mut self) {
        self.ready.clear();
        self.later.clear();
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn the_line_is_bounded_and_keeps_its_order() {
        let mut queue = Queue::new(2, 0);
        assert_eq!(queue.push(1), Ok(()));
        assert_eq!(queue.push(2), Ok(()));
        assert_eq!(queue.push(3), Err(3));
        assert_eq!(queue.pop(Instant::now()), Some(1));
        assert_eq!(queue.push(3), Ok(()));
        assert_eq!(queue.push_at(Instant::now(), 4), Err(4));
    }

    #[test]
    fn later_jobs_wait_for_their_time_and_for_the_line() {
        let mut queue = Queue::new(2, 2);
        let now = Instant::now();
        let soon = now + Duration::from_secs(30);
        assert_eq!(queue.push_at(soon, "late"), Ok(()));
        assert_eq!(queue.pop(now), None);
        assert_eq!(queue.next_due(), Some(soon));
        assert_eq!(queue.push("first"), Ok(()));
        assert_eq!(queue.pop(soon), Some("first"));
        assert_eq!(queue.pop(soon), Some("late"));
        assert_eq!(queue.next_due(), None);
    }
}
