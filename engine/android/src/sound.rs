//! The live synth's mixer (the engine's `SynthMixer`) as `GelSound` plays it: the app's calls
//! go to it directly while no stream plays it, and wait in a queue the stream's callback takes
//! before each block while one does ([`crate::out`]), so the callback never waits for the app.

use crate::out::now_ns;
use engine::sound::{Output, SynthMixer, SR};
use jni::sys::jint;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};

/// What a call asks of the mixer: the engine's, every app's.
pub(crate) use engine::play::Cmd;

/// Calls queued while a stream plays, before the callback takes them: room for this many.
pub(crate) const QUEUE: usize = 256;

/// How a stream came to stop playing the mixer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stopped {
    /// Closed, all it had to play played.
    Quiet,
    /// It died under what it played (its device went away): the rest of that is over with it.
    Died,
    /// It never opened: what was to play on it is over.
    Refused,
}

pub struct GelMixer {
    /// The mixer: the app's calls use it while no stream plays it, the stream's callback alone
    /// while one does.
    m: Mutex<SynthMixer>,
    /// A stream plays it: calls go into [`queue`](Self::queue).
    streaming: AtomicBool,
    /// It starts anew once its stream stopped ([`restart`](Self::restart)); set with the queue held.
    anew: AtomicBool,
    queue: Mutex<Vec<Cmd>>,
    /// While no stream plays it: up to when its clock has run, ns ([`rest`](Self::rest)).
    rested: Mutex<i64>,
}

impl GelMixer {
    pub(crate) fn new(block: usize) -> Self {
        Self {
            m: Mutex::new(SynthMixer::new(block)),
            streaming: AtomicBool::new(false),
            anew: AtomicBool::new(false),
            queue: Mutex::new(Vec::with_capacity(QUEUE)),
            rested: Mutex::new(now_ns()),
        }
    }

    /// The mixer. While a stream plays it only the stream's callback takes it, so it never waits.
    pub(crate) fn mixer(&self) -> MutexGuard<'_, SynthMixer> {
        self.m.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The mixer's clock runs on with no stream to run it, so a sound's gap and an event's
    /// envelope end in their own time.
    fn rest(&self, m: &mut SynthMixer) {
        let mut rested = self.rested.lock().unwrap_or_else(|e| e.into_inner());
        let now = now_ns();
        m.rest(((now - *rested) as f64 * f64::from(SR) / 1e9) as i64);
        *rested = now;
    }

    /// The mixer made anew, for the same speaker: silent, with no settings. True while a stream
    /// plays it: it is once that stream stopped, and the calls from now on wait for it.
    pub(crate) fn restart(&self) -> bool {
        let mut q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        if self.streaming.load(Ordering::Acquire) {
            q.retain(|c| matches!(c, Cmd::Output(_)));
            self.anew.store(true, Ordering::Release);
            return true;
        }
        Self::remake(&mut self.mixer());
        false
    }

    fn remake(m: &mut SynthMixer) {
        let output = m.output;
        *m = SynthMixer::new(m.block);
        m.output = output;
    }

    /// Does `c` now, or queues it for the stream's callback while one plays the mixer. True when
    /// no stream plays it and it has something to play now: open one.
    pub(crate) fn send(&self, c: Cmd) -> bool {
        loop {
            {
                let mut q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
                if self.streaming.load(Ordering::Acquire) {
                    q.push(c);
                    return false;
                }
            }
            let mut m = self.mixer();
            // A stream may have started meanwhile: then the mixer is its callback's.
            if !self.streaming.load(Ordering::Acquire) {
                self.rest(&mut m);
                c.apply(&mut m);
                return m.calls();
            }
        }
    }

    /// The calls queued since the last look, into `into` (emptied first), unless the app is
    /// queueing one this moment: then they wait for the next block, and the callback never waits.
    pub(crate) fn take(&self, into: &mut Vec<Cmd>) {
        into.clear();
        if let Ok(mut q) = self.queue.try_lock() {
            if self.anew.load(Ordering::Acquire) {
                return;
            }
            std::mem::swap(&mut *q, into);
        }
    }

    /// Holds the queue as the app does while it queues a call (tests).
    #[cfg(test)]
    pub(crate) fn hold_queue(&self) -> MutexGuard<'_, Vec<Cmd>> {
        self.queue.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A stream starts playing the mixer.
    pub(crate) fn started(&self) {
        let mut m = self.mixer();
        self.rest(&mut m);
        self.streaming.store(true, Ordering::Release);
    }

    /// The stream stopped playing the mixer, `how`: what it left queued is done now. True when
    /// the mixer has something to play again (a call that came as the stream closed).
    pub(crate) fn stopped(&self, how: Stopped) -> bool {
        let mut q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        self.streaming.store(false, Ordering::Release);
        *self.rested.lock().unwrap_or_else(|e| e.into_inner()) = now_ns();
        let mut m = self.mixer();
        if how == Stopped::Died {
            m.reset();
        }
        if self.anew.swap(false, Ordering::AcqRel) {
            Self::remake(&mut m);
        }
        for c in q.drain(..) {
            c.apply(&mut m);
        }
        if how == Stopped::Refused {
            m.reset();
        }
        m.calls()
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
