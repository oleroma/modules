//! The live synth's mixer (the engine's `SynthMixer`) as `GelSound` plays it: the app's calls
//! go to it directly while no stream plays it, and wait in a queue the stream's callback takes
//! before each block while one does ([`crate::out`]), so the callback never waits for the app.

use engine::sound::{Output, SynthMixer};
use jni::sys::jint;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};

/// What a call asks of the mixer: the engine's, every app's.
pub(crate) use engine::play::Cmd;

/// Calls queued while a stream plays, before the callback takes them: room for this many.
pub(crate) const QUEUE: usize = 256;

pub struct GelMixer {
    /// The mixer: the app's calls use it while no stream plays it, the stream's callback alone
    /// while one does.
    m: Mutex<SynthMixer>,
    /// A stream plays it: calls go into [`queue`](Self::queue).
    streaming: AtomicBool,
    queue: Mutex<Vec<Cmd>>,
}

impl GelMixer {
    pub(crate) fn new(block: usize) -> Self {
        Self {
            m: Mutex::new(SynthMixer::new(block)),
            streaming: AtomicBool::new(false),
            queue: Mutex::new(Vec::with_capacity(QUEUE)),
        }
    }

    /// The mixer. While a stream plays it only the stream's callback takes it, so it never waits.
    pub(crate) fn mixer(&self) -> MutexGuard<'_, SynthMixer> {
        self.m.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Does `c` now, or queues it for the stream's callback while one plays the mixer.
    pub(crate) fn send(&self, c: Cmd) {
        if self.streaming.load(Ordering::Acquire) {
            self.queue.lock().unwrap_or_else(|e| e.into_inner()).push(c);
        } else {
            c.apply(&mut self.mixer());
        }
    }

    /// The calls queued since the last look, into `into` (emptied first), unless the app is
    /// queueing one this moment: then they wait for the next block, and the callback never waits.
    pub(crate) fn take(&self, into: &mut Vec<Cmd>) {
        into.clear();
        if let Ok(mut q) = self.queue.try_lock() {
            std::mem::swap(&mut *q, into);
        }
    }

    /// Holds the queue as the app does while it queues a call (tests).
    #[cfg(test)]
    pub(crate) fn hold_queue(&self) -> MutexGuard<'_, Vec<Cmd>> {
        self.queue.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A stream starts playing the mixer (true), or stopped (false): what it left queued is done now.
    pub(crate) fn stream(&self, on: bool) {
        if on {
            self.streaming.store(true, Ordering::Release);
            return;
        }
        let mut q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        self.streaming.store(false, Ordering::Release);
        let mut m = self.mixer();
        for c in q.drain(..) {
            c.apply(&mut m);
        }
    }
}

/// Sets where `m` plays (`FULL_RANGE`, `PHONE_SPEAKER`); another number plays full range.
pub(crate) fn send_to(m: Option<&GelMixer>, output: jint) {
    let o = match output {
        1 => Output::PhoneSpeaker,
        _ => Output::FullRange,
    };
    if let Some(m) = m {
        m.send(Cmd::Output(o));
    }
}
