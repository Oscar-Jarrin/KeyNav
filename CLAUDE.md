# KeyNav

Keyboard-only mouse control. Press a key, the cursor moves / clicks / scrolls. "Keyboard Navigation".
Author: Oscar Blanco. Status: **Python/Windows prototype works; being rewritten in Rust (Windows first).**

---

## 0. How to work in this repo (read first)

The owner **knows Python and OOP/SOLID well, but is new to Rust.** So:

- **Teach while building.** First time a Rust concept appears in code, explain it in 1-3 lines and point to the matching section of §3. Relate it to the Python equivalent when one exists.
- **Small steps.** One concept or module per step, compiling and tested before moving on. Never dump a 500-line module.
- **Plain Rust over clever Rust.** Prefer `for` loops, `match`, explicit types over long iterator chains, macros, or lifetime gymnastics. Introduce advanced features only when they solve a real problem here, and say why.
- **`unsafe` is quarantined** in the Windows adapter module only, each block with a `// SAFETY:` comment saying what makes it valid.
- **Don't invent requirements** for areas marked TBD (§7). Ask / propose in planning.
- **Check docs before using a crate API** (docs.rs). The `windows` crate in particular changes signatures between versions; don't write them from memory.
- **The Python code is the reference spec, not a template.** Port behaviour (§5), not structure or typos (`ScreenZonesMaganer`, `Middel`). It lives at tag `v1-python`, read through the worktree `C:\keynav-python` (§1); it is frozen there, never edited.
- Windows host, PowerShell/Git Bash. Commit only when asked.

### Step-by-step development method

The owner writes the Rust; Claude teaches, sets the contract, and reviews. Work advances in **steps** (the step list in §7 is provisional and will be reordered). Every step follows this loop:

1. **Brief (Claude).** Goal of the step + the concepts needed: syntax, semantics, Python analogue, and any related ideas. One page max, core idea first, then the details.
2. **Contract (Claude).** A skeleton with the types and function signatures, bodies set to `todo!()`, and **tests that define "done"**. The owner never has to guess what correct means.
3. **Attempt (owner).** The owner fills in the bodies and runs `cargo check` / `cargo test`. Read the compiler errors first (they often contain the fix) before asking for help. Before each compile, predict whether it will pass; a wrong prediction exposes a gap in the mental model.
4. **Review (Claude).** When the owner shares code or an error, answer with **escalating hints**: (a) what the error/problem means, (b) a nudge toward the fix, (c) the full fix only if still stuck. Once it passes, show the more idiomatic version and explain why (use `clippy` output as material). Never silently rewrite the owner's code.
5. **Recap (Claude).** 3 lines on what the step taught, so concepts don't stay vague.

Rules that go with the loop:
- **Don't implement a step's bodies for the owner** unless asked. Writing the contract and tests is Claude's job; making them pass is the owner's.
- **Exception: OS-edge `unsafe` code** (keyboard hook, `SendInput`, overlay window) is too steep for a first Rust project. Claude writes the first version and explains it line by line; the owner then reads it, makes a small modification to prove understanding, and writes the next similar piece themselves.
- Steps stay small enough to finish in one sitting, ending with tests green (`cargo test`), `cargo fmt`, and `cargo clippy` clean.
- Optional parallel learning: `rustlings` or the matching chapters of *The Rust Programming Language* book. Never a blocker.

---

## 1. Repo layout today

**Branch `rust-windows` (this one): Rust only.**
```
Cargo.toml              workspace root (created in PLAN step 0.3): members = ["crates/*"]
crates/keynav-core/     library: all logic, no OS code
crates/keynav-windows/  binary: Windows edge + main
docs/keynav_diagram.png the target architecture (§4)
CLAUDE.md PLAN.md CONCEPTS.md
```

**The Python prototype** is not on this branch. It is preserved at tag **`v1-python`** (= last `master` commit, `3d9f203`, pushed to GitHub) and checked out read-only in a **worktree at `C:\keynav-python`** (detached HEAD: never commit there). Paths in this file written as `py:` are relative to `C:\keynav-python\windows\src\`:
```
C:\keynav-python\
  windows\src\            Python prototype (the reference behaviour)
    keynav.py               entry point: builds KeyNav, which loops forever
    StatesAndContext\       KeyNav (context), MouseState, TransparentState   -> State pattern
    InputProcessing\        InputTracker (pynput listener), KeysToStrParser  -> "alt+shift+k" strings
    hardwareSimulators\     MouseManager (clicks/move/scroll), ScreenZonesManager (3x3 drill-down math)
    graphics\               GUI + DivisorLinesDrawer (PyQt5 click-through grid overlay)
    configFiles\config_file.ini   key -> action name
  windows\Documentation\  README.pdf (user manual)
  python_windows_dist\    old Nuitka build (runnable fallback)
```
Python is `3.12`; deps: pynput, mouse, PyQt5, pillow, numpy. Remove the worktree after parity: `git worktree remove ..\keynav-python`.

**Branches:** Rust work happens on `rust-windows`; `master` keeps the working Python version. Merge `rust-windows` into `master` at the first stable Rust version (parity, end of Layer 4); `master` then becomes Rust-only and the README points to tag `v1-python` for the prototype.

**Toolchain status:** installed (2026-12-15). Rust stable `x86_64-pc-windows-msvc` via rustup (`winget install Rustlang.Rustup`, which runs silently and skips the MSVC prompt). The MS linker + Windows SDK come from VS Community 2022 as two individual components (`Microsoft.VisualStudio.Component.VC.Tools.x86.x64`, `...Windows11SDK.26100`), not the full C++ workload.

---

## 2. What KeyNav does (domain concepts)

| Term | Meaning |
|---|---|
| **Mode / State** | What the program currently does with keys. Now: **Transparent** (default: keyboard works normally, only the toggle chord is watched) and **Mouse** (keyboard is *swallowed*; only bound keys act). Planned: Config, Vim-type. Grid is a sub-state of Mouse. |
| **Bind** | A key combination mapped to an action by the config. |
| **Chord / chain** | Keys held *at the same time* (`shift+k`). Reads like walking a menu: press A, keep it, press B. |
| **Sequence** | Keys pressed *and released* in order (`g` then `g`). Idea: a fixed-size stack; repeating the last key pops, `Esc` clears. |
| **Action** | Named effect from config (`leftClick`, `scrollDown`, `alternateMode`...). |
| **Zone drill-down** | Screen split 3x3; pick a cell, cursor jumps to its centre and that cell becomes the new "screen", split 3x3 again... `r` resets. |

The bind tracker only *identifies* the shape of what was typed (chord vs sequence). The **state** decides whether it means anything.

---

## 3. Rust concept map

A reference map, not a tutorial. Each concept gets its full explanation in the step brief where it first appears (§0). Ordered so every concept depends only on earlier ones. Three concepts are expanded because they are easy to misunderstand: **crates/modules/Cargo**, **traits and `dyn`**, **closures**.

### Foundations: the memory model

| Concept | In one line | Where it bites KeyNav |
|---|---|---|
| **Ownership** | Every value has one owner and is freed when the owner leaves scope. Assigning/passing *moves* it (old name unusable). Small plain types (`i32`, `bool`, `char`) are `Copy`; `.clone()` copies explicitly. | A `KeyEvent` sent through a channel is moved to the receiver; the sender can't touch it again. That's what makes threads safe. |
| **Borrowing** | `&T` = any number of readers, **or** `&mut T` = exactly one writer, never both. Checked at compile time; source of most early errors and of Rust's freedom from data races. | Python states keep a back-reference to the context and call it. In Rust states **return** a `Transition` instead (§4). |
| **Lifetimes** | Annotations (`'a`) saying how long a reference stays valid. Mostly inferred. | If the compiler asks for one, first try owning the data (`String`, `Vec`, `.clone()`). Fine at this project's data sizes. |

```rust
let a = String::from("alt+c");
let b = a;            // ownership moves to b
// println!("{a}");   // compile error: `a` was moved
fn describe(bind: &Bind) -> String { /* read-only */ }
fn reset(tracker: &mut BindTracker) { /* may modify */ }
```

### Modelling data

| Concept | In one line | Where it bites KeyNav |
|---|---|---|
| **`struct` + `impl`** | Fields in `struct`, methods in `impl`. `&self` reads, `&mut self` modifies, `self` consumes. No inheritance; reuse via traits and composition. | `BindTracker`, `ZoneGrid`, `Config`. |
| **`enum` + `match`** | Variants can carry data; `match` must cover all of them or it won't compile. | Keys, actions, states and bus messages. Python's `strToFunctionMap` becomes `enum Action` + one `match`. |
| **`Option` / `Result` / `?`** | No `null`, no exceptions: `Some/None`, `Ok/Err`. `?` = "if Err, return it now". `unwrap()` = "crash if not Ok/Some" (tests and startup only). | Config loading, bind parsing; the hook and main loop must never panic. |
| **`String` vs `&str`** | `String` owned and growable; `&str` borrowed view. Params take `&str`, fields store `String`. | Bind strings like `"shift+k"`. |
| **`Vec` / `HashMap` / `HashSet`** | list / dict / set. | `HashSet<Key>` replaces `keysPressed`; `HashMap<Bind, Action>` replaces the `.ini` lookups. |

```rust
enum KeyEvent { Down(Key), Up(Key) }
match ev {
    KeyEvent::Down(k) => tracker.press(k),
    KeyEvent::Up(k)   => tracker.release(k),   // forget a variant → compile error
}
fn load(path: &Path) -> Result<Config, ConfigError> {
    let text = std::fs::read_to_string(path)?;
    parse(&text)
}
```

### Abstraction

#### Crates, modules, Cargo

Hierarchy, big to small: **package** (a folder with `Cargo.toml`) → **crate(s)** → **modules** → items (structs, fns...).

- **Crate** = the unit of compilation *and* of dependency. Two kinds: a **binary** crate (`src/main.rs`, has `fn main`, produces the `.exe`) and a **library** crate (`src/lib.rs`, no `main`, exposes `pub` items to other crates). A package has at most one library plus any number of binaries.
- **Module** = a namespace *inside* a crate. Declare it with `mod zones;` in `lib.rs`/`main.rs` and put the code in `zones.rs`. Items are **private to their module** by default; `pub` exports them, `pub(crate)` exports within the crate only. `use crate::zones::ZoneGrid;` brings a name into scope. (Python: a module is a file you `import`; in Rust the *parent must declare* `mod x;` for the file to exist at all.)
- **`Cargo.toml`** lists dependencies (`serde = "1"`). `Cargo.lock` pins exact versions; commit it for applications. **Features** switch on optional parts of a crate: the `windows` crate exposes each API area behind a feature (e.g. `Win32_UI_WindowsAndMessaging`), so you list exactly what you use.
- **Workspace** = several crates sharing one `target/` and one lockfile, declared in a root `Cargo.toml` (`[workspace] members = [...]`). Siblings depend on each other with `keynav-core = { path = "../keynav-core" }`.
- **Why it matters here:** the `keynav-core` / `keynav-windows` split *enforces* "no OS code in the core": `keynav-core`'s `Cargo.toml` simply doesn't list `windows`, so any use of it there fails to compile.
- **Tests:** unit tests live next to the code (`#[cfg(test)] mod tests`, can see private items); integration tests live in `tests/` and only see the `pub` API. Target one crate with `cargo test -p keynav-core`.
- Commands: `cargo check` (fast type-check), `build`, `run`, `test`, `clippy` (lints), `fmt`.

#### Traits and `dyn`

A **trait** is a named set of methods a type promises to provide (`impl MouseOutput for WinMouse`). Traits hold behaviour only (no fields) and are Rust's answer to interfaces *and* inheritance. Standard traits can be auto-implemented: `#[derive(Debug, Clone, PartialEq, Eq, Hash)]`.

There are two ways to use a trait as a type, and the choice is the real concept:

| | **Generics** (static dispatch) | **`dyn Trait`** (dynamic dispatch) |
|---|---|---|
| Syntax | `fn run<M: MouseOutput>(m: &mut M)` | `fn run(m: &mut dyn MouseOutput)`, `Box<dyn MouseOutput>` |
| Resolved | At compile time: the compiler generates one copy of `run` per concrete type (*monomorphization*) | At runtime through a **vtable** (a table of method pointers), like Python/Java interface calls |
| Cost | Zero call overhead; bigger binary | A pointer hop per call (negligible for us) |
| Can you mix types in one `Vec`? | No (one concrete `M`) | Yes: `Vec<Box<dyn State>>` |
| Downside | The `<M>` type parameter spreads to everything that holds it | Trait must be *dyn-compatible* (no methods returning `Self`, no generic methods) |

- **Why `Box`:** a `dyn Trait` value has no size known at compile time, so it can't sit directly in a local or field. It lives behind a pointer: `&dyn T`, `Box<dyn T>` (owned, heap) or `Arc<dyn T>` (shared). A trait object is a *fat pointer*: (data pointer, vtable pointer).
- **Threads:** to move a trait object to another thread, require it: `Box<dyn MouseOutput + Send>`.
- **`enum` vs `dyn`:** use an **enum** when you know every variant (closed set, exhaustive `match`); use **`dyn`** when implementations are chosen elsewhere or may be added (open set).
- **KeyNav rule of thumb:** use `dyn` at the *architecture seams*: `InputSource`, `MouseOutput`, `Hud`, and possibly `State`. They are chosen once at startup, called at low frequency, and `dyn` keeps the core free of type parameters and lets test fakes swap in. Use enums/generics for closed sets and hot inner loops.

```rust
trait MouseOutput { fn click(&mut self, b: Button); fn move_by(&mut self, dx: i32, dy: i32); }
struct WinMouse;                 // real: SendInput
struct FakeMouse(Vec<String>);   // test double: records calls
let mut out: Box<dyn MouseOutput + Send> = Box::new(WinMouse);   // swap in FakeMouse for tests
```

#### Closures

A **closure** is an anonymous function that can **capture variables from the scope around it**: `|a, b| a + b`, `|| println!("hi")`.

- **Capture mode is inferred from what the body does**, and it maps to three traits: `Fn` (only reads captured values), `FnMut` (modifies them), `FnOnce` (consumes them; can run once). Accept closures with generics (`F: Fn(i32) -> i32`) or `Box<dyn Fn(i32) -> i32>`.
- **`move`** forces capture *by value*: ownership of the captured variables transfers into the closure. Required for `thread::spawn`, because the new thread may outlive the current scope.
- **vs Python:** Python closures capture the *variable* (late binding; mutating needs `nonlocal`). Rust captures with explicit ownership/borrowing and the borrow checker verifies it, so a closure holding `&mut` blocks other use of that variable while it lives.
- **Closure vs function pointer:** a plain `fn`, or a closure that captures nothing, can be passed as a bare function pointer. A capturing closure cannot. The Windows hook callback must be a bare `extern "system" fn`, which is exactly why KeyNav needs a global `static` to pass data in (see Concurrency).
- **Everywhere in practice:** iterators (`.filter(|k| k.is_modifier())`), `Option::map`, `thread::spawn`. An action table like `HashMap<Action, Box<dyn FnMut()>>` is possible, but `enum Action` + `match` is simpler and is the default here.

```rust
let mut presses = 0;
let mut on_press = || presses += 1;     // captures `presses` by &mut
on_press();
on_press();
println!("{presses}");                  // 2: the closure is no longer used, so its borrow ended

let tx2 = tx.clone();
std::thread::spawn(move || { tx2.send(KeyEvent::Down(k)).unwrap(); });   // tx2 moved into the thread
```

### Concurrency and the OS

| Concept | In one line | Where it bites KeyNav |
|---|---|---|
| **Threads** | `std::thread::spawn(move \|\| ...)` runs a closure on a new thread. | Hook thread, tick/state thread, HUD. |
| **Channels** | `mpsc::channel()` → cloneable `Sender`, single `Receiver`. Share by *sending*, not sharing. `rx.recv_timeout(d)` = wake on event or after `d`. | Replaces the Qt signals of the diagram; `recv_timeout` replaces the 30 ms polling loop (the tick). |
| **`Arc` / `Mutex` / `AtomicBool`** | `Arc` = shared ownership across threads; `Mutex` = one-at-a-time access; atomics for single flags. | The "swallow all keys" flag read inside the hook (§4, problem 1). |
| **`Send` / `Sync`** | Compiler proof a type may be moved / shared across threads. If it refuses, it's usually right. | Anything stored in a `static` or moved into a thread. |
| **`unsafe` / FFI** | Calling C/Windows APIs can't be verified by the compiler, so it needs `unsafe { }` = "I vouch for this". Keep blocks tiny, wrapped in safe functions, each with `// SAFETY:`. | Hook and `SendInput` via the official `windows` crate. The hook callback can't capture, so data enters through `static EVENT_TX: OnceLock<Sender<RawKey>>`. |

```rust
let (tx, rx) = std::sync::mpsc::channel::<KeyEvent>();
while let Ok(ev) = rx.recv() { /* handle */ }
```

### How it composes (the abstract view)

> Raw key events flow **one way** through a pipeline of owned values and channels; a state machine decides; commands flow out to adapters behind traits.

- **State pattern** → `enum` of states (or `Box<dyn State>`); `handle(&mut self, bind) -> Transition`. The machine owns the states; states never own the machine.
- **Event bus** (Qt signals in the diagram) → channels. One message `enum` per domain (`MouseCmd`, `HudCmd`...). Each consumer owns a `Receiver` and only sees its own message type: interface segregation for free.
- **Ports & adapters** → traits in `keynav-core`, OS implementations in `keynav-windows`. The same core can later power the Wayland port.

---

## 4. Target architecture (from `docs/keynav_diagram.png`)

```
InputListener -> BindTracker -> KeynavState -> Events Bus -> HUD
 (OS keys)       (chord/seq)    (state machine)  (typed       HW Simulator (mouse)
                                 |- Transparent   signals)    Config UI
                                 |- Mouse (+Grid)
                                 |- Vim-type
                                 '- Config
                     Config file -> feeds every state and the Config UI
```

| Module | Responsibility | Rust shape (proposed) |
|---|---|---|
| **InputListener** | Capture press / held / release from the OS; forward to the tracker. OS-specific. | `trait InputSource`; Windows impl = low-level keyboard hook thread → `Sender<KeyEvent>` |
| **BindTracker** | Maintain the bind in progress; emit every change; classify chord vs sequence; never judge validity. | Plain struct, pure logic, unit-tested |
| **KeynavState** | State machine. Receives binds, consults config, accepts/rejects, emits signals via the state-specific bus interface. Owns state switching. | `enum State`/`dyn State` returning `Transition` |
| **Config** | Load actions, build binds; answers `contains(bind)` and `effect(bind)`. | `struct Config` + `serde`; read **once**, shared by reference |
| **Events Bus** | Holds all signals states can emit; consumers subscribe. Separate interface per state (Mouse/Vim/Transparent/Configuration) *and* per consumer (HUD/Hardware/ConfigUI). | One message enum + channel per consumer |
| **HUD** | Draw overlay (grid lines, mode indicator). | `trait Hud`; Windows impl = layered click-through window |
| **HW Simulator** | Execute click/move/scroll. | `trait MouseOutput`; Windows impl = `SendInput` |
| **Config UI** | Edit binds. Later. | TBD |

Proposed crate split (so a second OS port reuses the core): `keynav-core` (binds, states, config, zones, message types, traits; **no OS code, no `unsafe`**) and `keynav-windows` (adapters + `main`).

### Hard problems the diagram doesn't solve yet (decide during planning)

1. **Swallow decision is synchronous.** A Windows low-level hook must return "block / pass" *inside the callback*, quickly (Windows silently drops slow hooks). A channel round-trip to the state machine is too late. Likely answer: the callback consults a cheap shared flag (`AtomicBool` for "Mouse mode → swallow all") plus a small set of intercepted chords, while the full logic runs async.
2. **Orphan events.** If a key-down was swallowed, its key-up must be too (and vice versa), or apps see stuck/phantom keys. Mode switches while modifiers are held need the same care (the Python code force-releases every modifier, a hack).
3. **Feedback loops.** Our own `SendInput` events re-enter the hook. Ignore events flagged `LLKHF_INJECTED` or tagged via `dwExtraInfo`.
4. **Continuous actions need a clock.** Accelerating cursor/scroll depends on *how long a key has been held*, not on discrete events → tick via `recv_timeout`.
5. **OS key repeat.** Holding a key produces repeated key-downs; the tracker must treat them as "still held" (set semantics), and one-shot actions (click, zone jump) must fire once per hold.
6. **Layout independence.** Config uses letters (`f`, `q`). Virtual-key code vs scan code vs character is an open choice (matters for non-QWERTY layouts).
7. **AltGr** arrives on Windows as a fake Left-Ctrl + Right-Alt. The Python parser special-cases it to `alt`; keep that behaviour deliberately.
8. **Elevated windows.** A non-admin process generally can't see or inject input for admin windows (UIPI). Document as a known limitation.
9. **Overlay details.** Must be always-on-top, click-through, never take focus, and handle DPI scaling + multiple monitors (the Python version used only the primary screen via a throwaway Tk window).

---

## 5. Behaviour to preserve (from the Python version)

Default config (`py: configFiles/config_file.ini`, `key = action`):

| Keys | Action | Keys | Action |
|---|---|---|---|
| `f` / `i` / `o` | left / middle / right click | `q w e` | zone top left / mid / right |
| `j` / `k` | scroll down / up | `a s d` | zone centre-row left / mid / right |
| `h` / `l` | scroll left / right | `z x c` | zone bottom left / mid / right |
| `shift+h/j/k/l` | move cursor left/down/up/right | `r` | reset zones + cursor to screen centre |
| `shift+f/i/o` | toggle press-and-hold (drag) | `shift+r` | release all buttons |
| `alt+c` | toggle Transparent ↔ Mouse (works in **both** modes) | | |

Numbers: tick ≈ 30 ms (really `sleep(0.03)` + work time, so not fixed). Cursor speed 2→25 px/tick, ×1.2 per tick held; scroll 0.2→10 per tick, ×1.02 per tick; diagonals normalised. **On release it coasts, it doesn't decay:** each tick it repeats 1.2× (cursor) / 1.02× (scroll) of its *last* step while a hidden speed counter drops ×0.3 to the minimum. From top cursor speed that's ~3 ticks / ~90 px of overshoot (probably meant to decay; decide when porting). One-shot actions (clicks, zone jumps) fire once and re-arm only when **all** keys are up (port as: once per key press). Grid overlay: lines of width 30 (3x3) and 15 (9x9) shrinking by 2 / 1 every 15 ms (~225 ms), then gone; colour from average screen brightness. Transparent is the **default** state.

### Python defects (do not port)

Grouped by root cause. Format: *what happens* → **Rust answer**. Paths are `py:` paths (§1), under `C:\keynav-python\windows\src\`.

**Control flow**
1. **Recursive mode switch** (`StatesAndContext/KeyNav.py:26-41`). The toggle is called from *inside* the running loop and starts a new `while` loop, so the old loop's frames stay suspended forever. That's ~4-5 stack frames per toggle, and in principle a `RecursionError` after ~200 toggles. The `running = False` / `True` pair is dead code (nothing observes it in between). → **One flat main loop; `handle()` returns a `Transition` that the loop applies.**

**Time and threads**
2. **Polling loses taps** (`KeyNav.py:20-24`). The state is sampled every 30 ms. A press+release that fits between two samples is never seen. Tick length also varies with load, so acceleration does too. → **Event-driven channel + fixed tick via `recv_timeout`.**
3. **Unsynchronised shared sets** (`InputProcessing/InputTracker.py:53-81`). pynput's thread adds and removes keys while the main thread iterates the same sets, which can raise `RuntimeError: Set changed size during iteration`. → **Won't compile in Rust without a `Mutex`; we move owned events through a channel instead (`Send`).**
4. **Overlay freezes the app** (`graphics/GUI.py:9-12`, `DivisorLinesDrawer`). `drawSeparatorLines` busy-loops `processEvents()` until the ~225 ms animation ends (100% of a core). It runs *inside* the key loop, after a full-screen screenshot + PIL/numpy brightness pass, so input is frozen meanwhile (see the TODO in `MouseState.resetCursorPosition`). → **HUD on its own thread, driven by `HudCmd` messages.**

**Input model**
5. **All-or-nothing suppression** (`InputTracker.py:34-51`). pynput's `suppress` flag is fixed when the listener is created and blocks *every* key. So each toggle stops, joins and recreates the listener, leaving a ≥50 ms blind gap. It also injects key-ups for all 11 modifiers (errors hidden by a bare `except: pass`) so the app doesn't keep an Alt it saw pressed but never sees released. → **One hook deciding per event; remember swallowed key-downs and swallow their key-ups (§4, problems 1-2).**
6. **One-shot re-arm is global** (`StatesAndContext/MouseState.py:116-122`). Click flags and `activeZones` reset only when *no* key is held. Holding `j` (scroll) and tapping `f` twice clicks once; a fast rolling `q`,`w`,`q` skips the second `q`. → **Fire on each key's down *edge* (BindTracker).**
7. **Bind identity is a string built from a set** (`InputTracker.getCurrentKeySequences`, `KeysToStrParser`).
   - Modifier order follows set iteration. pynput `Key` members hash by name, and string hashing is randomised per process, so `ctrl+shift+x` vs `shift+ctrl+x` can differ between runs. Only `alt+ctrl` is normalised.
   - Both Shifts held gives `shift+shift+k`.
   - Every held modifier attaches to every held key, and press order is lost.
   - Invisible today only because all binds use one modifier.
   → **`Bind` as a struct with a modifier set, compared structurally and parsed once from config; BindTracker keeps order for chains.**

**Logic**
8. **Scroll copy-paste bug** (`MouseState.py:192-203`). The scroll actions `discard` the opposite direction from the *cursor* set. That's a no-op in practice, because Shift separates cursor and scroll binds. Since the scroll set is never pruned, opposite scroll keys cancel to a zero vector (cursor keys instead have one win, chosen by set order). → **Unit test per action.**
9. **"Deceleration" doesn't decelerate** (`MouseState.py:156-165`, `228-237`). See the coasting note in Numbers above. → **Decide the intended curve; implement it as pure, tested math.**

**Config**
10. **Read twice, fails late, fails silently** (`MouseState.py:33-48`, `TransparentState.py:25-40`). Path logic and parsing are duplicated (with an unused `exedir`). `ConfigParser.read` silently skips a missing file, so the crash comes on the *first key press* as `KeyError: 'control_instructions'`. A misspelled action name is silently ignored. → **Load once at startup into a typed `Config` (actions become `enum Action`); return a `Result` whose error names the bad line.**

**Platform and dependencies**
11. **Two `QApplication`s** (`GUI.py:7`, `MouseState.py:17`, the latter never used). Qt expects exactly one per process; it works by luck. → **A single HUD owner.**
12. **Library sprawl, broken install.** `mouse` does clicks and `pynput` does move/scroll/keys. `keyboard` is imported in `keynav.py` and `InputTracker.py`, never used, and missing from `requirements.txt`. Tk is used only to read the screen size. `requirements.txt` lists stdlib modules (`pip install -r` fails on `tkinter`). → **The `windows` crate for every OS call.**
13. **Screen model** (`hardwareSimulators/ScreenZonesMaganer.py`).
    - Size is read once at startup through a throwaway Tk window: primary monitor only, and stale after a resolution change.
    - Zone state ignores manual cursor moves, so the next zone key jumps back.
    - `selectSubZone(x, y)` treats `x` as the *row*.
    - There is no depth limit: zones go sub-pixel after ~7 levels (the "gets stuck" in the README).
    → **`ZoneGrid` with `Cell { row, col }`, monitor geometry queried from Windows, an explicit depth/size floor.**

**Leftovers.** `DivisorLinesDrawer.windowClosed` checks a never-created `eventLoopThread`. `.pyc` files remain for deleted modules (`EventLoopThread`, `TkThreadGUI`, `tkGui`...). `MouseManager.resetMouseClicks` duplicates `resetAllClicks`. There are unused imports. `__pycache__` and the Nuitka `*.dist` folder are committed.

---

## 6. Conventions (Rust, once code exists)

- `cargo fmt` + `cargo clippy` clean before every commit. Edition 2024.
- Types `CamelCase`, functions/vars `snake_case`, constants `SCREAMING_SNAKE`; files and modules `snake_case` (unlike the Python file names).
- Core logic = pure functions/structs with unit tests (`#[cfg(test)] mod tests`); test through trait fakes, never the real OS.
- Errors: `Result` + a small error enum per module; no `unwrap()` outside tests and startup.
- Add `target/` to `.gitignore` when the first crate lands.
- Add a dependency only when it removes real work; justify it in the commit.

---

## 7. Roadmap and open decisions (to settle in planning)

**Provisional**: the order below will be rearranged before we start; each item will be run through the step loop in §0. Current proposal: learn on pure logic first (safe, testable, no OS), then the thin `unsafe` edge.

0. **Setup**: install toolchain; `cargo new`; hello world; ignore `target/`.
1. **Core, no OS**: `Key`/`Bind` types + parsing of `"shift+k"`; config loading; `BindTracker`; zone-grid math (port `ScreenZonesManager`); state machine with `Transition`; all under unit tests.
2. **Windows input**: hook thread → channel; print binds; no swallowing yet.
3. **Swallow + mode toggle**: Transparent ↔ Mouse (hard problems 1-3).
4. **HW simulator**: `SendInput` click/move/scroll + tick-based acceleration.
5. **HUD**: click-through overlay with grid lines.
6. **Beyond parity**: chain/sequence binds, Config state/UI, Vim-type state, tray icon, autostart, single-`.exe` release.

| Open decision | Notes |
|---|---|
| ~~Where Rust lives~~ | **Decided:** workspace at the repo root, crates in `crates/`, on branch `rust-windows`. Python removed from this branch; kept at tag `v1-python`, read via worktree `C:\keynav-python`. |
| Config format | Keep `.ini` vs move to TOML (`serde` + `toml`; supports nested/typed values, better for chains/sequences). |
| Crates vs raw API | Use `windows` directly for hook + `SendInput` (more learning, more control) vs `rdev` / `enigo` (less code, less control, grab support limited). Leaning: `windows` directly. |
| HUD tech | Raw layered window (`UpdateLayeredWindow` + GDI/Direct2D) vs `winit` + `softbuffer`/`tiny-skia`. |
| Key identity | Virtual-key vs scan code vs char (hard problem 6). |
| State representation | `enum` (closed, simple) vs `Box<dyn State>` (open, more boilerplate). |
| Vim-type state | Behaviour undefined (only named as a planned state). |
| Wayland port | Deferred; edge language undecided. **Not a long-lived branch:** platforms live side by side as folders; the port is a short branch merged into `master`. If Rust: `crates/keynav-wayland` depending on `keynav-core`. If another language: its own top-level folder, reusing the core via a C-ABI library (FFI) or as a separate process over IPC (the message enums become socket messages). Wayland has no global key hook: input likely via `evdev` + `uinput`, overlay via `layer-shell`. What keeps every option open: `keynav-core` stays OS-free and talks only through traits and message enums. |
