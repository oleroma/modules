//! `oleroma.engine.Work`: how much the engine has worked (engine `work`), read whenever the app
//! likes.

use engine::work::{now, COUNTS};
use jni::objects::{JClass, JLongArray};
use jni::sys::{jint, jlong};
use jni::JNIEnv;

/// The totals so far into `out`, in `COUNTS`' order, as many as it has room for: how many there are.
pub extern "system" fn work_read(env: JNIEnv, _c: JClass, out: JLongArray) -> jint {
    let w = now();
    let totals = COUNTS.map(|(c, _)| w.get(c) as jlong);
    let room = env.get_array_length(&out).unwrap_or(0).max(0) as usize;
    let n = totals.len().min(room);
    match env.set_long_array_region(&out, 0, &totals[..n]) {
        Ok(()) => n as jint,
        Err(_) => 0,
    }
}
