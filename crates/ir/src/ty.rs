//! Types of IR values.

use std::fmt;

use num_bigint::BigInt;

/// Width of `usize`/`isize` on the analysed target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PointerWidth {
    /// 16-bit pointers.
    W16,
    /// 32-bit pointers.
    W32,
    /// 64-bit pointers.
    W64,
}

impl PointerWidth {
    /// Number of bits of a pointer-sized integer.
    pub fn bits(self) -> u32 {
        match self {
            PointerWidth::W16 => 16,
            PointerWidth::W32 => 32,
            PointerWidth::W64 => 64,
        }
    }
}

/// Width of an integer type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IntWidth {
    /// 8 bits.
    W8,
    /// 16 bits.
    W16,
    /// 32 bits.
    W32,
    /// 64 bits.
    W64,
    /// 128 bits.
    W128,
    /// Pointer-sized (`usize`/`isize`); the width depends on the target.
    Ptr,
}

/// A primitive integer type: signedness and width.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IntTy {
    /// Whether the type is signed.
    pub signed: bool,
    /// Width of the type.
    pub width: IntWidth,
}

impl IntTy {
    /// `i8`.
    pub const I8: IntTy = IntTy::new(true, IntWidth::W8);
    /// `i16`.
    pub const I16: IntTy = IntTy::new(true, IntWidth::W16);
    /// `i32`.
    pub const I32: IntTy = IntTy::new(true, IntWidth::W32);
    /// `i64`.
    pub const I64: IntTy = IntTy::new(true, IntWidth::W64);
    /// `i128`.
    pub const I128: IntTy = IntTy::new(true, IntWidth::W128);
    /// `isize`.
    pub const ISIZE: IntTy = IntTy::new(true, IntWidth::Ptr);
    /// `u8`.
    pub const U8: IntTy = IntTy::new(false, IntWidth::W8);
    /// `u16`.
    pub const U16: IntTy = IntTy::new(false, IntWidth::W16);
    /// `u32`.
    pub const U32: IntTy = IntTy::new(false, IntWidth::W32);
    /// `u64`.
    pub const U64: IntTy = IntTy::new(false, IntWidth::W64);
    /// `u128`.
    pub const U128: IntTy = IntTy::new(false, IntWidth::W128);
    /// `usize`.
    pub const USIZE: IntTy = IntTy::new(false, IntWidth::Ptr);

    /// Builds an integer type.
    pub const fn new(signed: bool, width: IntWidth) -> Self {
        IntTy { signed, width }
    }

    /// Number of bits, given the pointer width of the target.
    pub fn bits(self, ptr: PointerWidth) -> u32 {
        match self.width {
            IntWidth::W8 => 8,
            IntWidth::W16 => 16,
            IntWidth::W32 => 32,
            IntWidth::W64 => 64,
            IntWidth::W128 => 128,
            IntWidth::Ptr => ptr.bits(),
        }
    }

    /// Smallest value of the type.
    pub fn min(self, ptr: PointerWidth) -> BigInt {
        if self.signed {
            -(BigInt::from(1) << (self.bits(ptr) - 1))
        } else {
            BigInt::from(0)
        }
    }

    /// Largest value of the type.
    pub fn max(self, ptr: PointerWidth) -> BigInt {
        let value_bits = self.bits(ptr) - u32::from(self.signed);
        (BigInt::from(1) << value_bits) - 1
    }

    /// Whether `value` is representable in the type.
    pub fn contains(self, value: &BigInt, ptr: PointerWidth) -> bool {
        self.min(ptr) <= *value && *value <= self.max(ptr)
    }
}

impl fmt::Display for IntTy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let prefix = if self.signed { 'i' } else { 'u' };
        match self.width {
            IntWidth::W8 => write!(f, "{prefix}8"),
            IntWidth::W16 => write!(f, "{prefix}16"),
            IntWidth::W32 => write!(f, "{prefix}32"),
            IntWidth::W64 => write!(f, "{prefix}64"),
            IntWidth::W128 => write!(f, "{prefix}128"),
            IntWidth::Ptr => write!(f, "{prefix}size"),
        }
    }
}

/// A floating-point type. Float values are opaque to the analysis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FloatTy {
    /// `f32`.
    F32,
    /// `f64`.
    F64,
}

impl fmt::Display for FloatTy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            FloatTy::F32 => "f32",
            FloatTy::F64 => "f64",
        })
    }
}

/// A variant of an option-like or result-like type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Variant {
    /// `Option::Some`.
    Some,
    /// `Option::None`.
    None,
    /// `Result::Ok`.
    Ok,
    /// `Result::Err`.
    Err,
}

impl fmt::Display for Variant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Variant::Some => "Some",
            Variant::None => "None",
            Variant::Ok => "Ok",
            Variant::Err => "Err",
        })
    }
}

/// An option-like or result-like type.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum VariantTy {
    /// `Option<T>`.
    Option(Box<Ty>),
    /// `Result<T, E>`.
    Result {
        /// Payload of `Ok`.
        ok: Box<Ty>,
        /// Payload of `Err`.
        err: Box<Ty>,
    },
}

impl VariantTy {
    /// Payload type of `variant`, or `None` if the type has no such variant.
    /// The payload of `Option::None` is the unit type.
    pub fn payload(&self, variant: Variant) -> Option<Ty> {
        match (self, variant) {
            (VariantTy::Option(t), Variant::Some) => Some((**t).clone()),
            (VariantTy::Option(_), Variant::None) => Some(Ty::Unit),
            (VariantTy::Result { ok, .. }, Variant::Ok) => Some((**ok).clone()),
            (VariantTy::Result { err, .. }, Variant::Err) => Some((**err).clone()),
            _ => None,
        }
    }
}

/// The type of an IR value.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Ty {
    /// `bool`.
    Bool,
    /// `char`: a Unicode scalar value.
    Char,
    /// A primitive integer.
    Int(IntTy),
    /// A float; its values are opaque.
    Float(FloatTy),
    /// `()`.
    Unit,
    /// A shared or unique reference; the IR does not distinguish them.
    Ref(Box<Ty>),
    /// A slice `[T]`, only met behind a reference.
    Slice(Box<Ty>),
    /// An array `[T; N]`.
    Array(Box<Ty>, u64),
    /// An option-like or result-like type.
    Variant(VariantTy),
    /// Any other type, kept by name only.
    Opaque(String),
}

impl Ty {
    /// `&T`.
    pub fn reference(to: Ty) -> Ty {
        Ty::Ref(Box::new(to))
    }

    /// `[T]`.
    pub fn slice(elem: Ty) -> Ty {
        Ty::Slice(Box::new(elem))
    }

    /// `[T; len]`.
    pub fn array(elem: Ty, len: u64) -> Ty {
        Ty::Array(Box::new(elem), len)
    }

    /// `Option<T>`.
    pub fn option(payload: Ty) -> Ty {
        Ty::Variant(VariantTy::Option(Box::new(payload)))
    }

    /// `Result<T, E>`.
    pub fn result(ok: Ty, err: Ty) -> Ty {
        Ty::Variant(VariantTy::Result {
            ok: Box::new(ok),
            err: Box::new(err),
        })
    }

    /// A type known by name only.
    pub fn opaque(name: impl Into<String>) -> Ty {
        Ty::Opaque(name.into())
    }

    /// Whether values of the type have a statically known size. Only a
    /// slice held by value is unsized; opaque types are assumed sized.
    pub fn is_sized(&self) -> bool {
        !matches!(self, Ty::Slice(_))
    }

    /// The type with all outer references removed.
    pub fn peel_refs(&self) -> &Ty {
        let mut ty = self;
        while let Ty::Ref(inner) = ty {
            ty = inner;
        }
        ty
    }

    /// Element type of an array or slice, looking through references.
    pub fn element(&self) -> Option<&Ty> {
        match self.peel_refs() {
            Ty::Slice(elem) | Ty::Array(elem, _) => Some(elem),
            _ => None,
        }
    }
}

impl From<IntTy> for Ty {
    fn from(ty: IntTy) -> Self {
        Ty::Int(ty)
    }
}

impl fmt::Display for Ty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Ty::Bool => f.write_str("bool"),
            Ty::Char => f.write_str("char"),
            Ty::Int(ty) => ty.fmt(f),
            Ty::Float(ty) => ty.fmt(f),
            Ty::Unit => f.write_str("()"),
            Ty::Ref(inner) => write!(f, "&{inner}"),
            Ty::Slice(elem) => write!(f, "[{elem}]"),
            Ty::Array(elem, len) => write!(f, "[{elem}; {len}]"),
            Ty::Variant(VariantTy::Option(t)) => write!(f, "Option<{t}>"),
            Ty::Variant(VariantTy::Result { ok, err }) => write!(f, "Result<{ok}, {err}>"),
            Ty::Opaque(name) => f.write_str(name),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn big(s: &str) -> BigInt {
        s.parse().unwrap()
    }

    fn bounds(ty: IntTy, ptr: PointerWidth) -> (BigInt, BigInt) {
        (ty.min(ptr), ty.max(ptr))
    }

    #[test]
    fn fixed_width_bounds() {
        // The pointer width must not matter for fixed-width types.
        for ptr in [PointerWidth::W16, PointerWidth::W32, PointerWidth::W64] {
            assert_eq!(bounds(IntTy::I8, ptr), (big("-128"), big("127")));
            assert_eq!(bounds(IntTy::U8, ptr), (big("0"), big("255")));
            assert_eq!(
                bounds(IntTy::I32, ptr),
                (BigInt::from(i32::MIN), BigInt::from(i32::MAX))
            );
            assert_eq!(bounds(IntTy::U64, ptr), (big("0"), BigInt::from(u64::MAX)));
            assert_eq!(
                bounds(IntTy::I128, ptr),
                (
                    big("-170141183460469231731687303715884105728"),
                    big("170141183460469231731687303715884105727")
                )
            );
            assert_eq!(
                bounds(IntTy::U128, ptr),
                (big("0"), big("340282366920938463463374607431768211455"))
            );
        }
    }

    #[test]
    fn pointer_sized_bounds() {
        assert_eq!(
            bounds(IntTy::USIZE, PointerWidth::W32),
            (big("0"), big("4294967295"))
        );
        assert_eq!(
            bounds(IntTy::USIZE, PointerWidth::W64),
            (big("0"), big("18446744073709551615"))
        );
        assert_eq!(
            bounds(IntTy::ISIZE, PointerWidth::W32),
            (big("-2147483648"), big("2147483647"))
        );
        assert_eq!(
            bounds(IntTy::ISIZE, PointerWidth::W64),
            (BigInt::from(i64::MIN), BigInt::from(i64::MAX))
        );
        assert_eq!(IntTy::USIZE.max(PointerWidth::W16), big("65535"));
    }

    #[test]
    fn contains_respects_bounds() {
        let ptr = PointerWidth::W64;
        assert!(IntTy::U8.contains(&big("255"), ptr));
        assert!(!IntTy::U8.contains(&big("256"), ptr));
        assert!(!IntTy::U8.contains(&big("-1"), ptr));
        assert!(IntTy::I8.contains(&big("-128"), ptr));
    }

    #[test]
    fn display() {
        assert_eq!(IntTy::ISIZE.to_string(), "isize");
        assert_eq!(IntTy::U128.to_string(), "u128");
        let ty = Ty::reference(Ty::slice(Ty::Int(IntTy::I32)));
        assert_eq!(ty.to_string(), "&[i32]");
        assert_eq!(Ty::array(Ty::Bool, 4).to_string(), "[bool; 4]");
        assert_eq!(Ty::option(Ty::Int(IntTy::U8)).to_string(), "Option<u8>");
        assert_eq!(
            Ty::result(Ty::Unit, Ty::opaque("E")).to_string(),
            "Result<(), E>"
        );
    }
}
