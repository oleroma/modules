//! `oleroma.engine.Tune`: live tuning (engine `tune`). The app names its tune file once; the engine
//! watches it on a thread of its own, and the app polls the generation once a frame.

use jni::objects::{JClass, JString};
use jni::sys::{jint, jstring};
use jni::JNIEnv;
use std::path::PathBuf;

/// Starts watching the tune file at `path` (and writes the knob list next to it).
pub extern "system" fn tune_watch(mut env: JNIEnv, _c: JClass, path: JString) {
    let Ok(p) = env.get_string(&path) else { return };
    engine::tune::watch(&PathBuf::from(String::from(p)));
}

/// Goes up by one each time the tuned values change.
pub extern "system" fn tune_generation(_env: JNIEnv, _c: JClass) -> jint {
    engine::tune::generation() as jint
}

/// One line on what the last look at the tune file found.
pub extern "system" fn tune_status<'a>(env: JNIEnv<'a>, _c: JClass) -> jstring {
    match env.new_string(engine::tune::status()) {
        Ok(s) => s.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

/// The look as AGSL from this library, so an engine file pushed to the phone brings its own look.
pub extern "system" fn look_agsl<'a>(env: JNIEnv<'a>, _c: JClass) -> jstring {
    match env.new_string(engine::look::AGSL) {
        Ok(s) => s.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}
