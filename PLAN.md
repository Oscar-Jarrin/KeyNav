# KeyNav Rust rewrite: PLAN

The roadmap for the Windows Rust version. Concepts are explained in depth in [CONCEPTS.md](CONCEPTS.md); this file says **what to build, in which order, and how we know it works**.

---

## How to use this plan

**Detail is added when a layer starts.** Every layer and step is listed below, but only at outline level. When we start a layer, Claude expands its section in this file with:
- its substeps,
- the contract (files with signatures and `todo!()` bodies),
- a test table.

Finished layers keep their detail as a record.

**Every step follows the loop from CLAUDE.md §0:**
1. **Brief (Claude):** the goal and the concepts, with links to CONCEPTS.md.
2. **Contract (Claude):** types, signatures, `todo!()` bodies and tests.
3. **Attempt (you):** before each `cargo check` / `cargo test`, predict whether it will pass. Read the compiler error before asking for help.
4. **Review (Claude):** escalating hints, then the idiomatic version.
5. **Recap (Claude):** three lines on what the step taught.

**A step is done when** `cargo test`, `cargo fmt` and `cargo clippy` are all clean and its smoke checklist (if any) passes.

**Tests.** Each layer marks 1-2 (or more) tests as **✍ you write**. Where each one teaches a testing technique you haven't used yet. Claude writes the rest. Every layer has a table: *test · what it checks · strategy*. There are four strategies:

| Strategy | How it works | Used for |
|---|---|---|
| **Unit** | Call a function, `assert_eq!` the result. | Pure logic in `keynav-core`. |
| **Table-driven** | A list of `(input, expected)` rows checked in one loop. One test covers many cases. | Parsers and the tracker. |
| **Trait fake** | Code talks to a trait. The test passes a fake implementation that *records* calls, then checks the recording. | States, which talk to the mouse and the HUD. |
| **Smoke checklist** | Manual: run the program and do X; you should see Y. | OS code (hook, `SendInput`, overlay), which automated tests can't drive. |

---

## Before you start: the big picture

### The program is a few threads joined by one-way channels

```
 [hook thread]        [tracker thread]       [state thread]           [mouse thread]
 Windows calls   -->  KeyEvent -> Bind  -->  Transparent/Mouse  --+-> MouseCmd -> SendInput
 our callback         (what was typed)       (what it means)      |
   KeyEvent                                                       +-> [HUD thread]
                                                                      HudCmd -> overlay
```

- Each arrow is a **channel**: a queue with a sending end and a receiving end.
- Each thread **owns** its own data and only *sends messages*; nobody shares variables. In Rust this is the easy, safe way to use threads ([CONCEPTS: channels](CONCEPTS.md#channels)).
- Each consumer has its own message type (`MouseCmd`, `HudCmd`), so it only sees what concerns it.

### Two crates, two kinds of verification

| Crate | Contains | Verified by |
|---|---|---|
| `keynav-core` | Keys, binds, tracker, states, config, zone math, message types, traits. **No Windows code, no `unsafe`.** | Automated tests (`cargo test -p keynav-core`). |
| `keynav-windows` | The OS edge: hook, `SendInput`, overlay window, plus `main`, which wires everything together. | Smoke checklists (manual), kept thin. |

The core can't even *see* the `windows` crate, because it isn't in its `Cargo.toml`. That's how "no OS code in the core" is enforced by the compiler instead of by discipline.

### Glossary

| Term | Meaning |
|---|---|
| **Swallowing** | Windows calls our hook for every key *before* any app sees it. Returning "pass" lets the key through. Returning "block" makes it vanish: the key is **swallowed**. Mouse mode swallows keys so `j` scrolls instead of typing "j". |
| **Hard problems** | The list in [CLAUDE.md §4](CLAUDE.md), "Hard problems the diagram doesn't solve yet". Numbered references like "hard problem 2" point there. |
| **Orphan event** | A key-up whose key-down was swallowed (or the reverse). Apps then think a key is stuck or was never pressed. |
| **Injected event** | An input event produced by a program (`SendInput`) rather than a real keyboard. Windows flags them, so we can ignore our own. |
| **Unsafe delta** | A small change to existing `unsafe` OS code (as opposed to writing new unsafe code). |
| **`KeyEvent`** | A message from the hook: `Down(key)` / `Up(key)`. |
| **`MouseCmd`** | A message enum to the mouse thread, e.g. `Click(Button)`, `Move { dx, dy }`, `Scroll(i32)`. |
| **`HudCmd`** | A message enum to the HUD thread, e.g. `ShowMode(Mode)`, `ShowGrid(Rect)`. |
| **`Transition`** | What a state returns after handling a bind: `Stay` or `SwitchTo(Mode)`. The main loop applies it. This replaces Python's recursive mode switch. |
| **VK code** | *Virtual-key code*: Windows' number for the *meaning* of a key (`0x51` = Q). Depends on the keyboard layout. |
| **Scan code** | The number for the *physical position* of a key. The same on every layout. |
| **`Arc`** | Shared, read-only ownership of data across threads, with a counter of owners ([CONCEPTS](CONCEPTS.md#arc-mutex-atomics)). |

---

## Progress

- [x] **Layer 0**: Setup & hygiene
- [ ] **Layer 1**: Walking skeleton (every box exists, prints)
- [ ] **Layer 2**: States & mode switching (swallowing, mode square)
- [ ] **Layer 3**: Binds, BindTracker, Config
- [ ] **Layer 4**: Mouse & Transparent states for real
- [ ] **Layer 5**: HUD grid
- [ ] **Layer 6**: Beyond parity

What each layer lets you *see*:

| After layer | You can... |
|---|---|
| 0 | Build and test an empty workspace. |
| 1 | Press any key anywhere and watch it travel through every thread in the console. |
| 2 | Press `alt+c`: a square turns green and the keyboard stops typing; actions are printed. |
| 3 | Edit a config file and see binds change; chords are recognised correctly. |
| 4 | Click, scroll, move and drill into zones with the keyboard. **Parity with Python.** |
| 5 | See the grid overlay while drilling. |

---

## Layer 0: Setup & hygiene  *(expanded, current layer)*

### 0.1 Toolchain ✅ *done 2026-12-15*
- **Result:** Rust stable (`x86_64-pc-windows-msvc`) via rustup; MSVC v143 build tools + Windows SDK 10.0.26100 added to VS Community 2022 as individual components (not the full workload); `cargo run` printed `Hello, world!`.
- **Goal:** `cargo` works on this machine.
- **Do:**
  1. `winget install Rustlang.Rustup`
  2. Visual Studio Build Tools with the **"Desktop development with C++"** workload. The Visual Studio Installer is already present: open it and check whether the workload is installed. Rust's Windows target needs Microsoft's linker.
  3. `rustup default stable`, then `rustc --version` and `cargo --version`.
  4. In your editor, install **rust-analyzer** (inline types and errors help a lot while learning).
  5. In a scratch folder, run `cargo new hello && cd hello && cargo run`.
- **Concepts:** [Cargo basics](CONCEPTS.md#cargo-crates-modules).
- **Done when:** `cargo run` prints `Hello, world!`.

### 0.2 Repo hygiene ✅ *done 2026-12-15*
- **Goal:** the repo only tracks source files.
- **Why:** git should track what a human writes, not what a tool regenerates. Generated files bloat the history forever, cause noisy diffs and merge conflicts, and go stale.
- **Key ideas:**
  - `.gitignore` only affects **untracked** files. A file git already tracks stays tracked even if a pattern matches it, so ignoring is two moves: add the pattern, *and* untrack what's already in.
  - `git rm --cached <path>` = stop tracking, **keep the file on disk**. `git rm <path>` (no `--cached`) = stop tracking **and delete** it.
  - Pattern syntax: `name/` matches a folder anywhere in the tree; `*.pyc` matches by extension; a leading `/` anchors to the repo root.
  - Nothing is lost: removed files stay in git history (`git log -- <path>`).
- **Do (Claude prepares, you approve the commit):**
  1. **Inspect first:** `git ls-files | Select-String '__pycache__|\.pyc$|KeyNavVenv|\.dist/'` lists what generated files are tracked now. Predict the result before running it.
  2. **`.gitignore`**: current content is `KeyNavVenv` and `ExecutablesCreationGuideForMyFutureSelf`. Add `target/`, `__pycache__/`, `*.pyc`, `*.dist/` (and make `KeyNavVenv` → `KeyNavVenv/`).
  3. **Untrack caches:** `git rm -r --cached` on each tracked `__pycache__` folder. They stay on disk.
  4. **Keep the old build, renamed:** `KeyNav.windows.dist/` → `python_windows_dist/` (decided 2026-12-15). The new name no longer matches `*.dist/`, so it stays tracked as a working fallback until the Rust version reaches parity; it is deleted in Layer 6, when the Rust `.exe` ships as a GitHub Release asset. *(Superseded 2026-12-16: all Python, build included, was removed from branch `rust-windows` and preserved at tag `v1-python`; see CLAUDE.md §1.)*
  5. **Stage the rest:** the diagram move (`linux-wayland/` → `windows/Documentation/`; git detects it as a rename once both sides are staged), `CLAUDE.md`, `PLAN.md`, `CONCEPTS.md`.
  6. **Review before committing:** `git status` and `git diff --cached --stat`. Check nothing unexpected is staged.
  7. **Commit** (one commit, e.g. `chore: repo hygiene before Rust rewrite`).
- **Done when:** `git status` is clean, step 1 returns nothing, and `git ls-files` shows only source, docs and config.

### 0.3 Workspace ✅ *done 2026-12-19*
- **Result:** root virtual manifest + `crates/keynav-core` (lib, `version()` + test) + `crates/keynav-windows` (bin) printing `KeyNav core v0.1.0`; test, fmt and clippy clean. Gotcha met: `cargo new` run while the root `Cargo.toml` was still empty created a nested `.git` in `keynav-core`, which blocked `git add`; it was removed.
- **Goal:** the two-crate skeleton compiles, runs one test, and the binary calls into the library.
- **Concepts:** [crates, modules, workspace](CONCEPTS.md#cargo-crates-modules), [tests](CONCEPTS.md#tests).

#### Brief
- **Why two crates:** `keynav-core` (a **library**: `src/lib.rs`, no `main`) holds all logic; `keynav-windows` (a **binary**: `src/main.rs`, produces `keynav-windows.exe`) holds the OS edge. Core's `Cargo.toml` never lists `windows`, so OS code in core *cannot compile*. A rule enforced by the compiler, not by discipline.
- **Workspace** = one root `Cargo.toml` with no code of its own, just `[workspace] members = [...]`. All members share one `target/` and one `Cargo.lock`. Python analogy: a monorepo whose packages are installed in one venv with `pip install -e`.
- **Layout:** the workspace root is the **repo root** (`C:\KeyNav\Cargo.toml`), and crates live in `crates/`. `members = ["crates/*"]` is a glob: any crate folder added under `crates/` joins the workspace automatically (e.g. a future `crates/keynav-wayland`). All `cargo` commands run from `C:\KeyNav`.
- **Path dependency:** in `crates/keynav-windows/Cargo.toml`, `keynav-core = { path = "../keynav-core" }` (the two crates are siblings inside `crates/`). Then `main.rs` writes `keynav_core::version()`. Note the **dash → underscore**: crate *names* may contain `-`, but Rust *identifiers* can't, so Cargo converts it.
- **`pub`:** items are private to their module by default. Without `pub`, `main.rs` can't see `version()` (Python has no real privacy; `_name` is only a convention).
- **`&'static str`:** a borrowed string that lives for the whole program. String literals (`"0.1.0"`) are baked into the `.exe`, so they're `'static`. You'll meet lifetimes properly later; here it just means "a literal".
- **`env!("CARGO_PKG_VERSION")`:** a macro that, at *compile time*, pastes in the `version` field of the crate's `Cargo.toml` as a literal. No runtime file reading.
- **Unit tests:** a `#[cfg(test)] mod tests { use super::*; #[test] fn name() { ... } }` block at the bottom of the file. `#[cfg(test)]` = "only compile this when testing", so tests add nothing to the release `.exe`. `use super::*` imports everything from the parent module (the file), including private items. `assert!(cond)` panics if `cond` is false, and a panic = a failed test. Python analogy: `pytest` functions living in the same file as the code.

#### Substeps
All commands run from `C:\KeyNav` (the repo root), on branch `rust-windows`.

1. **Create the workspace root.** No cargo command makes a bare workspace, so create the file and paste the root `Cargo.toml` from the contract below:
   ```powershell
   New-Item Cargo.toml        # empty file; then open it in the editor
   ```
2. **Create the two crates.** The `crates/` folder is created for you:
   ```powershell
   cargo new --lib crates/keynav-core     # library: src/lib.rs
   cargo new crates/keynav-windows        # binary:  src/main.rs
   ```
   Because of the `crates/*` glob both are members already. Open the root `Cargo.toml` and check cargo did not change it. *(Predict: does `cargo new` print a note about the workspace?)*
3. **Replace the sample library code.** In `crates/keynav-core/src/lib.rs`, delete the generated `add` function and its test, and paste the `lib.rs` contract. Then:
   ```powershell
   cargo check                # type-checks everything; todo!() compiles fine
   ```
4. **Make the binary depend on the library.**
   ```powershell
   cargo add --package keynav-windows --path crates/keynav-core
   ```
   `--package` = which crate gets the dependency; `--path` = a local crate instead of one from crates.io. Open `crates/keynav-windows/Cargo.toml` and find the line it added under `[dependencies]`. Then paste the `main.rs` contract.
5. **Fill the `todo!()` bodies**, predicting each result before running:
   ```powershell
   cargo test                 # runs core_is_reachable (fails while the todo!() remain)
   cargo run -p keynav-windows
   ```
6. **Clean up and commit when everything under *Done when* holds:**
   ```powershell
   cargo fmt                  # formats the code (cargo fmt --check only reports)
   cargo clippy               # lints; fix anything it reports
   git status                 # expect Cargo.toml, Cargo.lock, crates/; no target/
   git add Cargo.toml Cargo.lock crates
   git commit -m "feat: cargo workspace skeleton"
   git push
   ```

#### Contract
```toml
# C:\KeyNav\Cargo.toml  (repo root: no [package], only the workspace)
[workspace]
members = ["crates/*"]
resolver = "3"          # dependency-resolver version that goes with edition 2024
```
```rust
// crates/keynav-core/src/lib.rs
//! KeyNav core: pure logic, no OS code.   (`//!` = doc comment for the whole crate)

/// The crate version, as written in keynav-core/Cargo.toml.   (`///` = doc comment for the next item)
pub fn version() -> &'static str {
    todo!()   // hint: env!(...)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_is_reachable() {
        todo!()   // ✍ you write: assert that version() is not empty
    }
}
```
```rust
// crates/keynav-windows/src/main.rs
fn main() {
    todo!()   // print "KeyNav core v<version>" using keynav_core::version()
}
```

#### Predict before running
- `cargo test` **before** filling anything: does it compile? Does the test pass? (`todo!()` type-checks as any type, so it compiles, then panics at runtime.)
- `cargo run` from the repo root with no `-p`: what happens when a workspace has exactly one binary?
- What changes on disk after the first build? (Where do `target/` and `Cargo.lock` appear: in each crate or once at the root?)

| Test | What it checks | Strategy |
|---|---|---|
| ✍ `core_is_reachable` | `version()` returns a non-empty string. | Unit: your first `#[test]` + `assert!`. |

- **Done when:**
  - `cargo test` from the repo root runs `core_is_reachable` and it passes.
  - `cargo run -p keynav-windows` prints `KeyNav core v0.1.0`.
  - `cargo fmt --check` and `cargo clippy` report nothing.
  - `git status` shows no `target/` (already ignored by 0.2), and `Cargo.lock` *is* listed (applications commit it).

---

## Layer 1: Walking skeleton  *(outline)*

**Goal:** press a key anywhere in Windows and watch it travel hook → tracker → state → HUD, each thread printing what it receives. No logic yet, but every box of the architecture exists and the channels are real.

- **1.1 Domain types (core).** `Key` (a newtype around a VK code for now), `KeyEvent { Down(Key), Up(Key) }`, `HudCmd`. Concepts: struct, enum, match, derive, ownership.
- **1.2 The keyboard hook (windows, Claude writes it).** A dedicated thread installs a low-level keyboard hook and runs a Windows message loop. The callback can't capture variables, so it sends `KeyEvent`s through a `static OnceLock<Sender<KeyEvent>>`. It never swallows yet. Claude explains it line by line; **you then modify it** (e.g. skip events flagged as injected). Concepts: `unsafe`/FFI, `static`, `extern "system" fn`, `windows` crate features.
- **1.3 Placeholder tracker and state threads (core logic, spawned from windows).** Receive, print, forward. Concepts: `thread::spawn`, `move` closures, `while let Ok(..) = rx.recv()`, shutdown when a channel closes.
- **1.4 Console HUD.** A thread that receives `HudCmd` and prints it. Concepts: one message enum per consumer.
- **1.5 Wiring + clean exit in `main`.** Create the channels, spawn the threads, exit on a fixed chord (decided in the step). Discussion: who owns which `Sender`/`Receiver`, and why a thread ends when every `Sender` is dropped.

Likely ✍ test: a function that runs on a channel, tested by sending into it and asserting on what comes out (no OS involved). Smoke checklist: type in Notepad, see each key printed by every stage, see typing still works.

---

## Layer 2: States & mode switching  *(outline)*

**Goal:** `alt+c` toggles Transparent ↔ Mouse. In Mouse mode the keyboard stops typing, a coloured square shows the mode, and the actions that *would* run are printed.

- **2.1 State machine (core).** `Mode`, `handle(&mut self, input) -> Transition`; the main loop applies the transition (one flat loop, Python defect 1). `alt+c` is hardcoded. Discussion: **`enum` vs `Box<dyn State>`**, decided here.
- **2.2 Swallowing (windows, unsafe delta).**
  - The hook reads an `AtomicBool` ("Mouse mode?") and blocks the key when it's on. The decision must be instant inside the callback, so no channel round-trip (hard problem 1).
  - It remembers which key-downs it swallowed and swallows their key-ups too, so no orphan events (hard problem 2).
  - It ignores injected events so our own clicks don't loop back (hard problem 3).
  - `alt+c` itself must work in both modes.
- **2.3 Mouse output behind a trait (core + windows).** The Mouse state sends `MouseCmd`s; a `MouseOutput` trait is implemented by a printing adapter for now. Concepts: traits, `dyn`, `Box<dyn Trait + Send>`, test fakes.
- **2.4 HUD v2: mode square.** Discuss and decide the HUD technology (raw Win32 layered window vs `winit` + `softbuffer`). Show a small square, grey for Transparent and green for Mouse: always-on-top, click-through, never takes focus. Claude writes the first window code.

Likely ✍ test: a trait fake. A `RecordingMouse` checks that the state sent `Click(Left)` for the click bind.

---

## Layer 3: Binds, BindTracker, Config  *(outline)*

**Goal:** binds come from a config file, and the tracker identifies what was typed correctly (Python defects 6, 7, 10).

- **3.1 Key identity + `Bind`.**
  - Decide what a key *is*: a VK code (layout meaning), a scan code (physical position, so `qwe/asd/zxc` keeps its shape on any layout), or a mix. The decision includes the AltGr rule (hard problems 6-7).
  - `Bind { mods: ModSet, key: Key }` is compared structurally, so `ctrl+shift+x` == `shift+ctrl+x`.
  - Parse `"shift+k"` into `Result<Bind, ParseError>`.
  - Concepts: `String`/`&str`, `Result`, `?`, error enums, `HashSet`, `Hash`/`Eq`.
- **3.2 Real `BindTracker`.**
  - A set of held keys.
  - OS key repeat counts as "still held" (hard problem 5).
  - It emits *down-edge* events, so one-shot actions fire once per press.
  - It recognises chords and keeps press order for future chains.
- **3.3 Config.**
  - Discussion: keep `.ini` vs TOML (+ `serde`).
  - `enum Action`, `Config` loaded **once** at startup, and errors that name the bad line.
  - `HashMap<Bind, Action>`.
- **3.4 The state machine uses `Config`.** It's shared read-only between threads with `Arc<Config>`; the hardcoded binds go away. Concepts: borrowing across structs, `Arc`.

Likely ✍ test: table-driven. A dozen `("shift+k", Ok(..))` / `("shift+", Err(..))` rows in one test.

---

## Layer 4: Mouse & Transparent states for real  *(outline)*

**Goal: parity with the Python version** (except the grid drawing).

- **4.1 `SendInput` adapter.** It handles clicks, press-and-hold (drag), move and scroll, and tags its events so the hook ignores them. Claude writes the first function, you write the others following the same pattern.
- **4.2 Tick + speed levels.**
  - The state thread wakes on a key event *or* every tick (`recv_timeout`). This replaces Python's polling, which lost taps.
  - **There is no time-based acceleration.** Each tick, a held movement key produces one step of `base_step × speed_level`.
  - The user changes speed level with keys *during* the movement. Which keys, how many levels, and whether a level stays set or only lasts while a key is held are decided in the step.
  - Diagonals are normalised. All the math is pure, tested functions.
- **4.3 Zone drill-down, with "previous zone".**
  - Design discussion first. Starting proposal: a **history stack** of zones (`Vec<Rect>`). Picking a cell pushes the sub-zone, "previous zone" pops it, and `r` clears the stack back to the full screen.
  - Alternative to compare: store only the path of chosen `Cell { row, col }` values and recompute the rectangle from it.
  - Also covers a depth/size floor (no sub-pixel zones) and monitor geometry queried from Windows (Python defect 13).
- **4.4 Safety.** Release-all and drag toggles; force-release held buttons on mode switch; behaviour when a modifier is held during a switch.

Likely ✍ test: the zone history (push, push, pop, check the rectangle; reset, check the full screen).

---

## Layer 5: HUD grid  *(outline)*

- **5.1** Draw the 3×3 lines of the current zone (and 9×9 if kept) when a zone action runs, animated on the HUD thread without ever blocking input (Python defect 4). Must handle multiple monitors and DPI scaling.
- **5.2** *(optional)* Pick the line colour from the screen brightness under the zone.

---

## Layer 6: Beyond parity  *(sketch)*

Sequences and chains (`g g`, a menu-like `a → b`), a Config state + Config UI, a Vim-type state, a tray icon, autostart, and a **single-`.exe` release published as a GitHub Release** (replacing the old Nuitka build). Possibly reuse `keynav-core` in a Wayland port (see CLAUDE.md §7, *Wayland port*).

**At the first stable version (merge `rust-windows` → `master`):** `master` becomes Rust-only (the merge deletes the Python folders there); the README gains a line pointing to tag `v1-python` for the Python prototype; remove the reference worktree with `git worktree remove ..\keynav-python`.
