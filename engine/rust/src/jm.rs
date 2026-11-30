//! Java and Kotlin's maths on `f32`, so ports give swipely's numbers bit for bit: `Math.min` and
//! `max` (NaN wins, -0 below +0), `coerceIn`, `Math.round`, `java.util.Random`, and the functions
//! Kotlin works out through `double` on a `Float`.

/// `Math.min(float, float)`.
#[inline]
pub fn min(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        f32::NAN
    } else if a == 0.0 && b == 0.0 {
        if a.is_sign_negative() {
            a
        } else {
            b
        }
    } else if a <= b {
        a
    } else {
        b
    }
}

/// `Math.max(float, float)`.
#[inline]
pub fn max(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        f32::NAN
    } else if a == 0.0 && b == 0.0 {
        if a.is_sign_negative() {
            b
        } else {
            a
        }
    } else if a >= b {
        a
    } else {
        b
    }
}

/// Kotlin's `Float.coerceIn(lo, hi)` (NaN stays NaN).
#[inline]
pub fn coerce(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

/// Kotlin's `Int.coerceIn(lo, hi)`.
#[inline]
pub fn coerce_i(x: i32, lo: i32, hi: i32) -> i32 {
    x.clamp(lo, hi)
}

/// `Math.round(float)`.
#[inline]
pub fn round(x: f32) -> i32 {
    if x.is_nan() {
        return 0;
    }
    let f = x.floor();
    (if x - f >= 0.5 { f + 1.0 } else { f }) as i32
}

/// Kotlin's `sign(Float)`.
#[inline]
pub fn sign(x: f32) -> f32 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        x
    }
}

#[inline]
pub fn exp(x: f32) -> f32 {
    (x as f64).exp() as f32
}
#[inline]
pub fn ln(x: f32) -> f32 {
    (x as f64).ln() as f32
}
#[inline]
pub fn sin(x: f32) -> f32 {
    (x as f64).sin() as f32
}
#[inline]
pub fn cos(x: f32) -> f32 {
    (x as f64).cos() as f32
}
#[inline]
pub fn acos(x: f32) -> f32 {
    (x as f64).acos() as f32
}
#[inline]
pub fn atan2(y: f32, x: f32) -> f32 {
    (y as f64).atan2(x as f64) as f32
}
#[inline]
pub fn hypot(x: f32, y: f32) -> f32 {
    (x as f64).hypot(y as f64) as f32
}
#[inline]
pub fn sqrt(x: f32) -> f32 {
    x.sqrt()
}
#[inline]
pub fn floor(x: f32) -> f32 {
    x.floor()
}
#[inline]
pub fn ceil(x: f32) -> f32 {
    x.ceil()
}

/// `java.util.Random`: the same numbers from the same seed.
#[derive(Clone, Debug)]
pub struct JRandom {
    seed: i64,
}

impl JRandom {
    const MUL: i64 = 0x5DEECE66D;
    const MASK: i64 = (1 << 48) - 1;

    pub fn new(seed: i64) -> Self {
        Self {
            seed: (seed ^ Self::MUL) & Self::MASK,
        }
    }

    fn next(&mut self, bits: u32) -> i32 {
        self.seed = (self.seed.wrapping_mul(Self::MUL).wrapping_add(0xB)) & Self::MASK;
        (self.seed >> (48 - bits)) as i32
    }

    pub fn next_float(&mut self) -> f32 {
        self.next(24) as f32 / (1 << 24) as f32
    }

    pub fn next_boolean(&mut self) -> bool {
        self.next(1) != 0
    }

    pub fn next_int(&mut self) -> i32 {
        self.next(32)
    }

    /// `nextDouble()`.
    pub fn next_double(&mut self) -> f64 {
        let hi = (self.next(26) as i64) << 27;
        let lo = self.next(27) as i64;
        (hi + lo) as f64 * (1.0f64 / (1i64 << 53) as f64)
    }
}
