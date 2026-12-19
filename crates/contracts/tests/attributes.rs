//! The attributes must leave the annotated function unchanged.

use estran_contracts::{ensures, requires};

#[requires(i32::MIN / 2 <= x && x <= i32::MAX / 2)]
#[ensures(result % 2 == 0)]
fn double(x: i32) -> i32 {
    x.wrapping_mul(2)
}

#[requires(a + b <= i32::MAX)]
fn add(a: i32, b: i32) -> i32 {
    a.wrapping_add(b)
}

#[test]
fn attributes_leave_the_function_unchanged() {
    assert_eq!(double(21), 42);
    assert_eq!(add(40, 2), 42);
}
