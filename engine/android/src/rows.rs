//! `oleroma.engine.GelSlider` and the colours of `oleroma.engine.GelChip`: how an app shows the engine's
//! settings ([`engine::host::rows`]).

use crate::chip::string;
use crate::fluid::values_of;
use engine::host::rows::{Colour, Slider};
use jni::objects::{JClass, JFloatArray, JString};
use jni::sys::{jboolean, jfloat, jint, jstring};
use jni::JNIEnv;

fn even(min: f32, max: f32, step: f32, log: jboolean) -> Slider<'static> {
    Slider {
        min,
        max,
        step,
        log: log != 0,
        last: None,
    }
}

pub extern "system" fn slider_stops(
    _env: JNIEnv,
    _c: JClass,
    min: jfloat,
    max: jfloat,
    step: jfloat,
    log: jboolean,
) -> jint {
    even(min, max, step, log).stops()
}

pub extern "system" fn slider_stop(
    _env: JNIEnv,
    _c: JClass,
    min: jfloat,
    max: jfloat,
    step: jfloat,
    log: jboolean,
    v: jfloat,
) -> jint {
    even(min, max, step, log).stop(v)
}

pub extern "system" fn slider_value(
    _env: JNIEnv,
    _c: JClass,
    min: jfloat,
    max: jfloat,
    step: jfloat,
    log: jboolean,
    k: jint,
) -> jfloat {
    even(min, max, step, log).value(k)
}

/// `last`: what the last stop is called, null for its number.
#[allow(clippy::too_many_arguments)]
pub extern "system" fn slider_text(
    mut env: JNIEnv,
    _c: JClass,
    min: jfloat,
    max: jfloat,
    step: jfloat,
    log: jboolean,
    last: JString,
    v: jfloat,
) -> jstring {
    let last = (!last.is_null())
        .then(|| env.get_string(&last).map(String::from).ok())
        .flatten();
    let slider = Slider {
        last: last.as_deref(),
        ..even(min, max, step, log)
    };
    string(&env, &slider.text(v))
}

fn named(env: &mut JNIEnv, name: &JString) -> Option<&'static Colour> {
    Colour::named(&String::from(env.get_string(name).ok()?))
}

/// Colour `name`'s label; null when there is none such.
pub extern "system" fn colour_label(mut env: JNIEnv, _c: JClass, name: JString) -> jstring {
    named(&mut env, &name).map_or(std::ptr::null_mut(), |c| string(&env, c.label))
}

/// Colour `name` with the settings `vals`, ARGB; 0 when those don't agree.
pub extern "system" fn colour_of(
    mut env: JNIEnv,
    _c: JClass,
    name: JString,
    vals: JFloatArray,
) -> jint {
    let colour = named(&mut env, &name);
    colour
        .zip(values_of(&env, &vals))
        .map_or(0, |(c, v)| c.of(&v))
}

/// Sets colour `name` in `vals` to `argb`, `own` the app's defaults. False when those don't agree.
pub extern "system" fn colour_set(
    mut env: JNIEnv,
    _c: JClass,
    name: JString,
    vals: JFloatArray,
    own: JFloatArray,
    argb: jint,
) -> jboolean {
    let (Some(c), Some(mut v), Some(own)) = (
        named(&mut env, &name),
        values_of(&env, &vals),
        values_of(&env, &own),
    ) else {
        return 0;
    };
    c.set(&mut v, &own, argb);
    env.set_float_array_region(&vals, 0, &v).is_ok() as jboolean
}
