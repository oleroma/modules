//! What every bridged object shares with its Java object: handles, and one direct buffer.

use jni::objects::JByteBuffer;
use jni::sys::jlong;
use jni::JNIEnv;

/// The object behind a handle. `T` must be the type the handle was made for: each Java class only
/// ever passes its own handles.
pub fn obj<'a, T>(h: jlong) -> Option<&'a mut T> {
    // SAFETY: a non-zero handle is one this bridge returned for a `T` and hasn't freed (the Java
    // class zeroes its handle on free and never passes a freed one).
    unsafe { (h as *mut T).as_mut() }
}

/// The object behind a handle, shared: for objects that two threads use at once, each through
/// its own lock (the mixer and its audio stream).
pub fn shared<'a, T>(h: jlong) -> Option<&'a T> {
    // SAFETY: as in `obj`.
    unsafe { (h as *const T).as_ref() }
}

pub fn new<T>(t: T) -> jlong {
    Box::into_raw(Box::new(t)) as jlong
}

pub fn free<T>(h: jlong) {
    if h != 0 {
        // SAFETY: as in `obj`; freed once.
        drop(unsafe { Box::from_raw(h as *mut T) });
    }
}

/// A Java object's direct buffer: `IN` floats Java writes before a call (what isn't a single
/// number), then `OUT` floats the object writes after every call that changes it.
pub struct Io<const IN: usize, const OUT: usize> {
    ptr: *mut f32,
}

impl<const IN: usize, const OUT: usize> Default for Io<IN, OUT> {
    fn default() -> Self {
        Self {
            ptr: std::ptr::null_mut(),
        }
    }
}

impl<const IN: usize, const OUT: usize> Io<IN, OUT> {
    /// Takes the Java object's buffer. Whether it was big enough (and aligned for floats).
    pub fn bind(&mut self, env: &JNIEnv, buf: &JByteBuffer) -> bool {
        let (Ok(ptr), Ok(cap)) = (
            env.get_direct_buffer_address(buf),
            env.get_direct_buffer_capacity(buf),
        ) else {
            return false;
        };
        if cap < (IN + OUT) * 4 || !(ptr as usize).is_multiple_of(4) {
            return false;
        }
        self.ptr = ptr as *mut f32;
        true
    }

    /// What Java wrote; None until bound.
    pub fn input(&self) -> Option<[f32; IN]> {
        if self.ptr.is_null() {
            return None;
        }
        let mut a = [0f32; IN];
        // SAFETY: `ptr` points at a direct buffer of at least IN + OUT floats that the Java object
        // holds for as long as this handle lives (checked by `bind`).
        a.copy_from_slice(unsafe { std::slice::from_raw_parts(self.ptr, IN) });
        Some(a)
    }

    /// The `n` floats Java wrote from `at` on; None until bound, or past what it writes.
    pub fn words(&self, at: usize, n: usize) -> Option<&[f32]> {
        let fits = !self.ptr.is_null() && at + n <= IN;
        // SAFETY: as in `input`.
        fits.then(|| unsafe { std::slice::from_raw_parts(self.ptr.add(at), n) })
    }

    /// Where the state goes; None until bound.
    pub fn out(&mut self) -> Option<&mut [f32]> {
        // SAFETY: as in `input`.
        (!self.ptr.is_null())
            .then(|| unsafe { std::slice::from_raw_parts_mut(self.ptr.add(IN), OUT) })
    }
}
