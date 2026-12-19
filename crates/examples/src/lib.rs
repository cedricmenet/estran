//! Small functions used as analysis targets and extraction fixtures.
//!
//! Each function isolates one case from the specification. The comment above
//! it states the domain estran is expected to infer. Several of them can
//! overflow or panic on purpose: that is what they are here to show.

/// Expected domain: `i32::MIN / 2 <= x <= i32::MAX / 2`.
pub fn double(x: i32) -> i32 {
    x * 2
}

/// Expected domain: `i32::MIN / 2 - 10 <= x <= i32::MAX / 2 - 10`.
pub fn shifted_double(x: i32) -> i32 {
    double(x + 10)
}

/// Expected domain: `i32::MIN <= a + b <= i32::MAX`, a relation between the
/// two parameters.
pub fn add(a: i32, b: i32) -> i32 {
    a + b
}

/// Expected domain: `b != 0`, and not (`a == i32::MIN` and `b == -1`).
pub fn divide(a: i32, b: i32) -> i32 {
    a / b
}

/// Expected domain: `a >= b`.
pub fn unsigned_sub(a: u32, b: u32) -> u32 {
    a - b
}

/// Expected domain: `0 <= x <= 255`.
pub fn narrow(x: i32) -> u8 {
    x as u8
}

/// Expected domain: everything. The mask proves the conversion is lossless.
pub fn low_byte(x: u32) -> u8 {
    (x & 0xFF) as u8
}

/// Expected domain: `i32::MIN / 2 <= x <= i32::MAX / 2`. The `unwrap` must
/// be treated exactly like the bare multiplication.
pub fn double_unwrap(x: i32) -> i32 {
    x.checked_mul(2).unwrap()
}

/// Expected domain: everything. The guard makes the multiplication safe.
pub fn guarded_double(x: i32) -> i32 {
    if (i32::MIN / 2..=i32::MAX / 2).contains(&x) {
        x * 2
    } else {
        i32::MAX
    }
}

/// Expected domain: `n > 0`, taken from the assertion.
pub fn asserted(n: i32) -> i32 {
    assert!(n > 0);
    100 / n
}

/// Expected domain: `i < t.len()`.
pub fn slice_index(t: &[i32], i: usize) -> i32 {
    t[i]
}

/// Expected domain: `i < v.len()`. In MIR this is a call into the standard
/// library, not a primitive indexing operation.
#[allow(clippy::ptr_arg)]
pub fn vec_index(v: &Vec<i32>, i: usize) -> i32 {
    v[i]
}

/// Expected domain: depends on `T`. Analysed once per instantiation.
pub fn generic_sum<T: std::ops::Add<Output = T>>(a: T, b: T) -> T {
    a + b
}

/// Instantiates `generic_sum` at `i32`: same domain as `add`.
pub fn sum_i32(a: i32, b: i32) -> i32 {
    generic_sum(a, b)
}

/// Instantiates `generic_sum` at `u8`: `a + b <= 255`.
pub fn sum_u8(a: u8, b: u8) -> u8 {
    generic_sum(a, b)
}
