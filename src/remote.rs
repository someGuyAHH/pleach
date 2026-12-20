//! Reaching a [`Ui`] from other threads.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::ui::Ui;

type Job = Box<dyn FnOnce(&mut Ui) + Send>;
type Wake = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
struct Queue {
    jobs: Vec<Job>,
    wake: Option<Wake>,
    closed: bool,
}

/// Runs closures on the interface's thread. Get one from [`Ui::remote`], and clone it freely.
///
/// ```
/// use std::thread;
/// use pleach::prelude::*;
///
/// fn load(ui: &mut Ui, status: Handle<Label>) {
///     let remote = ui.remote();
///     thread::spawn(move || {
///         let text = std::fs::read_to_string("notes.txt").unwrap_or_default();
///         remote.run(move |ui| ui[status].set_text(text));
///     });
/// }
/// ```
#[derive(Clone)]
pub struct Remote(Arc<Mutex<Queue>>);

impl Remote {
    /// Queues `f` and wakes the interface. Closures run in the order they were queued, and all that
    /// are waiting run together, before the next redraw.
    ///
    /// `f` never runs inside this call, not even on the interface's own thread, and no lock is held
    /// while it runs. So this is safe to call from the callbacks of other libraries.
    ///
    /// Returns `false`, and drops `f`, once the window has closed. A closure that is still waiting
    /// then is dropped as well.
    pub fn run(&self, f: impl FnOnce(&mut Ui) + Send + 'static) -> bool {
        let job: Job = Box::new(f);
        let mut queue = self.lock();
        if queue.closed {
            // Dropping `job` runs foreign code, which must not find the queue locked.
            drop(queue);
            return false;
        }
        queue.jobs.push(job);
        // The others were announced by the first one.
        let wake = if queue.jobs.len() == 1 { queue.wake.clone() } else { None };
        drop(queue);
        if let Some(wake) = wake {
            wake();
        }
        true
    }

    /// Whether the interface is gone.
    pub(crate) fn is_closed(&self) -> bool {
        self.lock().closed
    }

    fn lock(&self) -> MutexGuard<'_, Queue> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The receiving end, owned by the [`Ui`]. Dropping it turns every [`Remote`] away.
pub(crate) struct Inbox(Remote);

impl Inbox {
    pub fn new() -> Self {
        Inbox(Remote(Arc::default()))
    }

    pub fn remote(&self) -> Remote {
        self.0.clone()
    }

    pub fn take(&self) -> Vec<Job> {
        std::mem::take(&mut self.0.lock().jobs)
    }

    pub fn on_wake(&self, wake: Wake) {
        let mut queue = self.0.lock();
        queue.wake = Some(wake.clone());
        let waiting = !queue.jobs.is_empty();
        drop(queue);
        if waiting {
            wake();
        }
    }

    pub fn close(&self) {
        let mut queue = self.0.lock();
        queue.closed = true;
        let rest = (std::mem::take(&mut queue.jobs), queue.wake.take());
        drop(queue);
        drop(rest);
    }
}

impl Drop for Inbox {
    fn drop(&mut self) {
        self.close();
    }
}
