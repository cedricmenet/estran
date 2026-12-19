//! Contract attributes read by estran.
//!
//! The attributes generate no code: they leave the annotated item unchanged.
//! estran reads them from the source to learn the declared contract.
//!
//! Contract expressions are evaluated over mathematical integers, so
//! `a + b <= i32::MAX` cannot overflow inside the contract itself.
//!
//! ```
//! use estran_contracts::requires;
//!
//! #[requires(0 <= x && x <= i32::MAX / 2)]
//! fn double(x: i32) -> i32 {
//!     x * 2
//! }
//!
//! assert_eq!(double(21), 42);
//! ```

use proc_macro::TokenStream;

/// Declares the input domain a function commits to accept.
///
/// The declared domain must be included in the domain estran infers from the
/// function body: a `requires` can narrow a domain, never widen it.
#[proc_macro_attribute]
pub fn requires(_contract: TokenStream, item: TokenStream) -> TokenStream {
    item
}

/// Declares the output domain of a function.
#[proc_macro_attribute]
pub fn ensures(_contract: TokenStream, item: TokenStream) -> TokenStream {
    item
}
