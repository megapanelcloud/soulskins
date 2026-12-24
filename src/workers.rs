//! The plugin's own threads. Waiting for Mojang or `MineSkin` here keeps the background threads
//! free that the server shares between all plugins.

use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::logic::queue::Queue;

type Job = Box<dyn FnOnce() + Send>;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Ends waits inside a job when the plugin shuts down.
#[derive(Debug, Default)]
pub struct Stop {
    stopped: Mutex<bool>,
    wake: Condvar,
}

impl Stop {
    pub fn set(&self) {
        *lock(&self.stopped) = true;
        self.wake.notify_all();
    }

    pub fn is_set(&self) -> bool {
        *lock(&self.stopped)
    }

    /// Waits for `time`; `false` when the plugin shuts down instead.
    pub fn sleep(&self, time: Duration) -> bool {
        let (stopped, _) = self
            .wake
            .wait_timeout_while(lock(&self.stopped), time, |stopped| !*stopped)
            .unwrap_or_else(PoisonError::into_inner);
        !*stopped
    }
}

struct State {
    queue: Queue<Job>,
    stopped: bool,
}

struct Shared {
    state: Mutex<State>,
    wake: Condvar,
}

/// A few threads that work off a bounded queue.
pub struct Pool {
    shared: Arc<Shared>,
    threads: Mutex<Vec<JoinHandle<()>>>,
}

/// How often a stop looks whether the running jobs have ended.
const STOP_CHECK: Duration = Duration::from_millis(10);

/// The queue is full or the plugin shuts down.
#[derive(Debug, PartialEq, Eq)]
pub struct Refused;

impl Pool {
    pub fn start(name: &str, threads: usize, ready: usize, later: usize) -> io::Result<Pool> {
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                queue: Queue::new(ready, later),
                stopped: false,
            }),
            wake: Condvar::new(),
        });
        let threads = (0..threads)
            .map(|number| {
                let shared = Arc::clone(&shared);
                thread::Builder::new()
                    .name(format!("{name}-{number}"))
                    .spawn(move || work(&shared))
            })
            .collect::<io::Result<Vec<_>>>()?;
        Ok(Pool {
            shared,
            threads: Mutex::new(threads),
        })
    }

    fn add(&self, push: impl FnOnce(&mut Queue<Job>) -> Result<(), Job>) -> Result<(), Refused> {
        let mut state = lock(&self.shared.state);
        if state.stopped || push(&mut state.queue).is_err() {
            return Err(Refused);
        }
        self.shared.wake.notify_one();
        Ok(())
    }

    pub fn run(&self, job: impl FnOnce() + Send + 'static) -> Result<(), Refused> {
        self.add(|queue| queue.push(Box::new(job)))
    }

    /// Runs the job once `delay` has passed.
    pub fn run_after(
        &self,
        delay: Duration,
        job: impl FnOnce() + Send + 'static,
    ) -> Result<(), Refused> {
        let due = Instant::now() + delay;
        self.add(|queue| queue.push_at(due, Box::new(job)))
    }

    /// Drops what still waits and takes no new jobs; running ones go on.
    pub fn close(&self) {
        {
            let mut state = lock(&self.shared.state);
            state.stopped = true;
            state.queue.clear();
        }
        self.shared.wake.notify_all();
    }

    /// Waits until `deadline` for the running jobs of a closed pool. A thread that is still busy
    /// then, with a service that hangs, is left behind: the server never unloads the library, and
    /// the job ends by itself after the timeout of its request. Returns how many were left.
    pub fn join_until(&self, deadline: Instant) -> usize {
        let mut threads = lock(&self.threads);
        while !threads.iter().all(JoinHandle::is_finished) && Instant::now() < deadline {
            thread::sleep(STOP_CHECK);
        }
        let mut left = 0;
        for thread in threads.drain(..) {
            if thread.is_finished() {
                // A thread only ends early by a panic, which was reported then.
                let _ = thread.join();
            } else {
                left += 1;
            }
        }
        left
    }
}

/// The next job, waiting for one; `None` when the pool stops.
fn next(shared: &Shared) -> Option<Job> {
    let mut state = lock(&shared.state);
    loop {
        if state.stopped {
            return None;
        }
        let now = Instant::now();
        if let Some(job) = state.queue.pop(now) {
            return Some(job);
        }
        state = match state.queue.next_due() {
            Some(due) => {
                shared
                    .wake
                    .wait_timeout(state, due.saturating_duration_since(now))
                    .unwrap_or_else(PoisonError::into_inner)
                    .0
            }
            None => shared
                .wake
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner),
        };
    }
}

fn work(shared: &Shared) {
    while let Some(job) = next(shared) {
        // One failed job must not cost the pool a thread; the panic hook reports it.
        let _ = catch_unwind(AssertUnwindSafe(job));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    const PATIENCE: Duration = Duration::from_secs(5);

    #[test]
    fn a_hanging_job_is_left_behind_at_the_deadline() {
        let pool = Pool::start("test", 1, 1, 1).unwrap();
        let (started, running) = mpsc::channel();
        let (release, hold) = mpsc::channel::<()>();
        pool.run(move || {
            started.send(()).unwrap();
            let _ = hold.recv_timeout(PATIENCE);
        })
        .unwrap();
        running.recv_timeout(PATIENCE).unwrap();
        let start = Instant::now();
        pool.close();
        assert_eq!(pool.join_until(start + Duration::from_millis(100)), 1);
        assert!(start.elapsed() < PATIENCE);
        release.send(()).unwrap();
    }

    #[test]
    fn a_full_queue_refuses_and_stop_waits_for_running_jobs() {
        let pool = Pool::start("test", 1, 1, 1).unwrap();
        let (started, running) = mpsc::channel();
        let (release, hold) = mpsc::channel::<()>();
        let (done, finished) = mpsc::channel();
        pool.run(move || {
            started.send(()).unwrap();
            hold.recv_timeout(PATIENCE).unwrap();
            done.send(()).unwrap();
        })
        .unwrap();
        running.recv_timeout(PATIENCE).unwrap();
        assert_eq!(pool.run(|| {}), Ok(()));
        assert_eq!(pool.run(|| {}), Err(Refused));
        release.send(()).unwrap();
        pool.close();
        assert_eq!(pool.join_until(Instant::now() + PATIENCE), 0);
        assert_eq!(finished.try_recv(), Ok(()));
        assert_eq!(pool.run(|| {}), Err(Refused));
    }

    #[test]
    fn delayed_jobs_run_and_a_panic_keeps_the_thread() {
        let pool = Pool::start("test", 1, 4, 4).unwrap();
        let (done, finished) = mpsc::channel();
        pool.run(|| panic!("test")).unwrap();
        let start = Instant::now();
        let delay = Duration::from_millis(50);
        pool.run_after(delay, move || done.send(start.elapsed()).unwrap())
            .unwrap();
        assert!(finished.recv_timeout(PATIENCE).unwrap() >= delay);
        pool.close();
        assert_eq!(pool.join_until(Instant::now() + PATIENCE), 0);
    }

    #[test]
    fn stop_ends_a_sleep() {
        let stop = Arc::new(Stop::default());
        assert!(stop.sleep(Duration::from_millis(1)));
        let other = Arc::clone(&stop);
        let sleeper = thread::spawn(move || other.sleep(Duration::from_secs(60)));
        stop.set();
        assert!(!sleeper.join().unwrap());
        assert!(stop.is_set());
    }
}
