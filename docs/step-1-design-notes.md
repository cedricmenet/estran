# Design notes for step 1

These notes come from an independent review of `estran-domains` and
`estran-ir` as they stand at the end of step 0. They list what the analysis
crate will need and what is missing today. Nothing here is implemented.

## What was verified

- Intervals, interval sets and `Constraint::check` were brute-forced over
  small ranges (about 12.9 million verdicts): no wrong `Proved` and no wrong
  `Refuted` were found.
- The fallibility table of `estran-ir` was compared with real standard-library
  behaviour for strict, wrapping, saturating and checked division and
  remainder, unsigned negation and strict shifts.

## Missing in `estran-domains`

- **Formulas.** A `Constraint` is a single atom. The analysis needs
  conjunction, disjunction and guards:
  - `divide` requires `b != 0 && (a != MIN || b != -1)`;
  - `guarded_double` requires `cond => constraint`.
- **Boolean locals.** `_t = a < b` cannot be substituted, because
  substitution only accepts a linear expression.
- **Atoms for lengths and variants.** `len(t)` and "is `Some`" have no
  representation, so `slice_index` and `double_unwrap` cannot be expressed
  yet.
- **Non-linear terms.** `a * b`, `a / b`, `x & 0xFF`, shifts, and the results
  of wrapping or saturating operations. `low_byte` needs a forward interval
  fact on a temporary.
- **Interval sets in environments.** `Env` maps variables to a single
  interval, so `b != 0` cannot be recorded for a caller guarded by
  `if b != 0`.

## Missing in `estran-ir`

See the "Not yet" section of the crate documentation. In short: place
projections and tuples, reference creation and writes through `&mut`,
`SwitchInt` and enum discriminants, diverging calls, `Drop`, loops, and the
dataflow checks of `validate()`.

The hand-written fixtures in the tests are simplified. They do not mirror the
shape of real MIR: `RangeInclusive::contains`, for instance, is a call there.

## Facts measured on real MIR (rustc 1.97, stable)

Obtained with `cargo rustc --lib -- --emit=mir`, in debug and in release, on
`estran-examples`.

| Source | Debug | Release |
| --- | --- | --- |
| `x * 2` | `MulWithOverflow` followed by an `assert` | plain `Mul`, no check |
| `a / b` | zero and `MIN / -1` asserts, then `Div` | same |
| `x as u8` | `IntToInt` cast, no check | same |
| `t[i]` on a slice | `Lt` against the length, `assert`, then the read | same |
| `v[i]` on a `Vec` | call to `Index::index` | inlined |
| `generic_sum` | polymorphic, call to `Add::add` | polymorphic |
| `checked_mul(2).unwrap()` | two calls | inlined |

Consequence: every fallible operation must carry its own condition, derived
from the operation and its types, never from the assertions.

## Extraction: still open

Charon could not be tried in the environment where these notes were written:
it pins a specific nightly toolchain that could not be downloaded there. The
following comes from reading its repository and is **not verified by running
it**:

- it requires a pinned nightly with `rustc-dev`;
- prebuilt binaries exist for Linux and macOS only;
- `--monomorphize` exists, skips generic items and does not support
  `dyn Trait`;
- `--reconstruct-fallible-operations` merges the dynamic checks into the
  operation, but the resulting overflow mode still depends on the profile;
- the `charon` crate that reads its output is a git dependency outside semver.

The four questions of step 0 (installation on the target machine,
instantiated code, treatment of overflow checks, extraction time) remain to be
answered by a real run.
