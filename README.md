# estran

A validity-domain checker for Rust.

An *estran* is the French word for the foreshore: the strip of land between
the low-tide mark and the high-tide mark. A value that stays between its two
bounds is safe. `estran` proves that the values in your program stay there.

> Status: step 0. The constraint and interval layer (`estran-domains`) and
> the internal representation (`estran-ir`) exist and are tested. The
> analysis and the MIR front end are not implemented yet, so the tool does
> not check any program so far.

## Why

On 4 June 1996, Ariane 5 flight 501 was destroyed about forty seconds after
lift-off. A 64-bit floating-point value was converted to a 16-bit signed
integer and did not fit. The code came from Ariane 4, where the value was
always small. Nobody had written down the domain in which that conversion was
valid.

In August 2013, NASA lost contact with the Deep Impact probe after an overflow
in its on-board time sent the computer into a reboot loop. The mission had
outlived the range its clock was designed for.

In both cases the code was correct inside a domain that existed only in its
authors' heads. `estran` makes that domain explicit and checks it.

## What it does

For every function, `estran` infers the set of inputs for which every
operation is defined: no arithmetic overflow, no division by zero, no
out-of-bounds index, no lossy `as` conversion, no reachable panic. It then
checks every call site against the callee's domain, all the way up to the
places where values enter the program.

```rust
fn double(x: i32) -> i32 { x * 2 }
// inferred domain: i32::MIN / 2 <= x <= i32::MAX / 2

fn f(x: i32) -> i32 { double(x + 10) }
// inferred domain: i32::MIN / 2 - 10 <= x <= i32::MAX / 2 - 10
```

Design principles:

- **Strict.** Anything that cannot be proved is rejected, like the borrow
  checker does. There is always a way out: a narrower `requires`, a runtime
  guard, or a checked operation.
- **No solver in the loop.** Every decision is a deterministic algorithm, so
  the same code always gets the same verdict, fast enough for an editor.
- **An honest guarantee.** The promise is "analysed code never leaves its
  domain", not "the program never crashes". Everything that rests on trust is
  listed in a coverage report.

## Layout

| Crate | Role |
| --- | --- |
| `estran-domains` | Constraint language and verification domains (intervals first) |
| `estran-ir` | Simplified internal representation of functions, operations and calls |
| `estran-analysis` | Backward and forward passes, function summaries, diagnostics |
| `estran-frontend` | Extraction of rustc's MIR into `estran-ir` |
| `estran-contracts` | The `requires` and `ensures` attributes |
| `cargo-estran` | The `cargo estran` subcommand; version 0.0.0 is a placeholder that analyses nothing |
| `estran` | Placeholder meant to reserve the name on crates.io; documentation only |
| `estran-examples` | Small functions used as analysis targets and fixtures |

Only `estran-frontend` is meant to depend on the compiler.

Open design points for the next step are listed in
[docs/step-1-design-notes.md](docs/step-1-design-notes.md).

## Building

```sh
cargo build --workspace
cargo test --workspace
```

The minimum supported Rust version is 1.100. CI checks it on every pull
request.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in this work by you, as defined in the Apache-2.0
license, shall be dual licensed as above, without any additional terms or
conditions.
