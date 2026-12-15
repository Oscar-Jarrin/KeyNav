# Rust concepts reference

A lookup reference for the Rust concepts used in KeyNav, ordered so each one builds only on earlier ones. Each section has the same parts:
- **Idea:** the concept in the abstract.
- **In Rust:** the full explanation.
- **Example:** a toy domain (playlists, thermostats...), so it never gives away a KeyNav step.
- **Common errors:** what the compiler says and what it means.
- **In KeyNav:** where it shows up.

> The examples are illustrative; they'll be checked by compiling them once the toolchain is installed (PLAN step 0.1).

**Contents:** [Cargo, crates, modules](#cargo-crates-modules) · [Tests](#tests) · [Variables and types](#variables-and-types) · [Ownership](#ownership) · [Borrowing](#borrowing) · [Lifetimes](#lifetimes) · [Structs and impl](#structs-and-impl) · [Enums and match](#enums-and-match) · [Option, Result and ?](#option-result-and-) · [Error types](#error-types) · [String and &str](#string-and-str) · [Collections](#collections) · [Derive and standard traits](#derive-and-standard-traits) · [Traits, generics and dyn](#traits-generics-and-dyn) · [Closures](#closures) · [Iterators](#iterators) · [Threads](#threads) · [Channels](#channels) · [Arc, Mutex, atomics](#arc-mutex-atomics) · [Send and Sync](#send-and-sync) · [static and OnceLock](#static-and-oncelock) · [unsafe and FFI](#unsafe-and-ffi) · [Reading compiler errors](#reading-compiler-errors) · [fmt and clippy](#fmt-and-clippy)

---

## Cargo, crates, modules

**Idea.** Code is grouped at several levels. A *unit you compile and depend on* contains *namespaces*, which contain *items* (functions, types). The build tool knows the units and how they depend on each other.

**In Rust.** From big to small: **package → crate → module → item**.
- **Package:** a folder with a `Cargo.toml`. It holds at most one library crate plus any number of binary crates.
- **Crate:** the unit of compilation and of dependency.
  - A *binary crate* (`src/main.rs`) has `fn main` and produces an executable.
  - A *library crate* (`src/lib.rs`) exposes `pub` items to other crates.
- **Module:** a namespace inside a crate. The **parent declares it** with `mod zones;`, and its code lives in `zones.rs` (or `zones/mod.rs`). A file that no parent declares with `mod` is simply ignored.
- **Visibility:** everything is private to its module by default. `pub` makes it public; `pub(crate)` makes it public inside the crate only. `use crate::zones::Grid;` brings a name into scope.
- **Workspace:** several packages sharing one `target/` folder and one `Cargo.lock`, declared in a root `Cargo.toml`.
- **Dependencies** are listed under `[dependencies]`. *Features* switch on optional parts of a crate, e.g. `windows = { version = "...", features = ["Win32_UI_WindowsAndMessaging"] }`.
- **Commands:** `cargo check` (type-check only, fast), `cargo build`, `cargo run`, `cargo test`, `cargo fmt`, `cargo clippy`. Add `-p <package>` to target one package of a workspace.

**Example.**
```toml
# music/Cargo.toml  (workspace root)
[workspace]
members = ["playlist-core", "playlist-cli"]
resolver = "3"

# music/playlist-cli/Cargo.toml
[package]
name = "playlist-cli"
version = "0.1.0"
edition = "2024"

[dependencies]
playlist-core = { path = "../playlist-core" }
```
```rust
// playlist-core/src/lib.rs
mod shuffle;                 // the code lives in src/shuffle.rs
pub use shuffle::shuffle;    // re-export so users write playlist_core::shuffle

pub fn version() -> &'static str { "0.1" }

// playlist-cli/src/main.rs
fn main() {
    println!("playlist v{}", playlist_core::version());   // the crate name uses _ instead of -
}
```

**Common errors.**
- `unresolved import` / `file not found for module`: the `mod x;` line is missing, or the file is misplaced.
- `function is private`: add `pub`.
- `can't find crate`: the dependency is missing from *this* package's `Cargo.toml`.

**In KeyNav.** `keynav-core` + `keynav-windows` (step 0.3). The core's `Cargo.toml` doesn't list `windows`, so OS code there cannot compile.

---

## Tests

**Idea.** A test is a function that runs your code and fails loudly if the result is wrong. Tests define "done" before the code exists.

**In Rust.**
- **Unit tests** live in the same file as the code, inside `#[cfg(test)] mod tests { ... }`. `cfg(test)` means the block is only compiled when testing. `use super::*;` lets the tests see the file's items, including private ones.
- **Integration tests** live in `tests/*.rs` and only see the `pub` API, as an outside user would.
- **Assertions:** `assert!(cond)`, `assert_eq!(left, right)` (shows both values on failure), `assert_ne!`. A test that **panics** fails.
- **Expected failures:** `#[should_panic]`; or make the test return `Result<(), E>` and use `?` inside it.
- **Table-driven test:** a list of cases checked in one loop. Include the input in the failure message so you know which row broke.
- **Fakes:** to test code that talks to the outside world, have it talk to a *trait* ([Traits](#traits-generics-and-dyn)) and pass a fake implementation that records calls.
- **Run:** `cargo test` (all), `cargo test parse` (only tests whose name contains "parse"), `cargo test -- --nocapture` (show `println!` output).

**Example.**
```rust
pub fn celsius_to_f(c: f64) -> f64 { c * 9.0 / 5.0 + 32.0 }

pub fn parse_temp(s: &str) -> Option<i32> {
    s.strip_suffix('C')?.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freezing_point() {
        assert_eq!(celsius_to_f(0.0), 32.0);
    }

    #[test]
    fn parse_table() {
        let cases = [
            ("21C", Some(21)),
            (" -3 C", Some(-3)),
            ("21", None),     // missing unit
            ("C", None),      // missing number
        ];
        for (input, expected) in cases {
            assert_eq!(parse_temp(input), expected, "input: {input:?}");
        }
    }
}
```

**Common errors.** A test that compiles but never runs is usually missing `#[test]`. "cannot find function" inside `mod tests` usually means `use super::*;` is missing.

**In KeyNav.** Every core module. Strategy names (unit, table-driven, trait fake, smoke) are defined in [PLAN.md](PLAN.md#how-to-use-this-plan).

---

## Variables and types

**Idea.** A name bound to a value of a known type. The compiler knows every type before the program runs.

**In Rust.**
- `let x = 5;` is **immutable** by default; `let mut x = 5;` can change.
- Types are usually inferred, but you can write them: `let x: u32 = 5;`.
- **Scalar types:** `i32`/`i64` (signed), `u8`/`u32`/`usize` (unsigned; `usize` is used for indexes and lengths), `f32`/`f64`, `bool`, `char` (a Unicode character).
- **No implicit conversions:** `let y: i64 = x as i64;`. `as` can silently truncate, so prefer `i64::from(x)` or `u8::try_from(x)?` when the value could fail to fit.
- **Shadowing:** `let x = x + 1;` creates a new `x` and hides the old one. This is common when converting: `let n = n.trim();`.
- **Tuples** `(i32, bool)`, **arrays** `[u8; 4]` (fixed size, the size is part of the type).
- `const MAX: u32 = 10;` is a compile-time constant.
- **Blocks are expressions:** `let y = if a { 1 } else { 2 };`. The last line without `;` is the value.

**Example.**
```rust
const MAX_VOLUME: u8 = 100;

fn louder(v: u8, step: u8) -> u8 {
    let next = v.saturating_add(step);   // never overflows
    if next > MAX_VOLUME { MAX_VOLUME } else { next }   // no `return` needed
}
```

**Common errors.**
- `cannot assign twice to immutable variable`: add `mut`.
- `mismatched types expected i64, found i32`: convert explicitly.
- A trailing `;` on the last line makes the block return `()` ("expected `u8`, found `()`").

---

## Ownership

**Idea.** Every piece of memory has exactly one owner, and it's freed automatically when the owner goes away. There's no garbage collector and no manual `free`.

**In Rust.**
- **Rule 1:** each value has one owner (a variable, a field, a collection slot).
- **Rule 2:** when the owner goes out of scope, the value is dropped (freed, files closed...).
- **Rule 3:** assigning or passing a value **moves** it. The old name becomes unusable, which the compiler enforces.
- **`Copy` types** (integers, floats, `bool`, `char`, and tuples/arrays of them) are duplicated instead of moved, because copying them is trivial.
- **`.clone()`** makes an explicit deep copy of non-`Copy` types (`String`, `Vec`...). It's fine when data is small, as in KeyNav.
- A function that takes `T` (not `&T`) **consumes** its argument.

**Example.**
```rust
struct Song { title: String }

fn play(song: Song) { println!("playing {}", song.title); }   // takes ownership

fn main() {
    let a = Song { title: String::from("Intro") };
    let b = a;              // moved: `a` is now invalid
    // play(a);             // error[E0382]: use of moved value: `a`
    play(b);                // moved into play(); dropped when play() returns
    let n = 3; let m = n;   // i32 is Copy: both n and m are usable
    println!("{n} {m}");
}
```

**Common errors.**
- `E0382 use of moved value`: you moved it earlier. Either borrow instead (`&a`), clone, or restructure so it isn't needed afterwards.
- `E0507 cannot move out of borrowed content`: you tried to take ownership of something you only borrowed. Clone it, or use `std::mem::take`.

**In KeyNav.** A `KeyEvent` sent through a channel is moved to the receiving thread, so two threads can never touch it at once.

---

## Borrowing

**Idea.** Temporary access to a value without taking ownership. It's either *many readers* or *one writer*, never both at once.

**In Rust.**
- `&T` is a **shared borrow** (read-only); any number can exist at once.
- `&mut T` is an **exclusive borrow** (read/write); only one can exist, and no `&T` can exist at the same time.
- The **borrow checker** proves at compile time that no borrow outlives its owner and that the rules above hold. This removes data races and dangling pointers.
- A borrow ends at its **last use**, not at the end of the block (this is called NLL, non-lexical lifetimes).
- Methods: `&self` reads, `&mut self` modifies, `self` consumes.
- **Function parameters:** take `&T` when you only read, `&mut T` when you modify, `T` when you store or consume it.

**Example.**
```rust
fn total_secs(durations: &Vec<u32>) -> u32 {
    let mut sum = 0;
    for d in durations { sum += d; }
    sum
}

fn add_track(durations: &mut Vec<u32>, secs: u32) { durations.push(secs); }

fn main() {
    let mut d = vec![180, 200];
    add_track(&mut d, 240);
    let first = &d[0];          // shared borrow
    // add_track(&mut d, 10);   // error[E0502]: `first` still used below
    println!("{first} {}", total_secs(&d));
    add_track(&mut d, 10);      // fine: `first` is no longer used
}
```

**Common errors.**
- `E0502 cannot borrow as mutable because it is also borrowed as immutable`: shorten the shared borrow (copy the value out, or reorder the code).
- `E0499 cannot borrow as mutable more than once`: split the work, or restructure the data.
- `E0596 cannot borrow as mutable`: the variable is missing `mut`.

**In KeyNav.** States don't hold a reference back to the machine that owns them; instead they **return** a `Transition` (see [Enums](#enums-and-match)). That sidesteps a whole class of borrow conflicts.

---

## Lifetimes

**Idea.** Labels that say "this reference must not outlive that data". They describe how long references live; they don't change anything at runtime.

**In Rust.**
- `'a` is a lifetime parameter. In `fn longest<'a>(x: &'a str, y: &'a str) -> &'a str`, the result is valid as long as *both* inputs are.
- The compiler infers lifetimes in most functions (*elision rules*). You only write them when a function returns a reference and it's ambiguous which input it came from, or when a struct stores a reference.
- `'static` means "lives for the whole program": string literals, and `static` items.
- **Practical rule for this project:** if the compiler asks for a lifetime in a struct, first try **owning** the data (`String` instead of `&str`, `Vec<T>` instead of `&[T]`).

**Example.**
```rust
struct Artist { name: String }            // owns its data: no lifetime needed
struct ArtistView<'a> { name: &'a str }   // borrows: can't outlive the source
fn first_word(s: &str) -> &str {          // elided: the result borrows from `s`
    s.split(' ').next().unwrap_or("")
}
```

**Common errors.**
- `missing lifetime specifier`: consider owning the data.
- `borrowed value does not live long enough`: the owner is dropped while a reference is still in use. Move the owner to a longer-lived scope.

---

## Structs and impl

**Idea.** A named group of fields (data), plus functions attached to it (behaviour). Reuse comes from composition and traits; there's no inheritance.

**In Rust.**
- `struct Name { field: Type }`; also *tuple structs* `struct Meters(f64);` and *unit structs* `struct Marker;`.
- **Newtype:** a tuple struct with one field. It gives a primitive its own type so it can't be mixed up (`Meters` vs `Seconds`).
- `impl Name { ... }` holds methods (they take `self`, `&self` or `&mut self`) and *associated functions* (no `self`, called as `Name::new()`). `new` is a convention, not a keyword.
- `Self` is the type being implemented.
- Fields are private outside the module unless marked `pub`. That gives you encapsulation: offer methods and keep the invariants inside.

**Example.**
```rust
pub struct Thermostat { target: i32, current: i32 }

impl Thermostat {
    pub fn new(target: i32) -> Self { Self { target, current: 20 } }
    pub fn heating(&self) -> bool { self.current < self.target }      // reads
    pub fn set_target(&mut self, t: i32) { self.target = t.clamp(5, 30); }  // modifies
}

pub struct Celsius(pub i32);   // newtype
```

**Common errors.**
- `missing field`: initialise every field.
- `no method named X found`: the method is in the wrong `impl`, or a trait isn't imported (`use`).

**In KeyNav.** `BindTracker`, `Config`, the zone grid, `Key` (a newtype over a key code).

---

## Enums and match

**Idea.** A value that is exactly **one of** a fixed set of variants, each of which may carry its own data. Matching forces you to handle every variant.

**In Rust.**
- `enum Shape { Circle { r: f64 }, Square(f64), Empty }`: variants can be struct-like, tuple-like or bare.
- `match value { pattern => expr, ... }` is **exhaustive**: forgetting a variant is a compile error. That's the main safety benefit, because adding a new variant shows you every place that must handle it.
- `_ => ...` is a catch-all. Use it sparingly, since it hides new variants.
- **Patterns** can bind data (`Shape::Square(side) => ...`), have guards (`n if n > 10 => ...`), or combine alternatives (`A | B => ...`).
- `if let Some(x) = opt { ... }` handles one variant; `let Some(x) = opt else { return; };` exits early when the pattern doesn't match.
- Enums can have `impl` blocks too.
- **When to use an enum:** the set of variants is known and closed (modes, actions, messages).

**Example.**
```rust
enum PlayerCmd { Play, Pause, Seek { secs: u32 }, Volume(u8) }

enum Next { Stay, Stop }

fn apply(cmd: PlayerCmd, pos: &mut u32) -> Next {
    match cmd {
        PlayerCmd::Play | PlayerCmd::Pause => Next::Stay,
        PlayerCmd::Seek { secs } => { *pos = secs; Next::Stay }
        PlayerCmd::Volume(0) => Next::Stop,     // a literal inside a pattern
        PlayerCmd::Volume(_) => Next::Stay,
    }
}
```

**Common errors.** `E0004 non-exhaustive patterns: X not covered`: add that arm. The error lists exactly which variants are missing.

**In KeyNav.** `KeyEvent`, `Action`, `Mode`, `Transition`, `MouseCmd`, `HudCmd`. The returned `Transition` (`Stay` / `SwitchTo(mode)`) is applied by one flat main loop.

---

## Option, Result and ?

**Idea.** There are no null and no exceptions. "Maybe nothing" and "maybe failed" are ordinary values in the type, so you *can't forget* to handle them.

**In Rust.**
- `Option<T>` is `Some(T)` or `None`.
- `Result<T, E>` is `Ok(T)` or `Err(E)`.
- **`?` operator:** inside a function returning `Result` (or `Option`), `expr?` means "if this is `Err`/`None`, return it from the function now; otherwise unwrap the value". It also converts error types via `From`.
- **Useful methods:**
  - `map` (transform the inside value);
  - `ok_or(err)` (`Option` → `Result`);
  - `unwrap_or(default)`;
  - `and_then` (chain another fallible step);
  - `is_some()`;
  - `ok()` (`Result` → `Option`).
- **`unwrap()` / `expect("msg")`** crash (*panic*) on `None`/`Err`. Only use them in tests, at startup, or when it's truly impossible, and say why in `expect`.

**Example.**
```rust
fn parse_volume(s: &str) -> Result<u8, String> {
    let n: u32 = s.trim().parse().map_err(|_| format!("not a number: {s:?}"))?;
    if n > 100 { return Err(format!("too loud: {n}")); }
    Ok(n as u8)
}

fn first_even(v: &[i32]) -> Option<i32> {
    for &x in v { if x % 2 == 0 { return Some(x); } }
    None
}
```

**Common errors.**
- `the ? operator can only be used in a function that returns Result or Option`: change the function's return type.
- `expected u8, found Result<u8, _>`: you forgot to handle the `Result`; use `?` or `match`.

**In KeyNav.** Parsing binds, loading the config. The hook and the main loop must **never** panic.

---

## Error types

**Idea.** An error carries enough information to say *what* went wrong and *where*.

**In Rust.**
- Define a small `enum` per module: `enum ConfigError { Io(std::io::Error), BadLine { line: usize, text: String } }`.
- Implement `std::fmt::Display` (the human message) and `std::error::Error`.
- Implement `From<io::Error> for ConfigError` so that `?` converts automatically.
- The `thiserror` crate can generate this boilerplate; we'll consider it once the hand-written version is understood.

**Example.**
```rust
use std::fmt;

#[derive(Debug)]
pub enum PlaylistError { Empty, BadDuration { line: usize } }

impl fmt::Display for PlaylistError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            PlaylistError::Empty => write!(f, "playlist is empty"),
            PlaylistError::BadDuration { line } => write!(f, "line {line}: bad duration"),
        }
    }
}
impl std::error::Error for PlaylistError {}
```

**In KeyNav.** `ParseError` for binds; `ConfigError` names the offending line (Python defect 10).

---

## String and &str

**Idea.** Text that you *own* (and can grow) vs a *view* into text owned by someone else.

**In Rust.**
- `String` is owned, heap-allocated and growable. `&str` is a borrowed slice of UTF-8 text; string literals are `&'static str`.
- **Convention:** parameters take `&str` (a `&String` converts automatically); struct fields store `String`.
- **Conversions:** `s.to_string()` / `String::from(s)` (`&str` → `String`); `&owned` or `owned.as_str()` (`String` → `&str`).
- **Useful methods:**
  - `split('+')`, `trim()`, `to_lowercase()`;
  - `strip_prefix`/`strip_suffix`;
  - `parse::<T>()`;
  - `chars()`;
  - `format!("{a}+{b}")`.
- **You can't index by number** (`s[0]`), because UTF-8 characters vary in size. Use `chars()` or byte slices on known ASCII.

**Example.**
```rust
fn normalize_tag(tag: &str) -> String {
    tag.trim().to_lowercase().replace(' ', "-")
}

fn split_pair(s: &str) -> Option<(&str, &str)> {   // returns views into `s`
    s.split_once('=')
}
```

**Common errors.**
- `expected &str, found String`: add `&`.
- `expected String, found &str`: add `.to_string()`.

**In KeyNav.** Bind text like `"shift+k"` is parsed once into a structured `Bind` (Python defect 7).

---

## Collections

**Idea.** A list (ordered), a map (key → value), a set (unique items, fast lookup).

**In Rust.**
- `Vec<T>`: `push`, `pop`, `len`, `v[i]` (panics if out of range), `v.get(i)` (returns an `Option`), `last`, `contains`, `retain`.
- `HashMap<K, V>`:
  - `insert`;
  - `get(&k)` returns `Option<&V>`;
  - `contains_key`, `remove`;
  - the *entry API* (`*map.entry(k).or_insert(0) += 1`).
- `HashSet<T>`: `insert` (returns `false` if already present, which is handy for spotting repeats), `remove`, `contains`, set ops (`union`, `is_subset`...).
- Keys of maps and sets must implement `Hash + Eq` (usually via `#[derive]`).
- `BTreeMap`/`BTreeSet`: sorted versions, with deterministic iteration order.
- Iterating: `for x in &v` (borrow), `for x in &mut v` (modify), `for x in v` (consume).

**Example.**
```rust
use std::collections::{HashMap, HashSet};

fn play_counts(log: &[&str]) -> HashMap<String, u32> {
    let mut counts = HashMap::new();
    for song in log { *counts.entry(song.to_string()).or_insert(0) += 1; }
    counts
}

let mut seen = HashSet::new();
let first_time = seen.insert("Intro");   // true
let again      = seen.insert("Intro");   // false: it was already there
```

**Common errors.**
- `the trait bound X: Hash is not satisfied`: derive `Hash, Eq, PartialEq` on the key type.
- `cannot borrow as mutable` while iterating: collect the changes first, apply them after the loop.

**In KeyNav.** A `HashSet<Key>` of held keys; a `HashMap<Bind, Action>` from the config; a `Vec<Rect>` zone history stack.

---

## Derive and standard traits

**Idea.** Common abilities ("can be printed", "can be compared", "can be copied") are standard interfaces, and the compiler can write them for you.

**In Rust.** `#[derive(...)]` auto-implements:

| Trait | Gives you |
|---|---|
| `Debug` | `{:?}` printing (for logs and test failures) |
| `Clone` | `.clone()` |
| `Copy` | implicit copy instead of move; only for small types whose fields are all `Copy` |
| `PartialEq`, `Eq` | `==` |
| `Hash` | usable as a `HashMap`/`HashSet` key (needs `Eq`) |
| `PartialOrd`, `Ord` | `<` and sorting |
| `Default` | `T::default()` |

`Display` (`{}` printing) is never derived; you write it by hand. `From`/`Into` are conversions.

**Example.**
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Genre { Rock, Jazz, Ambient }
```

**Common errors.** `X doesn't implement Debug` (often seen in `assert_eq!`): add `#[derive(Debug)]`.

**In KeyNav.** `Key`, `Bind`, `Action` and the message enums derive most of these.

---

## Traits, generics and dyn

**Idea.** A *contract*: a named set of operations a type promises to provide. Code written against the contract works with any type that keeps it. Real and fake implementations become interchangeable.

**In Rust.**
- `trait Speaker { fn play(&mut self, freq: u32); }` declares it; `impl Speaker for UsbSpeaker { ... }` keeps it.
- Traits hold behaviour only (no fields). Methods may have default bodies.
- **Two ways to accept "any type implementing the trait":**

| | Generics (static dispatch) | `dyn Trait` (dynamic dispatch) |
|---|---|---|
| Syntax | `fn run<S: Speaker>(s: &mut S)` or `impl Speaker` | `fn run(s: &mut dyn Speaker)`, `Box<dyn Speaker>` |
| How a call is resolved | At compile time: a separate copy of `run` is generated per type | At runtime, through a *vtable* (a table of function pointers) |
| Mixing types in one `Vec` | No | Yes: `Vec<Box<dyn Speaker>>` |
| Cost | Zero call overhead; bigger binary | One pointer hop per call |
| Downside | The type parameter spreads to every struct that holds it | The trait must be *dyn-compatible*: no generic methods, no returning `Self` |

- **Why `Box`:** a `dyn Trait` has no size known at compile time, so it must sit behind a pointer: `&dyn T`, `Box<dyn T>` (owned) or `Arc<dyn T>` (shared).
- **Across threads:** require it explicitly, as in `Box<dyn Speaker + Send>` ([Send and Sync](#send-and-sync)).
- **Enum vs dyn:** if you know every variant now, use an enum. If implementations are chosen elsewhere (real vs fake, Windows vs Linux), use a trait.
- **Fakes in tests:** implement the trait with a struct that records calls, then assert on the recording.

**Example.**
```rust
pub trait Speaker { fn beep(&mut self, freq: u32); }

pub struct Alarm { speaker: Box<dyn Speaker + Send> }
impl Alarm {
    pub fn ring(&mut self) { self.speaker.beep(440); self.speaker.beep(880); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    // The fake records every call. Its Vec is shared through Arc<Mutex<..>>
    // so the test can still read it after handing the fake to the Alarm.
    struct Recorder(Arc<Mutex<Vec<u32>>>);
    impl Speaker for Recorder {
        fn beep(&mut self, f: u32) { self.0.lock().unwrap().push(f); }
    }

    #[test]
    fn ring_beeps_twice_rising() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let mut alarm = Alarm { speaker: Box::new(Recorder(log.clone())) };
        alarm.ring();
        assert_eq!(*log.lock().unwrap(), vec![440, 880]);
    }
}
```

**Common errors.**
- `the trait X is not dyn compatible`: remove generic methods / `Self` returns, or use generics instead.
- `the size for values of type dyn X cannot be known`: put it behind `Box`/`&`.
- `method not found`: the trait isn't in scope; `use` it.

**In KeyNav.** `MouseOutput`, `Hud`, possibly `InputSource` and `State`, i.e. the seams between core and OS.

---

## Closures

**Idea.** An anonymous function that can use variables from the place where it was written (it *captures* them).

**In Rust.**
- Syntax: `|a, b| a + b`, `|x: i32| -> i32 { x * 2 }`, `|| println!("hi")`.
- **How it captures is inferred from the body,** and that determines which trait the closure implements:
  - `Fn`: it only reads its captures; it can be called many times, even concurrently.
  - `FnMut`: it modifies its captures; it needs to be `mut` to call.
  - `FnOnce`: it consumes (moves out of) its captures; it can be called once.
- **`move |...| ...`** takes captured variables **by value** (ownership moves into the closure). This is required by `thread::spawn`, because the thread may outlive the current function.
- **Accepting closures:** `fn apply<F: Fn(i32) -> i32>(f: F)`, or `Box<dyn Fn(i32) -> i32>` to store them.
- **Function pointers:** a plain `fn`, or a closure that captures nothing, can become a bare function pointer `fn(i32) -> i32`. A *capturing* closure can't. That matters for OS callbacks ([static and OnceLock](#static-and-oncelock)).

**Example.**
```rust
let mut skipped = 0;
let mut skip = || skipped += 1;   // FnMut: mutably borrows `skipped`
skip(); skip();
println!("{skipped}");            // 2: the closure's borrow ended at its last use

let min_secs = 120;
let long_songs: Vec<u32> = vec![90, 200, 300]
    .into_iter()
    .filter(|&d| d >= min_secs)   // Fn: only reads `min_secs`
    .collect();
```

**Common errors.**
- `closure may outlive the current function, but it borrows X`: add `move`.
- `cannot borrow X as mutable because it is also borrowed` by a live closure: finish using the closure first.

**In KeyNav.** Thread bodies (`spawn(move || ...)`), iterator filters.

---

## Iterators

**Idea.** A lazy stream of items that you transform step by step and consume at the end.

**In Rust.**
- `.iter()` yields `&T`, `.iter_mut()` yields `&mut T`, `.into_iter()` yields `T` (consuming the collection).
- **Adapters** are lazy and do nothing until consumed: `map`, `filter`, `enumerate`, `zip`, `take`, `skip`, `rev`, `chain`.
- **Consumers:** `collect::<Vec<_>>()`, `sum`, `count`, `any`, `all`, `find`, `max_by_key`, `for` loops.
- **Project rule:** prefer a plain `for` loop when a chain gets longer than ~3 steps or needs comments.

**Example.**
```rust
let titles = ["Intro", "Outro", "Interlude"];
let n = titles.iter().filter(|t| t.starts_with("In")).count();      // 2
for (i, t) in titles.iter().enumerate() { println!("{i}: {t}"); }
```

**Common errors.** `a value of type Vec<_> cannot be built from an iterator over &T`: add `.cloned()`/`.copied()`, or collect into `Vec<&T>`.

---

## Threads

**Idea.** Several flows of execution running at the same time, each doing its own job.

**In Rust.**
- `let handle = std::thread::spawn(move || { ... });` starts a thread; `handle.join()` waits for it and returns a `Result` (it's `Err` if the thread panicked).
- **The closure must be `'static` + `Send`:** it can't borrow locals from the spawning function. So it must **own** everything it uses (`move`), or share it via `Arc` ([Arc](#arc-mutex-atomics)).
- `std::thread::Builder::new().name("hook".into())` names a thread, which helps debugging.
- `thread::scope(|s| { s.spawn(|| ...); })` lets threads borrow locals because they're guaranteed to finish inside the scope. It's useful for tests; our long-lived threads use plain `spawn`.
- When `main` returns, the program ends, and other threads are killed without cleanup.

**Example.**
```rust
use std::thread;

let names = vec!["a".to_string(), "b".to_string()];
let h = thread::spawn(move || {          // `names` moves into the thread
    for n in &names { println!("worker sees {n}"); }
    names.len()
});
let count = h.join().expect("worker panicked");
```

**Common errors.**
- `closure may outlive the current function`: add `move`.
- `X cannot be sent between threads safely`: see [Send and Sync](#send-and-sync).

**In KeyNav.** Hook thread, tracker thread, state thread, mouse thread, HUD thread.

---

## Channels

**Idea.** A queue between threads. One side sends owned messages; the other receives them in order. Threads cooperate *by passing data*, not by sharing it.

**In Rust.**
- `let (tx, rx) = std::sync::mpsc::channel::<Msg>();` creates the pair. *mpsc* = multiple producers, single consumer.
- `tx.send(msg)` **moves** the message into the queue. It returns `Err` if the receiver is gone.
- `tx.clone()` creates another sender for another producer.
- `rx.recv()` blocks until a message arrives. It returns `Err` when **every sender has been dropped**, which is the natural shutdown signal: `while let Ok(msg) = rx.recv() { ... }` ends by itself.
- **`rx.recv_timeout(Duration::from_millis(30))`** returns a message, or `Err(RecvTimeoutError::Timeout)` after 30 ms, or `Err(Disconnected)`. That gives you "react to events, *and* run a tick regularly" in one loop.
- `rx.try_recv()` never blocks.
- `sync_channel(n)` is a bounded queue, where `send` blocks when it's full.
- **Pipeline pattern:** each stage owns the `Receiver` of its input and a `Sender` to the next stage.

**Example.**
```rust
use std::{sync::mpsc, thread, time::Duration};

enum Temp { Reading(i32) }

let (tx, rx) = mpsc::channel();
thread::spawn(move || {
    for t in [19, 20, 22] { tx.send(Temp::Reading(t)).unwrap(); }
    // tx is dropped here, so the receiver's loop ends
});

loop {
    match rx.recv_timeout(Duration::from_millis(30)) {
        Ok(Temp::Reading(t)) => println!("got {t}"),
        Err(mpsc::RecvTimeoutError::Timeout) => println!("tick"),
        Err(mpsc::RecvTimeoutError::Disconnected) => break,
    }
}
```

**Common errors.**
- A program that hangs forever: a `Sender` is still alive somewhere (often a clone kept in `main`), so `recv()` never ends. Drop it.
- `use of moved value: tx`: clone it before moving it into the second thread.

**In KeyNav.** `KeyEvent`s from the hook; `MouseCmd` / `HudCmd` to their threads; `recv_timeout` drives the movement tick (Layer 4).

---

## Arc, Mutex, atomics

**Idea.** When several threads really must share the same data: shared ownership, plus a way to modify safely without two threads writing at once.

**In Rust.**
- **`Arc<T>`** ("atomically reference-counted") gives several owners of the same value across threads. `Arc::clone(&a)` copies the *pointer* and bumps a counter; the value is freed when the last `Arc` is dropped. **Read-only** by itself.
- **`Mutex<T>`** allows one thread at a time. `m.lock().unwrap()` returns a guard that derefs to `&mut T` and unlocks when it's dropped. `Arc<Mutex<T>>` is the classic "shared mutable".
- **`RwLock<T>`**: many readers or one writer.
- **Atomics** (`AtomicBool`, `AtomicU32`...): a single value that can be read and written from any thread without a lock, very cheaply. `flag.store(true, Ordering::SeqCst)`, `flag.load(Ordering::SeqCst)`. `SeqCst` is the simplest, safest ordering; we'll use it everywhere.
- **Preference order:** channels > `Arc<T>` (read-only) > atomics > `Mutex`. Hold locks as briefly as possible.

**Example.**
```rust
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

let paused = Arc::new(AtomicBool::new(false));
let p2 = Arc::clone(&paused);
std::thread::spawn(move || {
    if p2.load(Ordering::SeqCst) { /* skip work */ }
});
paused.store(true, Ordering::SeqCst);

let settings = Arc::new(vec![1, 2, 3]);   // shared read-only config
let s2 = Arc::clone(&settings);
```

**Common errors.**
- `cannot borrow data in an Arc as mutable`: wrap the inner value in a `Mutex`, or use an atomic.
- A deadlock (hang) when locking twice: don't hold a guard while calling code that locks again.

**In KeyNav.** `Arc<Config>` shared between threads; an `AtomicBool` "mouse mode" read by the hook (Layer 2).

---

## Send and Sync

**Idea.** Compile-time labels that say whether a type is safe to *move to* another thread (`Send`) or to *share between* threads (`Sync`).

**In Rust.**
- Both are **auto traits**: the compiler implements them automatically when all fields are `Send`/`Sync`.
- Most types are both. Exceptions:
  - `Rc` (not thread-safe reference counting) is neither; use `Arc`.
  - `RefCell` is `Send` but not `Sync`.
  - Raw pointers and many OS handles are neither.
- `thread::spawn` requires the closure to be `Send`; `static` items require `Sync`.
- For trait objects you must ask for it explicitly: `Box<dyn Trait + Send>`.
- **If the compiler says something isn't `Send`, it's almost always right.** Restructure the code (create the thing *inside* the thread, or send plain data instead) rather than forcing it.

**Common errors.** `X cannot be sent between threads safely ... the trait Send is not implemented for Y`. The message names the inner field `Y` that's the culprit.

**In KeyNav.** Win32 window handles must stay on the thread that created them: the HUD creates its window *inside* its own thread.

---

## static and OnceLock

**Idea.** A global value that lives for the whole program. It's a last resort, used when a function can't receive data any other way.

**In Rust.**
- `static NAME: Type = value;` must be a compile-time constant value, and the type must be `Sync`.
- `static mut` is unsafe and discouraged; avoid it.
- **`std::sync::OnceLock<T>`** is a static that's empty at start and set **once** at runtime: `CELL.set(v)` once, then `CELL.get()` returns `Option<&T>` from anywhere. It's safe and needs no `unsafe`.
- `LazyLock<T>` is the same, but initialised by a closure on first access.
- **Why we need it:** some OS callbacks must be a bare `extern "system" fn` (a function pointer), which [can't capture](#closures) a `Sender`. So the sender goes into a `static OnceLock` that the callback reads.

**Example.**
```rust
use std::sync::{OnceLock, mpsc::Sender};

static LOG_TX: OnceLock<Sender<String>> = OnceLock::new();

fn callback_without_context(msg: &str) {      // imagine the OS calls this
    if let Some(tx) = LOG_TX.get() {
        let _ = tx.send(msg.to_string());     // ignore the error if the receiver is gone
    }
}

fn setup(tx: Sender<String>) {
    LOG_TX.set(tx).expect("setup called twice");
}
```

**In KeyNav.** `static EVENT_TX: OnceLock<Sender<KeyEvent>>` read by the keyboard hook (step 1.2).

---

## unsafe and FFI

**Idea.** Calling code the compiler can't check (the operating system, C libraries). You mark those spots and take personal responsibility for their correctness.

**In Rust.**
- **FFI** (*foreign function interface*) means calling functions written in another language, here the Win32 API.
- `unsafe { ... }` allows a handful of extra operations: calling `unsafe fn`s (all raw OS calls), dereferencing raw pointers, accessing `static mut`. It does **not** switch off the borrow checker anywhere else.
- **Project rules:**
  - keep each block tiny;
  - wrap it in a **safe function** with a clear contract;
  - write a `// SAFETY:` comment explaining why it's valid;
  - only in `keynav-windows`.
- `extern "system" fn name(...)` is a function using the calling convention Windows expects for callbacks. It must **never panic**, because unwinding across the OS boundary aborts the process.
- **The `windows` crate** is Microsoft's generated bindings. Each API area is behind a **feature** (e.g. `Win32_UI_WindowsAndMessaging`, `Win32_UI_Input_KeyboardAndMouse`). Signatures change between versions, so always check docs.rs for the version in `Cargo.toml`.
- Win32 conventions:
  - handles (`HHOOK`, `HWND`);
  - `Result` returns from the crate;
  - structs filled through pointers;
  - `LRESULT`/`WPARAM`/`LPARAM` as integer-like wrappers.

**Example (generic shape, not a real API):**
```rust
mod ffi {
    unsafe extern "C" { pub fn c_get_level() -> i32; }   // an imagined C function
}

/// Safe wrapper: callers can't misuse it.
pub fn level() -> i32 {
    // SAFETY: c_get_level takes no arguments, has no preconditions,
    // and returns a plain integer.
    unsafe { ffi::c_get_level() }
}
```

**In KeyNav.** The keyboard hook (1.2, 2.2), `SendInput` (4.1), the overlay window (2.4, 5.1). Claude writes the first version of each and explains it line by line.

---

## Reading compiler errors

Rust's errors are long because they're useful. Read them in this order:
1. **The first error only.** Later errors are often caused by the first one. Fix it and recompile.
2. **The code** (`E0382`...). `rustc --explain E0382` prints a full explanation with examples.
3. **The labels under the code:** `^^^ value moved here`, `--- borrow later used here`. They tell the story.
4. **`help:` and `note:` lines.** They often contain the exact fix, sometimes as a diff.
5. Still stuck? Write down what you *predicted* and what happened. The gap is the concept to revisit here.

Use `cargo check` for a fast loop; rust-analyzer shows the same errors inline.

---

## fmt and clippy

- **`cargo fmt`** reformats the code to the standard style. Run it before every commit; never argue with it.
- **`cargo clippy`** is a linter with hundreds of checks. It catches bugs and suggests more idiomatic code (e.g. "use `if let` instead of `match` with one arm"). Each warning links to an explanation. Treat its suggestions as lessons: in the review phase, we read them together.
- `cargo clippy -- -D warnings` makes warnings fail the build (the "clean" bar for a step).
- `#[allow(clippy::lint_name)]` silences a lint locally, but only with a comment saying why.
