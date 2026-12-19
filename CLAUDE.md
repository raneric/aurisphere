# CLAUDE.md (Rust)

Coding standards for **Aurisphere**, a personal headphone virtual-surround tool (Atmos-style 7.1.4 → binaural) for Debian Trixie + KDE Plasma on PipeWire. Follow these rules for **all** code you write or modify. If an existing file breaks these rules, follow them in the code you touch, but don't refactor unrelated code unless asked.

## 0. Project map

| Crate | Role | May depend on |
|---|---|---|
| `crates/aurisphere-core` | Pure DSP: directions, speaker layouts, HRIR sources (SOFA via `sofar`), binaural renderer. No audio-server code. | `sofar`, `thiserror` |
| `crates/aurisphere-pipewire` | PipeWire virtual sink + playback stream. Thin glue only. | `aurisphere-core`, `pipewire`, `ringbuf` |
| `crates/aurisphere` | CLI binary (`render`, `sink`). Wiring, argument parsing, `anyhow` errors. | everything above |

- DSP logic goes in `aurisphere-core`, never in the PipeWire or CLI crates, so it stays unit-testable without a running audio server.
- Lints are configured once in the root `Cargo.toml` under `[workspace.lints]`; every crate opts in with `[lints] workspace = true`. Don't add crate-level `#![warn(...)]` attributes.
- Building the `pipewire` feature needs `libpipewire-0.3-dev libspa-0.2-dev clang pkg-config`. `cargo build -p aurisphere-core` works without them.

Before presenting any change, the code **must** pass:

```bash
cargo fmt --all
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
```

---

## 1. Naming: meaningful names everywhere (MANDATORY)

Names must say **what a thing is** or **what it does**. A reader should understand a line without scrolling up to find out what a binding holds.

### 1.1 No single-letter or cryptic names, including in closures

This is the most important rule in this file. It applies to closures, iterator adapters (`map`, `filter`, `fold`, `for_each`...), `match` arms, `if let` / `let else` bindings, pattern destructuring and error bindings.

```rust
// ❌ Forbidden
let names: Vec<_> = users.iter().map(|u| u.name.clone()).collect();
let big = orders.iter().filter(|o| o.total > 100);
let sum = items.iter().fold(0, |a, b| a + b.price);
for (k, v) in &config { apply(k, v); }
if let Some(x) = find_user(id) { ... }
match result { Ok(v) => ..., Err(e) => log(e) }

// ✅ Required
let names: Vec<_> = users.iter().map(|user| user.name.clone()).collect();
let large_orders = orders.iter().filter(|order| order.total > 100);
let total_price = items.iter().fold(0, |running_total, item| running_total + item.price);
for (setting_name, setting_value) in &config { apply(setting_name, setting_value); }
if let Some(user) = find_user(user_id) { ... }
match result { Ok(user) => ..., Err(error) => log(error) }
```

**Only exceptions:**
- `i`, `j` as numeric indexes in a short loop (≤ 5 lines). Use `row_index`, `column_index` for nested loops. Prefer iterators over index loops anyway (see 4.4).
- `_` or `_name` for a binding that is deliberately unused.
- `x`, `y`, `z` when they are actual coordinates.
- `T`, `E`, `K`, `V` for generic type parameters **when the meaning is obvious** (e.g. `Result<T, E>`). Otherwise use descriptive names: `TRepository`, `Item`.
- `'a` lifetimes for simple signatures. Use descriptive lifetimes (`'input`, `'conn`) when there are several or they carry meaning.

### 1.2 Rust naming conventions (RFC 430)

| Kind | Case | ✅ Good | ❌ Bad |
|---|---|---|---|
| Crates, modules, functions, variables, fields | `snake_case` | `fetch_user_profile`, `invoice_total` | `fetchUser`, `data`, `tmp`, `res` |
| Types, traits, enum variants | `UpperCamelCase` | `InvoiceRepository`, `PaymentStatus::Pending` | `Invoice_Repo`, `Manager`, `Utils` |
| Constants, statics | `SCREAMING_SNAKE_CASE`, with units | `MAX_RETRY_COUNT`, `REQUEST_TIMEOUT` | `MAX`, `5000` inline |
| Booleans | `is_`, `has_`, `can_`, `should_` | `is_active`, `has_permission` | `active`, `flag` |
| Collections | Plural noun | `users`, `order_items` | `user_vec`, `list` |
| Maps | `value_by_key` | `user_by_id`, `price_by_sku` | `map`, `lookup` |

### 1.3 Method naming conventions (Rust API Guidelines)

- **Conversions:** `as_` (cheap, borrowed → borrowed), `to_` (expensive or owned result), `into_` (consumes `self`).
- **Getters:** no `get_` prefix. Write `user.name()`, not `user.get_name()`. Use `name_mut()` for mutable access.
- **Constructors:** `new` for the main one, `with_*` / `from_*` for alternatives. Implement `Default` when `new()` takes no arguments.
- **Iterators:** `iter()`, `iter_mut()`, `into_iter()`.
- **Fallible versions:** `try_` prefix (`try_from`, `try_parse`).

### 1.4 Other naming rules
- **No abbreviations** unless universally understood (`id`, `url`, `db`, `io`, `ctx` for a context object). Write `configuration`, `response`, `message`, not `cfg`, `resp`, `msg`.
- **No magic numbers or strings.** Extract them into named `const`s.
- **Don't repeat the module name in item names.** Write `invoice::Repository`, not `invoice::InvoiceRepository`, unless it would be ambiguous when imported.
- **A name that needs a comment to explain it is a bad name.** Rename it.

---

## 2. SOLID principles, the Rust way

### S: Single Responsibility
- Each module, struct and function has **one reason to change**.
- A function does one thing. If you need "and" to describe it (`validate_and_save_user`), split it.
- Keep functions short (aim for ≤ 30 lines). Split large files into modules by responsibility.

### O: Open/Closed
- Extend behavior through **traits**, not by editing a growing `match` on a type tag.
- Use an `enum` + `match` when the set of variants is **closed and known** (exhaustive matching is a strength there). Use a **trait** when the set is **open** and others should be able to add implementations.

```rust
// ✅ Open for extension: new processors don't touch existing code
pub trait PaymentProcessor {
    fn pay(&self, amount: Money) -> Result<Receipt, PaymentError>;
}

pub struct CardProcessor { /* ... */ }
impl PaymentProcessor for CardProcessor { /* ... */ }
```

### L: Liskov Substitution
- Every trait implementation must honor the trait's documented contract.
- Never implement a trait method with `unimplemented!()`, `todo!()` or `panic!()` in production code. If a type can't honor the contract, it shouldn't implement the trait; split the trait instead.

### I: Interface Segregation
- Prefer several small, focused traits over one large one (`Read` and `Write`, not `ReadWrite`).
- Compose with supertraits or trait bounds (`T: Read + Seek`) when you need several.

### D: Dependency Inversion
- Business logic depends on **traits**, not concrete types (database clients, HTTP clients, clocks, file system).
- Inject dependencies through constructors or function parameters.
- Prefer **generics** (`fn new(repository: R) where R: UserRepository`) for zero-cost static dispatch. Use `Box<dyn Trait>` / `Arc<dyn Trait>` when you need runtime polymorphism or heterogeneous collections.
- This lets tests swap in fakes without mocking frameworks.

---

## 3. DRY: Don't Repeat Yourself

- Every piece of knowledge (a business rule, a validation, a constant, a query) has **one authoritative place**.
- Factor shared behavior with, in order of preference: **functions → generics → traits (with default methods) → `derive` → declarative macros (`macro_rules!`)**. Reach for macros last; they hurt readability and tooling.
- Use `#[derive(...)]` instead of hand-writing `Debug`, `Clone`, `PartialEq`, `Default`, `Hash`, serde impls.
- Implement `From` to centralize conversions (especially error conversions, so `?` works everywhere).
- Before writing a helper, **search the codebase and the standard library** for an existing one.

**But don't over-abstract:**
- DRY is about duplicated *knowledge*, not code that only looks alike. Two blocks that change for different reasons should stay separate.
- Don't add generics or traits for hypothetical future needs (YAGNI). One implementation doesn't need a trait, unless it's a dependency you need to fake in tests.

---

## 4. Rust best practices

### 4.1 Error handling
- **Never use `.unwrap()` or `.expect()` in library or production code paths.** Propagate with `?`.
  - Allowed in tests, examples, and for invariants that are truly impossible to violate. In those cases use `.expect("reason this cannot fail")`, never bare `.unwrap()`.
- Return `Result<T, E>` for anything that can fail. Reserve `panic!` for programmer bugs, not for expected failures (bad input, I/O, network).
- **Libraries:** define typed error enums with [`thiserror`](https://docs.rs/thiserror).
- **Applications / binaries:** use [`anyhow`](https://docs.rs/anyhow) and add context: `.context("failed to load configuration file")?`.
- Error messages are lowercase, without trailing punctuation, and describe what failed.
- Never silently discard a `Result` (`let _ = ...`) without a comment explaining why.

```rust
#[derive(Debug, thiserror::Error)]
pub enum UserServiceError {
    #[error("user {user_id} not found")]
    NotFound { user_id: UserId },
    #[error("database error")]
    Database(#[from] sqlx::Error),
}
```

### 4.2 Ownership and borrowing
- Accept the most general borrowed type in parameters:
  - `&str` instead of `&String`
  - `&[T]` instead of `&Vec<T>`
  - `&Path` instead of `&PathBuf`
  - `impl AsRef<str>` / `impl Into<String>` when it improves ergonomics
- Take ownership (`T`) only when the function needs to store or consume the value.
- **Don't `.clone()` to silence the borrow checker.** First try restructuring: borrow, shorten lifetimes, split structs. Clone only when shared ownership is genuinely needed, and prefer `Rc`/`Arc` for expensive data.
- Use `Cow<'_, str>` when a function sometimes needs to allocate and sometimes doesn't.
- Avoid `RefCell` / `Rc<RefCell<T>>` unless interior mutability is really required; it moves borrow errors to runtime.

### 4.3 Type system
- **Make invalid states unrepresentable.** Model state with enums, not with combinations of booleans and `Option`s.
- Use the **newtype pattern** for domain values: `struct UserId(Uuid);`, `struct EmailAddress(String);`. This stops you mixing up a `user_id` and an `order_id`.
- Validate at construction (`EmailAddress::parse(raw_input) -> Result<Self, _>`) so the rest of the code can trust the type.
- Use `Option<T>` for absence, never sentinel values (`-1`, `""`, `0`).
- Use the **builder pattern** for structs with many optional fields.
- Add `#[must_use]` to functions whose return value must not be ignored.
- Use `#[non_exhaustive]` on public enums and structs that may grow.

### 4.4 Iterators and control flow
- Prefer iterator chains over manual index loops: they are clearer, avoid bounds checks and off-by-one errors.
- Don't `collect()` into a `Vec` just to iterate again; chain the adapters.
- Use `let else` and early returns over deep nesting. Keep nesting ≤ 3 levels.
- Use `if let` / `match` instead of `is_some()` followed by `unwrap()`.
- Use `Option` / `Result` combinators (`map`, `and_then`, `ok_or`, `unwrap_or_default`) when they read more clearly than a `match`.

```rust
// ❌
let mut active_emails = Vec::new();
for i in 0..users.len() {
    if users[i].is_active { active_emails.push(users[i].email.clone()); }
}

// ✅
let active_emails: Vec<_> = users
    .iter()
    .filter(|user| user.is_active)
    .map(|user| user.email.clone())
    .collect();
```

### 4.5 Modules and visibility
- Keep items **private by default**. Use `pub(crate)` before `pub`. Expose only what callers need.
- Keep struct fields private and expose methods, so invariants can't be broken from outside.
- One concept per module. Re-export the public API from `lib.rs` with `pub use` so users don't depend on internal paths.
- Avoid glob imports (`use foo::*`) except for preludes and `use super::*` in test modules.

### 4.6 `unsafe`
- **Do not write `unsafe` code unless explicitly asked.** Look for a safe abstraction or crate first.
- If `unsafe` is unavoidable: keep the block minimal, wrap it in a safe API, and add a `// SAFETY:` comment explaining exactly which invariants make it sound.
- `unsafe_code` is forbidden workspace-wide. If a crate ever truly needs it, override the lint in that crate's `Cargo.toml` only, with a comment.

### 4.7 Concurrency and async
- Prefer message passing (channels) over shared mutable state.
- When sharing state, use `Arc<Mutex<T>>` / `Arc<RwLock<T>>`, and keep lock scopes as short as possible.
- **Never hold a `std::sync::Mutex` guard across an `.await`.** Use `tokio::sync::Mutex` if you must, or restructure.
- Don't run blocking or CPU-heavy work on the async runtime; use `spawn_blocking`.
- Don't mix async runtimes in one project.

### 4.8 Performance
- Write clear code first; optimize only with measurements (`cargo bench`, `criterion`, profilers).
- Pre-allocate when the size is known: `Vec::with_capacity(expected_count)`.
- Avoid needless allocations: borrow instead of `to_string()` / `clone()`, use `&str` slices.

### 4.9 Documentation
- Every `pub` item gets a `///` doc comment saying what it does and why to use it.
- Document `# Errors` for functions returning `Result`, `# Panics` for functions that can panic, and `# Safety` for `unsafe fn`.
- Add `# Examples` with doc tests for public APIs; they are compiled and run by `cargo test`.
- Regular comments explain **why**, not what.

### 4.10 Testing
- Unit tests live next to the code in a `#[cfg(test)] mod tests` block. Integration tests go in `tests/`.
- Test names describe behavior: `returns_not_found_when_user_does_not_exist`, not `test1`.
- Follow Arrange / Act / Assert. One behavior per test.
- Test error paths, not only the happy path.
- Use trait-based fakes (thanks to dependency inversion) rather than heavy mocking.

### 4.11 Dependencies and tooling
- Check the standard library before adding a crate. Prefer well-maintained, widely used crates.
- Enable only the crate features you need.
- Commit `Cargo.lock` for binaries/applications.
- Lints live in the root `Cargo.toml` (`[workspace.lints]`): `clippy::pedantic`, `missing_docs`, `unsafe_code = "forbid"`, and `deny` for `unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`, `dbg_macro`. `clippy.toml` allows `.expect("reason")` and `panic!` in tests only.
- Don't silence a lint with `#[allow(...)]`. Use `#[expect(lint_name, reason = "why")]` on the smallest item: it documents the reason and warns when the lint no longer fires.
- Prefer `TryFrom` / `try_from` over `as` for numeric conversions. An `as` cast that clippy flags gets an `#[expect(..., reason = ...)]`.

---

## 5. Real-time audio rules (MANDATORY)

Code that runs inside an audio callback (PipeWire `process`, anything `BinauralRenderer::process_block` calls) has a hard deadline of one quantum (≈ 5 ms). Missing it is an audible click.

### 5.1 Inside an audio callback, never
- **Allocate or free**: no `Vec::new`/`push` beyond capacity, `Box::new`, `String`, `format!`, `collect`, `clone` of heap data. Pre-allocate every buffer in the constructor and reuse it (`clear()` + `extend` within capacity).
- **Block**: no `Mutex`/`RwLock`, no channel `recv`, no `sleep`, no file or network I/O, no `println!`/`eprintln!`/logging.
- **Panic**: no indexing that can go out of bounds on untrusted lengths, no `unwrap`. Use `get`, `chunks_exact`, `zip`, `let else`.

### 5.2 Instead
- Pass audio between threads through a lock-free SPSC ring buffer (`ringbuf`), sized for bounded latency. When it is full, **drop** samples rather than grow; when empty, output **silence**.
- Swap filters (e.g. a new HRTF or head-tracking update) with `sofar`'s `FilterPublisher` / crossfading renderer, never by locking the renderer.
- Errors in a callback can't be returned: recover locally (skip the buffer, output silence) and, if needed, report through an atomic counter read by a non-real-time thread. Name the discarded result (`let _partial_frame_dropped = ...`) and comment why.
- Keep heavy setup (SOFA loading, FFT planning, resampling) at construction time, outside the callback.

### 5.3 Audio conventions
- Samples are `f32` in `-1.0..=1.0`. Convert integer formats at the edges (WAV reader, device format), nowhere else.
- **Put the unit in the name**: `sample_rate_hz`, `azimuth_degrees`, `delay_seconds`, `gain_db`, `latency_frames`, `chunk_size_bytes`.
- **Frames vs samples**: a *frame* is one instant across all channels; a *sample* is one value. `block_len` and `*_frames` count frames; `*_samples` counts values.
- **Interleaved vs planar**: say which in the name (`interleaved_input`, `planar_input`). Planar buffers are channel-major: channel `c`, frame `f` is at `c * block_len + f`.
- Channel order follows PipeWire / WAVE order (FL FR FC LFE RL RR SL SR TFL TFR TRL TRR); `SpeakerLayout::speakers()` is the single source of truth.
- Directions use the **SOFA convention**: azimuth 0° = front, counter-clockwise (+90° = left), elevation +90° = up; Cartesian `x` forward, `y` left, `z` up. Build them through `Direction::new`, which validates.
- Gains, latencies, capacities and angles are named `const`s with a comment explaining the value.

### 5.4 Testing DSP
- Compare floats with a named tolerance (`const TOLERANCE: f32 = 1e-5;`), never with `==`.
- Use synthetic HRIR sources (unit impulses, known gains) through the `HrirSource` trait so expected output can be computed by hand. Don't commit real `.sofa` files or depend on them in unit tests.
- Test block-boundary behaviour (chunks smaller than, equal to and spanning several blocks) and wrong-length / partial-frame inputs.
- Listening tests matter: before merging a DSP change, render a test file with `aurisphere render` and listen on headphones.

---

## 6. Before you finish: self-check

Before presenting code, verify:

- [ ] No single-letter or abbreviated names, **including closure parameters and pattern bindings** (`|user| user.name`, never `|u| u.name`)
- [ ] Rust naming conventions respected (`snake_case`, `UpperCamelCase`, no `get_` prefix)
- [ ] No `.unwrap()` / bare `.expect()` / `panic!` in production paths; errors propagated with `?`
- [ ] Parameters borrow the most general type (`&str`, `&[T]`, `&Path`)
- [ ] No `.clone()` used only to get past the borrow checker
- [ ] Invalid states unrepresentable (enums, newtypes) instead of flags and sentinels
- [ ] Each function / module does one thing; dependencies injected through traits
- [ ] No duplicated logic, constants or magic values
- [ ] No new `unsafe` (or it's minimal and has a `// SAFETY:` comment)
- [ ] Public items documented; tests cover success and error paths
- [ ] Nothing in an audio callback allocates, locks, does I/O or can panic
- [ ] Units are in names (`_hz`, `_degrees`, `_frames`...), frames vs samples and interleaved vs planar are explicit
- [ ] DSP stays in `aurisphere-core`; PipeWire code stays in `aurisphere-pipewire`
- [ ] `cargo fmt`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` and `cargo test --workspace --all-features` pass

If any box is unchecked, fix it before responding.
