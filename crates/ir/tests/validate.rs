//! `Function::validate` on deliberately broken functions, and the fallible
//! kinds of operations the example functions do not exercise.

use estran_ir::{
    ArithOp, BigInt, BlockId, CastKind, CmpOp, Fallible, FloatTy, Function, FunctionBuilder, IntTy,
    LocalId, Location, Operand, Overflow, PointerWidth, Rvalue, ShiftOp, Ty, ValidationError,
    Variant,
};

const I32: Ty = Ty::Int(IntTy::I32);

fn at(block: u32, statement: usize) -> Location {
    Location {
        block: BlockId(block),
        statement,
    }
}

/// `fn id(x: i32) -> i32 { x }`, the well-formed starting point.
fn identity() -> Function {
    let mut b = FunctionBuilder::new("id", I32);
    let x = b.param("x", I32);
    let bb0 = b.entry();
    b.assign(bb0, b.return_place(), Rvalue::use_(x));
    b.ret(bb0);
    b.finish()
}

fn mismatches(f: &Function) -> usize {
    f.validate()
        .iter()
        .filter(|e| matches!(e, ValidationError::TypeMismatch { .. }))
        .count()
}

#[test]
fn accepts_well_formed() {
    assert_eq!(identity().validate(), []);
}

#[test]
fn rejects_dangling_blocks() {
    let mut b = FunctionBuilder::new("f", Ty::Unit);
    let bb0 = b.entry();
    let bb1 = b.block();
    let bb2 = b.block();
    b.goto(bb0, BlockId(7));
    b.branch(bb1, Operand::bool(true), bb2, BlockId(8));
    b.call(bb2, b.return_place(), "g", [], BlockId(9));
    let errors = b.finish().validate();
    let dangling = |block, target| ValidationError::UnknownBlock {
        location: at(block, 0),
        target: BlockId(target),
    };
    assert_eq!(errors, [dangling(0, 7), dangling(1, 8), dangling(2, 9)]);
    assert_eq!(errors[0].to_string(), "bb0[0]: target bb7 does not exist");
}

#[test]
fn rejects_undeclared_locals() {
    let mut b = FunctionBuilder::new("f", I32);
    let bb0 = b.entry();
    let bb1 = b.block();
    let ghost = LocalId(42);
    b.assign(bb0, b.return_place(), Rvalue::use_(ghost));
    b.assign(bb0, ghost, Rvalue::use_(Operand::int(1, IntTy::I32)));
    b.assert(bb0, ghost);
    b.call(bb0, ghost, "g", [ghost.into()], bb1);
    b.branch(bb1, ghost, bb1, bb1);
    let undeclared = |block, statement| ValidationError::UndeclaredLocal {
        location: at(block, statement),
        local: ghost,
    };
    assert_eq!(
        b.finish().validate(),
        [
            undeclared(0, 0),
            undeclared(0, 1),
            undeclared(0, 2),
            undeclared(0, 3),
            undeclared(0, 3),
            undeclared(1, 0),
        ]
    );
}

#[test]
fn rejects_missing_entry() {
    let mut f = identity();
    f.entry = BlockId(3);
    assert_eq!(
        f.validate(),
        [ValidationError::MissingEntry { entry: BlockId(3) }]
    );

    f.blocks.clear();
    f.entry = BlockId(0);
    assert_eq!(
        f.validate(),
        [ValidationError::MissingEntry { entry: BlockId(0) }]
    );
}

#[test]
fn rejects_missing_terminator() {
    let mut b = FunctionBuilder::new("f", Ty::Unit);
    let bb0 = b.entry();
    let bb1 = b.block();
    b.goto(bb0, bb1);
    let f = b.finish();
    assert_eq!(
        f.validate(),
        [ValidationError::MissingTerminator { block: bb1 }]
    );
    assert!(f.to_string().contains("<missing terminator>;"));
}

#[test]
fn rejects_bad_signature() {
    let mut f = identity();
    f.return_ty = Ty::Bool;
    assert_eq!(
        f.validate(),
        [ValidationError::ReturnTypeMismatch {
            expected: Ty::Bool,
            found: I32,
        }]
    );

    let mut f = identity();
    f.params = vec![LocalId(1), LocalId(1), LocalId(0), LocalId(5)];
    let bad = |local| ValidationError::BadParam {
        local: LocalId(local),
    };
    assert_eq!(f.validate(), [bad(1), bad(0), bad(5)]);

    let mut f = identity();
    f.locals.clear();
    f.params.clear();
    f.blocks[0].statements.clear();
    assert_eq!(f.validate(), [ValidationError::MissingReturnPlace]);
}

#[test]
fn rejects_inconsistent_types() {
    let mut b = FunctionBuilder::new("f", I32);
    let x = b.param("x", I32);
    let flag = b.param("flag", Ty::Bool);
    let small = b.param("small", Ty::Int(IntTy::U8));
    let opt = b.param("opt", Ty::option(I32));
    let out = b.return_place();
    let bb0 = b.entry();
    // Each statement below carries exactly one type error.
    b.assign(bb0, out, Rvalue::use_(flag));
    b.assign(bb0, out, Rvalue::strict(ArithOp::Add, IntTy::I32, x, small));
    let checked = Rvalue::arith(ArithOp::Add, Overflow::Checked, IntTy::I32, x, x);
    b.assign(bb0, out, checked);
    b.assert(bb0, x);
    b.assign(bb0, out, Rvalue::index(x, Operand::int(0, IntTy::USIZE)));
    b.assign(bb0, out, Rvalue::payload(opt, Variant::Ok));
    b.assign(bb0, out, Rvalue::int_cast(IntTy::U8, IntTy::I32, x));
    b.assign(bb0, out, Rvalue::deref(x));
    b.assign(bb0, out, Rvalue::use_(Operand::int(1u64 << 40, IntTy::I32)));
    let shift = Rvalue::shift(ShiftOp::Shl, Overflow::Saturate, IntTy::I32, x, small);
    b.assign(bb0, out, shift);
    b.assign(bb0, flag, Rvalue::compare(CmpOp::Lt, x, small));
    b.branch(bb0, x, bb0, bb0);
    let f = b.finish();
    let errors = f.validate();
    let locations: Vec<_> = errors
        .iter()
        .map(|e| match e {
            ValidationError::TypeMismatch { location, .. } => location.statement,
            other => panic!("unexpected error: {other}"),
        })
        .collect();
    assert_eq!(locations, (0..=11).collect::<Vec<_>>());
    assert_eq!(
        errors[0].to_string(),
        "bb0[0]: value of type bool assigned to _0 of type i32"
    );
    assert_eq!(
        errors[1].to_string(),
        "bb0[1]: right operand has type u8, expected i32"
    );
}

#[test]
fn accepts_remaining_operations() {
    let usize_ty = Ty::Int(IntTy::USIZE);
    let mut b = FunctionBuilder::new("f", Ty::Unit);
    let x = b.param("x", I32);
    let arr = b.param("arr", Ty::array(I32, 4));
    let res = b.param("res", Ty::result(I32, Ty::opaque("E")));
    let fl = b.param("fl", Ty::Float(FloatTy::F64));
    let n = b.local(usize_ty.clone());
    let tmp = b.local(I32);
    let flag = b.local(Ty::Bool);
    let opt = b.local(Ty::option(I32));
    let err = b.local(Ty::opaque("E"));
    let bb0 = b.entry();
    b.assign(bb0, n, Rvalue::len(arr));
    b.assign(bb0, tmp, Rvalue::index(arr, n));
    b.assign(bb0, tmp, Rvalue::neg(Overflow::Error, IntTy::I32, x));
    b.assign(bb0, tmp, Rvalue::not(x));
    b.assign(bb0, flag, Rvalue::is_variant(res, Variant::Ok));
    b.assign(bb0, flag, Rvalue::not(flag));
    b.assign(bb0, err, Rvalue::payload(res, Variant::Err));
    let shl = Rvalue::shift(ShiftOp::Shl, Overflow::Error, IntTy::I32, x, n);
    b.assign(bb0, tmp, shl);
    let shr = Rvalue::shift(ShiftOp::Shr, Overflow::Checked, IntTy::I32, x, n);
    b.assign(bb0, opt, shr);
    let to_float = CastKind::IntToFloat {
        from: IntTy::I32,
        to: FloatTy::F64,
    };
    b.assign(
        bb0,
        fl,
        Rvalue::Cast {
            kind: to_float,
            operand: x.into(),
        },
    );
    let to_int = CastKind::FloatToInt {
        from: FloatTy::F64,
        to: IntTy::I32,
    };
    b.assign(
        bb0,
        tmp,
        Rvalue::Cast {
            kind: to_int,
            operand: fl.into(),
        },
    );
    b.panic(bb0);
    let f = b.finish();
    assert_eq!(f.validate(), []);
    assert_eq!(mismatches(&f), 0);

    let kinds: Vec<_> = f
        .fallible_ops()
        .into_iter()
        .map(|op| (op.location.statement, op.kind))
        .collect();
    assert_eq!(
        kinds,
        [
            (1, Fallible::IndexOutOfBounds),
            (2, Fallible::Overflow),
            (6, Fallible::WrongVariant),
            (7, Fallible::ShiftAmount),
            (11, Fallible::ReachedPanic),
        ]
    );
}

#[test]
fn overflow_modes_decide_fallibility() {
    let x = || Operand::int(1, IntTy::I32);
    let arith = |op, mode, ty| Rvalue::arith(op, mode, ty, x(), x()).fallible();
    for op in [ArithOp::Add, ArithOp::Sub, ArithOp::Mul] {
        assert_eq!(arith(op, Overflow::Error, IntTy::I32), [Fallible::Overflow]);
        for mode in [Overflow::Wrap, Overflow::Saturate, Overflow::Checked] {
            assert_eq!(arith(op, mode, IntTy::I32), []);
        }
    }
    for op in [ArithOp::Div, ArithOp::Rem] {
        assert_eq!(
            arith(op, Overflow::Error, IntTy::I32),
            [Fallible::DivisionByZero, Fallible::SignedDivOverflow]
        );
        assert_eq!(
            arith(op, Overflow::Error, IntTy::U32),
            [Fallible::DivisionByZero]
        );
        // `wrapping_div` and `saturating_div` still panic on a zero divisor.
        assert_eq!(
            arith(op, Overflow::Wrap, IntTy::I32),
            [Fallible::DivisionByZero]
        );
        assert_eq!(
            arith(op, Overflow::Saturate, IntTy::I32),
            [Fallible::DivisionByZero]
        );
        assert_eq!(arith(op, Overflow::Checked, IntTy::I32), []);
    }
    assert_eq!(Rvalue::neg(Overflow::Wrap, IntTy::I32, x()).fallible(), []);
    let wrapping_shl = Rvalue::shift(ShiftOp::Shl, Overflow::Wrap, IntTy::I32, x(), x());
    assert_eq!(wrapping_shl.fallible(), []);
}

fn type_errors(f: &Function) -> Vec<String> {
    f.validate()
        .iter()
        .map(|e| match e {
            ValidationError::TypeMismatch { .. } => e.to_string(),
            other => panic!("unexpected error: {other}"),
        })
        .collect()
}

/// `fn f() -> ty { constant }` for the given pointer width.
fn returns_const(value: BigInt, ty: IntTy, ptr: PointerWidth) -> Function {
    let mut b = FunctionBuilder::new("f", Ty::Int(ty));
    b.pointer_width(ptr);
    let bb0 = b.entry();
    b.assign(bb0, b.return_place(), Rvalue::use_(Operand::int(value, ty)));
    b.ret(bb0);
    b.finish()
}

#[test]
fn pointer_width_is_shown_and_bounds_constants() {
    let (w16, w32, w64) = (PointerWidth::W16, PointerWidth::W32, PointerWidth::W64);
    let f = returns_const(BigInt::from(70_000), IntTy::USIZE, w32);
    assert_eq!(f.pointer_width, w32);
    assert!(f.to_string().starts_with("fn f() -> usize @ ptr32 {\n"));
    assert_eq!(f.validate(), []);

    // The same constant is out of range on a 16-bit target.
    let f = returns_const(BigInt::from(70_000), IntTy::USIZE, w16);
    assert_eq!(
        type_errors(&f),
        ["bb0[0]: constant 70000 does not fit in usize (ptr16)"]
    );

    let two_pow_32 = BigInt::from(1u64 << 32);
    assert_eq!(
        returns_const(two_pow_32.clone(), IntTy::USIZE, w64).validate(),
        []
    );
    assert_eq!(
        type_errors(&returns_const(two_pow_32, IntTy::USIZE, w32)).len(),
        1
    );
    let below_i32 = BigInt::from(i64::from(i32::MIN) - 1);
    assert_eq!(
        returns_const(below_i32.clone(), IntTy::ISIZE, w64).validate(),
        []
    );
    assert_eq!(
        type_errors(&returns_const(below_i32, IntTy::ISIZE, w32)).len(),
        1
    );

    for ptr in [w16, w32, w64] {
        let negative = returns_const(BigInt::from(-1), IntTy::USIZE, ptr);
        assert_eq!(type_errors(&negative).len(), 1);
        let huge = returns_const(BigInt::from(1) << 200, IntTy::USIZE, ptr);
        assert_eq!(type_errors(&huge).len(), 1);
        let max = returns_const(IntTy::USIZE.max(ptr), IntTy::USIZE, ptr);
        assert_eq!(max.validate(), []);
        let min = returns_const(IntTy::ISIZE.min(ptr), IntTy::ISIZE, ptr);
        assert_eq!(min.validate(), []);
    }
}

#[test]
fn shifts_are_fallible_unless_wrapping_or_checked() {
    let x = || Operand::int(1, IntTy::I32);
    for op in [ShiftOp::Shl, ShiftOp::Shr] {
        let shift = |mode| Rvalue::shift(op, mode, IntTy::I32, x(), x()).fallible();
        assert_eq!(shift(Overflow::Error), [Fallible::ShiftAmount]);
        assert_eq!(shift(Overflow::Saturate), [Fallible::ShiftAmount]);
        assert_eq!(shift(Overflow::Wrap), []);
        assert_eq!(shift(Overflow::Checked), []);
    }
}

#[test]
fn rejects_saturating_shift_and_remainder() {
    let build = |rvalue: fn(LocalId) -> Rvalue| {
        let mut b = FunctionBuilder::new("f", I32);
        let x = b.param("x", I32);
        let bb0 = b.entry();
        b.assign(bb0, b.return_place(), rvalue(x));
        b.ret(bb0);
        b.finish()
    };
    let rem = build(|x| Rvalue::arith(ArithOp::Rem, Overflow::Saturate, IntTy::I32, x, x));
    assert_eq!(
        type_errors(&rem),
        ["bb0[0]: remainder has no saturating mode"]
    );
    let shl = build(|x| Rvalue::shift(ShiftOp::Shl, Overflow::Saturate, IntTy::I32, x, x));
    assert_eq!(
        type_errors(&shl),
        ["bb0[0]: shifts have no saturating mode"]
    );
    // `saturating_div` and `wrapping_rem` do exist.
    let div = build(|x| Rvalue::arith(ArithOp::Div, Overflow::Saturate, IntTy::I32, x, x));
    assert_eq!(div.validate(), []);
    let wrapping = build(|x| Rvalue::arith(ArithOp::Rem, Overflow::Wrap, IntTy::I32, x, x));
    assert_eq!(wrapping.validate(), []);
}

#[test]
fn rejects_ordering_on_unordered_types() {
    let compare = |op, ty: Ty| {
        let mut b = FunctionBuilder::new("f", Ty::Bool);
        let x = b.param("x", ty.clone());
        let y = b.param("y", ty);
        let bb0 = b.entry();
        b.assign(bb0, b.return_place(), Rvalue::compare(op, x, y));
        b.ret(bb0);
        b.finish()
    };
    let unordered = [
        Ty::Unit,
        Ty::opaque("Vec<i32>"),
        Ty::reference(I32),
        Ty::reference(Ty::slice(I32)),
        Ty::array(I32, 2),
    ];
    for ty in unordered {
        for op in [CmpOp::Lt, CmpOp::Le, CmpOp::Gt, CmpOp::Ge] {
            assert_eq!(
                type_errors(&compare(op, ty.clone())),
                [format!("bb0[0]: ordering comparison on type {ty}")]
            );
        }
        for op in [CmpOp::Eq, CmpOp::Ne] {
            assert_eq!(compare(op, ty.clone()).validate(), []);
        }
    }
    for ty in [I32, Ty::Bool, Ty::Char, Ty::Float(FloatTy::F32)] {
        assert_eq!(compare(CmpOp::Lt, ty).validate(), []);
    }
}

#[test]
fn rejects_unsized_locals() {
    let mut b = FunctionBuilder::new("f", Ty::Unit);
    let by_value = b.param("t", Ty::slice(I32));
    b.local(Ty::reference(Ty::slice(I32)));
    let temporary = b.local(Ty::slice(Ty::Bool));
    let bb0 = b.entry();
    b.ret(bb0);
    let errors = b.finish().validate();
    let unsized_local = |local| ValidationError::UnsizedLocal { local };
    assert_eq!(errors, [unsized_local(by_value), unsized_local(temporary)]);
    assert_eq!(errors[0].to_string(), "local _1 has an unsized type");
}

#[test]
fn bool_and_char_casts() {
    let lossy = |kind: CastKind| {
        let operand = Operand::Local(LocalId(1));
        Rvalue::Cast { kind, operand }.fallible()
    };
    for to in [IntTy::U8, IntTy::I8, IntTy::I128, IntTy::USIZE] {
        assert_eq!(lossy(CastKind::BoolToInt { to }), []);
    }
    for to in [IntTy::U32, IntTy::I32, IntTy::U64, IntTy::I64, IntTy::U128] {
        assert_eq!(lossy(CastKind::CharToInt { to }), []);
    }
    // Pointer-sized targets are 16 bits wide on some platforms.
    for to in [IntTy::U8, IntTy::I8, IntTy::U16, IntTy::I16, IntTy::USIZE] {
        assert_eq!(lossy(CastKind::CharToInt { to }), [Fallible::LossyCast]);
    }
    assert_eq!(lossy(CastKind::U8ToChar), []);

    let mut b = FunctionBuilder::new("f", Ty::Char);
    let flag = b.param("flag", Ty::Bool);
    let c = b.param("c", Ty::Char);
    let byte = b.local(Ty::Int(IntTy::U8));
    let wide = b.local(Ty::Int(IntTy::U32));
    let bb0 = b.entry();
    let cast = |kind, local: LocalId| Rvalue::Cast {
        kind,
        operand: local.into(),
    };
    b.assign(bb0, byte, cast(CastKind::BoolToInt { to: IntTy::U8 }, flag));
    b.assign(bb0, wide, cast(CastKind::CharToInt { to: IntTy::U32 }, c));
    b.assign(bb0, byte, cast(CastKind::CharToInt { to: IntTy::U8 }, c));
    b.assign(bb0, b.return_place(), cast(CastKind::U8ToChar, byte));
    b.ret(bb0);
    let mut f = b.finish();
    assert_eq!(f.validate(), []);
    let kinds: Vec<_> = f
        .fallible_ops()
        .into_iter()
        .map(|op| (op.location.statement, op.kind))
        .collect();
    assert_eq!(kinds, [(2, Fallible::LossyCast)]);
    assert!(f
        .to_string()
        .contains("_3 = Cast::<bool -> u8>(BoolToInt, _1);"));
    assert!(f
        .to_string()
        .contains("_0 = Cast::<u8 -> char>(U8ToChar, _3);"));

    // A cast kind must match the type of its operand.
    f.locals[1].ty = Ty::Char;
    assert_eq!(
        type_errors(&f),
        ["bb0[0]: cast operand has type char, expected bool"]
    );
}
