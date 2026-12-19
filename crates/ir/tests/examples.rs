//! Hand-built IR for the functions of `crates/examples`, with snapshots of
//! the textual form and the expected fallible operations.

use estran_ir::{
    ArithOp, BitOp, CmpOp, Fallible, Function, FunctionBuilder, FunctionId, IntTy, Location,
    Operand, Overflow, Rvalue, Ty, Variant,
};

const I32: Ty = Ty::Int(IntTy::I32);
const U8: Ty = Ty::Int(IntTy::U8);
const U32: Ty = Ty::Int(IntTy::U32);
const USIZE: Ty = Ty::Int(IntTy::USIZE);

fn i32c(value: i32) -> Operand {
    Operand::int(value, IntTy::I32)
}

/// Fallible operations as `(block, statement index, kind)`.
fn fallible(f: &Function) -> Vec<(u32, usize, Fallible)> {
    f.fallible_ops()
        .into_iter()
        .map(|op| (op.location.block.0, op.location.statement, op.kind))
        .collect()
}

/// Checks validity, the snapshot and the fallible operations of `f`.
#[track_caller]
fn check(f: &Function, snapshot: &str, expected: &[(u32, usize, Fallible)]) {
    assert_eq!(f.validate(), [], "{f}");
    assert_eq!(f.to_string(), snapshot.trim_start_matches('\n'), "{f}");
    assert_eq!(fallible(f), expected, "{f}");
}

fn double() -> Function {
    let mut b = FunctionBuilder::new("examples::double", I32);
    let x = b.param("x", I32);
    let bb0 = b.entry();
    let mul = Rvalue::strict(ArithOp::Mul, IntTy::I32, x, i32c(2));
    b.assign(bb0, b.return_place(), mul);
    b.ret(bb0);
    b.finish()
}

fn shifted_double() -> Function {
    let mut b = FunctionBuilder::new("examples::shifted_double", I32);
    let x = b.param("x", I32);
    let sum = b.local(I32);
    let bb0 = b.entry();
    let bb1 = b.block();
    b.assign(
        bb0,
        sum,
        Rvalue::strict(ArithOp::Add, IntTy::I32, x, i32c(10)),
    );
    b.call(bb0, b.return_place(), "examples::double", [sum.into()], bb1);
    b.ret(bb1);
    b.finish()
}

fn add() -> Function {
    let mut b = FunctionBuilder::new("examples::add", I32);
    let x = b.param("a", I32);
    let y = b.param("b", I32);
    let bb0 = b.entry();
    let sum = Rvalue::strict(ArithOp::Add, IntTy::I32, x, y);
    b.assign(bb0, b.return_place(), sum);
    b.ret(bb0);
    b.finish()
}

fn divide() -> Function {
    let mut b = FunctionBuilder::new("examples::divide", I32);
    let x = b.param("a", I32);
    let y = b.param("b", I32);
    let bb0 = b.entry();
    let quotient = Rvalue::strict(ArithOp::Div, IntTy::I32, x, y);
    b.assign(bb0, b.return_place(), quotient);
    b.ret(bb0);
    b.finish()
}

fn narrow() -> Function {
    let mut b = FunctionBuilder::new("examples::narrow", U8);
    let x = b.param("x", I32);
    let bb0 = b.entry();
    let cast = Rvalue::int_cast(IntTy::I32, IntTy::U8, x);
    b.assign(bb0, b.return_place(), cast);
    b.ret(bb0);
    b.finish()
}

fn low_byte() -> Function {
    let mut b = FunctionBuilder::new("examples::low_byte", U8);
    let x = b.param("x", U32);
    let masked = b.local(U32);
    let bb0 = b.entry();
    let mask = Operand::int(0xFF, IntTy::U32);
    b.assign(bb0, masked, Rvalue::bitwise(BitOp::And, x, mask));
    let cast = Rvalue::int_cast(IntTy::U32, IntTy::U8, masked);
    b.assign(bb0, b.return_place(), cast);
    b.ret(bb0);
    b.finish()
}

fn double_unwrap() -> Function {
    let mut b = FunctionBuilder::new("examples::double_unwrap", I32);
    let x = b.param("x", I32);
    let checked = b.local(Ty::option(I32));
    let bb0 = b.entry();
    let mul = Rvalue::arith(ArithOp::Mul, Overflow::Checked, IntTy::I32, x, i32c(2));
    b.assign(bb0, checked, mul);
    // `unwrap`: the payload read requires the `Some` variant.
    let payload = Rvalue::payload(checked, Variant::Some);
    b.assign(bb0, b.return_place(), payload);
    b.ret(bb0);
    b.finish()
}

fn guarded_double() -> Function {
    let mut b = FunctionBuilder::new("examples::guarded_double", I32);
    let x = b.param("x", I32);
    let above = b.local(Ty::Bool);
    let below = b.local(Ty::Bool);
    let inside = b.local(Ty::Bool);
    let bb0 = b.entry();
    let (bb1, bb2, bb3) = (b.block(), b.block(), b.block());
    let low = Rvalue::compare(CmpOp::Ge, x, i32c(i32::MIN / 2));
    b.assign(bb0, above, low);
    let high = Rvalue::compare(CmpOp::Le, x, i32c(i32::MAX / 2));
    b.assign(bb0, below, high);
    b.assign(bb0, inside, Rvalue::bitwise(BitOp::And, above, below));
    b.branch(bb0, inside, bb1, bb2);
    let mul = Rvalue::strict(ArithOp::Mul, IntTy::I32, x, i32c(2));
    b.assign(bb1, b.return_place(), mul);
    b.goto(bb1, bb3);
    b.assign(bb2, b.return_place(), Rvalue::use_(i32c(i32::MAX)));
    b.goto(bb2, bb3);
    b.ret(bb3);
    b.finish()
}

fn asserted() -> Function {
    let mut b = FunctionBuilder::new("examples::asserted", I32);
    let n = b.param("n", I32);
    let positive = b.local(Ty::Bool);
    let bb0 = b.entry();
    b.assign(bb0, positive, Rvalue::compare(CmpOp::Gt, n, i32c(0)));
    b.assert(bb0, positive);
    let quotient = Rvalue::strict(ArithOp::Div, IntTy::I32, i32c(100), n);
    b.assign(bb0, b.return_place(), quotient);
    b.ret(bb0);
    b.finish()
}

fn slice_index() -> Function {
    let mut b = FunctionBuilder::new("examples::slice_index", I32);
    let t = b.param("t", Ty::reference(Ty::slice(I32)));
    let i = b.param("i", USIZE);
    let bb0 = b.entry();
    b.assign(bb0, b.return_place(), Rvalue::index(t, i));
    b.ret(bb0);
    b.finish()
}

fn vec_index() -> Function {
    let vec = Ty::opaque("Vec<i32>");
    let mut b = FunctionBuilder::new("examples::vec_index", I32);
    let v = b.param("v", Ty::reference(vec.clone()));
    let i = b.param("i", USIZE);
    let element = b.local(Ty::reference(I32));
    let bb0 = b.entry();
    let bb1 = b.block();
    // `<Vec<i32> as Index<usize>>::index`: type arguments are `Self`, `Idx`.
    let index = FunctionId::generic("core::ops::Index::index", [vec, USIZE]);
    b.call(bb0, element, index, [v.into(), i.into()], bb1);
    b.assign(bb1, b.return_place(), Rvalue::deref(element));
    b.ret(bb1);
    b.finish()
}

fn sum_u8() -> Function {
    let mut b = FunctionBuilder::new("examples::sum_u8", U8);
    let x = b.param("a", U8);
    let y = b.param("b", U8);
    let bb0 = b.entry();
    let bb1 = b.block();
    let callee = FunctionId::generic("examples::generic_sum", [U8]);
    b.call(bb0, b.return_place(), callee, [x.into(), y.into()], bb1);
    b.ret(bb1);
    b.finish()
}

/// The instantiation `generic_sum::<u8>` called by `sum_u8`.
fn generic_sum_u8() -> Function {
    let id = FunctionId::generic("examples::generic_sum", [U8]);
    let mut b = FunctionBuilder::new(id, U8);
    let x = b.param("a", U8);
    let y = b.param("b", U8);
    let bb0 = b.entry();
    let sum = Rvalue::strict(ArithOp::Add, IntTy::U8, x, y);
    b.assign(bb0, b.return_place(), sum);
    b.ret(bb0);
    b.finish()
}

#[test]
fn snapshot_double() {
    check(
        &double(),
        r"
fn examples::double(_1: i32) -> i32 @ ptr64 {
    debug x => _1;
    let _0: i32;

    bb0: {
        _0 = strict Mul::<i32>(_1, const 2_i32);
        return;
    }
}
",
        &[(0, 0, Fallible::Overflow)],
    );
}

#[test]
fn snapshot_shifted_double() {
    check(
        &shifted_double(),
        r"
fn examples::shifted_double(_1: i32) -> i32 @ ptr64 {
    debug x => _1;
    let _0: i32;
    let _2: i32;

    bb0: {
        _2 = strict Add::<i32>(_1, const 10_i32);
        _0 = call examples::double(_2) -> bb1;
    }

    bb1: {
        return;
    }
}
",
        &[(0, 0, Fallible::Overflow)],
    );
}

#[test]
fn snapshot_add() {
    check(
        &add(),
        r"
fn examples::add(_1: i32, _2: i32) -> i32 @ ptr64 {
    debug a => _1;
    debug b => _2;
    let _0: i32;

    bb0: {
        _0 = strict Add::<i32>(_1, _2);
        return;
    }
}
",
        &[(0, 0, Fallible::Overflow)],
    );
}

#[test]
fn snapshot_divide() {
    check(
        &divide(),
        r"
fn examples::divide(_1: i32, _2: i32) -> i32 @ ptr64 {
    debug a => _1;
    debug b => _2;
    let _0: i32;

    bb0: {
        _0 = strict Div::<i32>(_1, _2);
        return;
    }
}
",
        &[
            (0, 0, Fallible::DivisionByZero),
            (0, 0, Fallible::SignedDivOverflow),
        ],
    );
}

#[test]
fn snapshot_narrow() {
    check(
        &narrow(),
        r"
fn examples::narrow(_1: i32) -> u8 @ ptr64 {
    debug x => _1;
    let _0: u8;

    bb0: {
        _0 = Cast::<i32 -> u8>(IntToInt, _1);
        return;
    }
}
",
        &[(0, 0, Fallible::LossyCast)],
    );
}

#[test]
fn snapshot_low_byte() {
    check(
        &low_byte(),
        r"
fn examples::low_byte(_1: u32) -> u8 @ ptr64 {
    debug x => _1;
    let _0: u8;
    let _2: u32;

    bb0: {
        _2 = BitAnd(_1, const 255_u32);
        _0 = Cast::<u32 -> u8>(IntToInt, _2);
        return;
    }
}
",
        &[(0, 1, Fallible::LossyCast)],
    );
}

#[test]
fn snapshot_double_unwrap() {
    check(
        &double_unwrap(),
        r"
fn examples::double_unwrap(_1: i32) -> i32 @ ptr64 {
    debug x => _1;
    let _0: i32;
    let _2: Option<i32>;

    bb0: {
        _2 = checked Mul::<i32>(_1, const 2_i32);
        _0 = Payload(_2, Some);
        return;
    }
}
",
        &[(0, 1, Fallible::WrongVariant)],
    );
}

#[test]
fn snapshot_guarded_double() {
    // Only the multiplication of the then-branch is fallible.
    check(
        &guarded_double(),
        r"
fn examples::guarded_double(_1: i32) -> i32 @ ptr64 {
    debug x => _1;
    let _0: i32;
    let _2: bool;
    let _3: bool;
    let _4: bool;

    bb0: {
        _2 = Ge(_1, const -1073741824_i32);
        _3 = Le(_1, const 1073741823_i32);
        _4 = BitAnd(_2, _3);
        branch(_4) -> [true: bb1, false: bb2];
    }

    bb1: {
        _0 = strict Mul::<i32>(_1, const 2_i32);
        goto -> bb3;
    }

    bb2: {
        _0 = const 2147483647_i32;
        goto -> bb3;
    }

    bb3: {
        return;
    }
}
",
        &[(1, 0, Fallible::Overflow)],
    );
}

#[test]
fn snapshot_asserted() {
    check(
        &asserted(),
        r"
fn examples::asserted(_1: i32) -> i32 @ ptr64 {
    debug n => _1;
    let _0: i32;
    let _2: bool;

    bb0: {
        _2 = Gt(_1, const 0_i32);
        assert(_2);
        _0 = strict Div::<i32>(const 100_i32, _1);
        return;
    }
}
",
        &[
            (0, 1, Fallible::AssertFailed),
            (0, 2, Fallible::DivisionByZero),
            (0, 2, Fallible::SignedDivOverflow),
        ],
    );
}

#[test]
fn snapshot_slice_index() {
    check(
        &slice_index(),
        r"
fn examples::slice_index(_1: &[i32], _2: usize) -> i32 @ ptr64 {
    debug t => _1;
    debug i => _2;
    let _0: i32;

    bb0: {
        _0 = Index(_1, _2);
        return;
    }
}
",
        &[(0, 0, Fallible::IndexOutOfBounds)],
    );
}

#[test]
fn snapshot_vec_index() {
    // The bound check belongs to the model of the callee.
    check(
        &vec_index(),
        r"
fn examples::vec_index(_1: &Vec<i32>, _2: usize) -> i32 @ ptr64 {
    debug v => _1;
    debug i => _2;
    let _0: i32;
    let _3: &i32;

    bb0: {
        _3 = call core::ops::Index::index::<Vec<i32>, usize>(_1, _2) -> bb1;
    }

    bb1: {
        _0 = Deref(_3);
        return;
    }
}
",
        &[],
    );
}

#[test]
fn snapshot_sum_u8() {
    check(
        &sum_u8(),
        r"
fn examples::sum_u8(_1: u8, _2: u8) -> u8 @ ptr64 {
    debug a => _1;
    debug b => _2;
    let _0: u8;

    bb0: {
        _0 = call examples::generic_sum::<u8>(_1, _2) -> bb1;
    }

    bb1: {
        return;
    }
}
",
        &[],
    );
}

#[test]
fn snapshot_generic_sum_u8() {
    check(
        &generic_sum_u8(),
        r"
fn examples::generic_sum::<u8>(_1: u8, _2: u8) -> u8 @ ptr64 {
    debug a => _1;
    debug b => _2;
    let _0: u8;

    bb0: {
        _0 = strict Add::<u8>(_1, _2);
        return;
    }
}
",
        &[(0, 0, Fallible::Overflow)],
    );
}

#[test]
fn fallible_location_of_terminator() {
    let mut b = FunctionBuilder::new("f", Ty::Unit);
    let bb0 = b.entry();
    b.assert(bb0, Operand::bool(false));
    b.panic(bb0);
    let f = b.finish();
    assert_eq!(f.validate(), []);
    let ops = f.fallible_ops();
    assert_eq!(ops.len(), 2);
    assert_eq!(ops[0].kind, Fallible::AssertFailed);
    assert_eq!(ops[1].kind, Fallible::ReachedPanic);
    let terminator = Location {
        block: bb0,
        statement: 1,
    };
    assert_eq!(ops[1].location, terminator);
    assert_eq!(terminator.to_string(), "bb0[1]");
}
