//! `oleroma.engine.Tune`: live tuning (engine `tune`). The app names its tune file once; the engine
//! watches it on a thread of its own, and the app polls the generation once a frame.

use jni::objects::{JClass, JFloatArray, JString};
use jni::sys::{jint, jintArray, jstring};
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

/// The dome over a shape (`engine::look::dome::map`) from its signed distance at each of `w` by `h`
/// cells, in cells: a bitmap's pixels (ARGB), or null when the sizes don't agree.
pub extern "system" fn look_dome(
    env: JNIEnv,
    _c: JClass,
    sd: JFloatArray,
    w: jint,
    h: jint,
) -> jintArray {
    let none = std::ptr::null_mut();
    let (w, h) = (w.max(0) as usize, h.max(0) as usize);
    let mut d = vec![0.0; w * h];
    if env.get_array_length(&sd).ok() != Some((w * h) as jint)
        || env.get_float_array_region(&sd, 0, &mut d).is_err()
    {
        return none;
    }
    let argb: Vec<jint> = engine::look::dome::map(&d, w, h)
        .chunks(4)
        .map(|p| jint::from_be_bytes([p[3], p[0], p[1], p[2]]))
        .collect();
    let Ok(out) = env.new_int_array(argb.len() as jint) else {
        return none;
    };
    match env.set_int_array_region(&out, 0, &argb) {
        Ok(()) => out.into_raw(),
        Err(_) => none,
    }
}

/// An app's goo defaults from the engine in use (`engine::host::profile`): its own settings as one
/// JSON object, `{"key": value}`; "" for an app with no profile.
pub extern "system" fn profile_json<'a>(mut env: JNIEnv<'a>, _c: JClass, app: JString) -> jstring {
    let app = env.get_string(&app).map(String::from).unwrap_or_default();
    let text = engine::host::profile::values(&app)
        .map(|v| engine::host::profile::app_json(&app, &v))
        .unwrap_or_default();
    match env.new_string(text) {
        Ok(s) => s.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}
