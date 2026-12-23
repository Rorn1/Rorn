use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

struct QueueState<T> {
    queue: VecDeque<T>,
    closed: bool,
}

struct Shared<T> {
    capacity: usize,
    state: Mutex<QueueState<T>>,
    readable: Condvar,
}

pub struct Sender<T> {
    shared: Arc<Shared<T>>,
}

pub struct Receiver<T> {
    shared: Arc<Shared<T>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelError {
    ZeroCapacity,
    Poisoned,
}

#[derive(Debug, PartialEq, Eq)]
pub enum TrySendError<T> {
    Full(T),
    Closed(T),
    Poisoned(T),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TryRecvError {
    Empty,
    Closed,
    Poisoned,
}

pub fn bounded<T>(capacity: usize) -> Result<(Sender<T>, Receiver<T>), ChannelError> {
    if capacity == 0 {
        return Err(ChannelError::ZeroCapacity);
    }
    let shared = Arc::new(Shared {
        capacity,
        state: Mutex::new(QueueState {
            queue: VecDeque::with_capacity(capacity),
            closed: false,
        }),
        readable: Condvar::new(),
    });
    Ok((
        Sender {
            shared: Arc::clone(&shared),
        },
        Receiver { shared },
    ))
}

impl<T> Clone for Sender<T> {
    fn clone(&self) -> Self {
        Self {
            shared: Arc::clone(&self.shared),
        }
    }
}

impl<T> Clone for Receiver<T> {
    fn clone(&self) -> Self {
        Self {
            shared: Arc::clone(&self.shared),
        }
    }
}

impl<T> Sender<T> {
    pub fn try_send(&self, value: T) -> Result<(), TrySendError<T>> {
        let Ok(mut state) = self.shared.state.lock() else {
            return Err(TrySendError::Poisoned(value));
        };
        if state.closed {
            return Err(TrySendError::Closed(value));
        }
        if state.queue.len() == self.shared.capacity {
            return Err(TrySendError::Full(value));
        }
        state.queue.push_back(value);
        self.shared.readable.notify_one();
        Ok(())
    }

    pub fn close(&self) -> Result<(), ChannelError> {
        let mut state = self.shared.state.lock().map_err(|_| ChannelError::Poisoned)?;
        state.closed = true;
        self.shared.readable.notify_all();
        Ok(())
    }
}

impl<T> Receiver<T> {
    pub fn recv(&self) -> Result<Option<T>, ChannelError> {
        let mut state = self.shared.state.lock().map_err(|_| ChannelError::Poisoned)?;
        loop {
            if let Some(value) = state.queue.pop_front() {
                return Ok(Some(value));
            }
            if state.closed {
                return Ok(None);
            }
            state = self
                .shared
                .readable
                .wait(state)
                .map_err(|_| ChannelError::Poisoned)?;
        }
    }

    pub fn try_recv(&self) -> Result<T, TryRecvError> {
        let mut state = self
            .shared
            .state
            .lock()
            .map_err(|_| TryRecvError::Poisoned)?;
        if let Some(value) = state.queue.pop_front() {
            return Ok(value);
        }
        if state.closed {
            Err(TryRecvError::Closed)
        } else {
            Err(TryRecvError::Empty)
        }
    }

    pub fn close(&self) -> Result<(), ChannelError> {
        let mut state = self.shared.state.lock().map_err(|_| ChannelError::Poisoned)?;
        state.closed = true;
        self.shared.readable.notify_all();
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TaskPanicked;

pub struct TaskGroup {
    tasks: Vec<JoinHandle<()>>,
}

impl TaskGroup {
    pub fn new() -> Self {
        Self { tasks: Vec::new() }
    }

    pub fn spawn<F>(&mut self, task: F)
    where
        F: FnOnce() + Send + 'static,
    {
        self.tasks.push(thread::spawn(task));
    }

    pub fn join_all(&mut self) -> Result<(), TaskPanicked> {
        let mut panicked = false;
        for task in self.tasks.drain(..) {
            panicked |= task.join().is_err();
        }
        if panicked {
            Err(TaskPanicked)
        } else {
            Ok(())
        }
    }

    pub fn active_tasks(&self) -> usize {
        self.tasks.len()
    }
}

impl Default for TaskGroup {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for TaskGroup {
    fn drop(&mut self) {
        for task in self.tasks.drain(..) {
            let _ = task.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{bounded, ChannelError, TaskGroup, TryRecvError, TrySendError};
    use std::sync::{atomic::{AtomicUsize, Ordering}, Arc, Mutex};
    use std::thread;

    #[test]
    fn bounded_fifo_reports_full_and_drains_after_close() {
        let (sender, receiver) = bounded(2).expect("positive capacity");
        sender.try_send(10).expect("first item");
        sender.try_send(20).expect("second item");
        assert_eq!(sender.try_send(30), Err(TrySendError::Full(30)));
        sender.close().expect("close channel");
        assert_eq!(receiver.recv().expect("receive"), Some(10));
        assert_eq!(receiver.recv().expect("receive"), Some(20));
        assert_eq!(receiver.recv().expect("closed and empty"), None);
        assert_eq!(sender.try_send(40), Err(TrySendError::Closed(40)));
    }

    #[test]
    fn receiver_blocks_until_a_sender_publishes_or_closes() {
        let (sender, receiver) = bounded(1).expect("positive capacity");
        let producer = thread::spawn(move || {
            sender.try_send(42).expect("send to empty queue");
        });
        assert_eq!(receiver.recv().expect("receive"), Some(42));
        producer.join().expect("producer task");
    }

    #[test]
    fn cloned_producers_and_receivers_share_the_bounded_queue() {
        let (sender, receiver) = bounded(128).expect("capacity holds all test messages");
        let received = Arc::new(Mutex::new(Vec::new()));
        let receiver_a = receiver.clone();
        let received_a = Arc::clone(&received);
        let consumer_a = thread::spawn(move || {
            while let Some(value) = receiver_a.recv().expect("receive") {
                received_a.lock().expect("results lock").push(value);
            }
        });
        let receiver_b = receiver.clone();
        let received_b = Arc::clone(&received);
        let consumer_b = thread::spawn(move || {
            while let Some(value) = receiver_b.recv().expect("receive") {
                received_b.lock().expect("results lock").push(value);
            }
        });

        let mut producers = Vec::new();
        for producer_id in 0..2 {
            let sender = sender.clone();
            producers.push(thread::spawn(move || {
                for sequence in 0..50 {
                    sender
                        .try_send(producer_id * 50 + sequence)
                        .expect("bounded queue has sufficient capacity");
                }
            }));
        }
        for producer in producers {
            producer.join().expect("producer");
        }
        sender.close().expect("close channel");
        consumer_a.join().expect("first consumer");
        consumer_b.join().expect("second consumer");

        let mut values = received.lock().expect("results lock").clone();
        values.sort_unstable();
        assert_eq!(values, (0..100).collect::<Vec<_>>());
    }

    #[test]
    fn task_group_joins_tasks_and_reports_panics() {
        let counter = Arc::new(AtomicUsize::new(0));
        let mut group = TaskGroup::new();
        for _ in 0..4 {
            let counter = Arc::clone(&counter);
            group.spawn(move || {
                counter.fetch_add(1, Ordering::SeqCst);
            });
        }
        assert_eq!(group.active_tasks(), 4);
        group.join_all().expect("all tasks complete");
        assert_eq!(counter.load(Ordering::SeqCst), 4);
        assert_eq!(group.active_tasks(), 0);

        group.spawn(|| panic!("expected task panic"));
        assert_eq!(group.join_all(), Err(super::TaskPanicked));
    }

    #[test]
    fn zero_capacity_is_rejected() {
        assert_eq!(bounded::<u8>(0).err(), Some(ChannelError::ZeroCapacity));
    }

    #[test]
    fn empty_open_channel_is_not_reported_as_closed() {
        let (_sender, receiver) = bounded::<u8>(1).expect("positive capacity");
        assert_eq!(receiver.try_recv(), Err(TryRecvError::Empty));
    }
}
