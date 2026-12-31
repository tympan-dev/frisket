# Frisket — Agent Rules

This repository is `tympan-dev/frisket`, companion document typesetter to `tympan-dev/tympan`.

## Hard Rules

1. **No network in the core workspace.** Every library crate has `effects = []` in `tauten.v2.toml`;
   `deny.toml` bans HTTP/TLS crates.
2. **Integer-only, `no_std`, dependency-free kernel.** `crates/frisket-kernel` has zero
   dependencies, zero floats, zero `as` casts, and uses exact integer sub-units (`1 in = 3,657,600`,
   `1 mm = 144,000`, `1 pt = 50,800`, `1 Tympan unit = 38,100`, `1 twip = 2,540`, `1 EMU = 4`).
   Every kernel predicate owes Lean 4 theorems (`Audit.lean` + `Calibrate.lean`).
3. **Star topology.** Stage crates (`frisket-source`, `frisket-kit`, `frisket-layout`,
   `frisket-diff`, `frisket-export-*`) depend on `frisket-model` (and optionally `frisket-kernel`),
   never on each other. Enforced by `tauten.v2.toml` (`allowed_deps`, `external_deps`).
4. **Deterministic output.** Same inputs produce identical bytes across Linux glibc and musl builds.
   Transcendentals go through `libm` (`clippy.toml`).
5. **Grammar honesty.** The source language is strictly the LL(2) grammar in
   `docs/spec/grammar.ebnf`. Raw HTML and tabs are rejected; unknown keys and invalid references are
   compile errors with exact byte spans.
6. **Gate before push.** Run `scripts/gate` and keep `docs/rfcs/README.md`, `proofs/claims.json`,
   `bounded.json`, and `tauten-persisted.lock` in sync.
7. **Do not edit `../tympan` from this repo.** If Frisket needs a change in Tympan, file an issue
   on `tympan-dev/tympan`.

## Tauten: what to reach for

`scripts/tauten-check check` enforces these (tauten 2.10). When you write or change Rust here:

| When you are writing | Reach for | Enforced by |
|---|---|---|
| Files, clock, environment or subprocess | `tauten::cap::{ReadDir, WriteDir, ...}`, minted in `#[tauten::startup]` | `TAU-E001`, `TAU-S050`, `TAU-S051` |
| A serialized report, wire format or parsed schema root | `#[tauten::persisted]` and a recorded lock | `TAU-P001`, `TAU-P002` |
| A bounded number or string at a boundary | `#[tauten::refined(expr, serde)]`, literals through `lit::<V>()` | the compiler |
| A crate from outside the workspace | Its name in `external_deps` of the component in `tauten.v2.toml`, with the reason in the change | `TAU-M004` |
| A guard or handle that must be closed | `#[tauten::must_finish]` | `TAU-R006` |
| Pure domain functions with conditions | `#[tauten::pure]`, `#[tauten::requires(...)]`, `#[tauten::ensures(...)]`; in the kernel crate none of these: it has no dependencies and is proved through Aeneas | `TAU-E001` |

Then:

- `scripts/tauten-check check` checks everything; `scripts/tauten-check advise --markdown` lists what
  could still improve and never fails.
- After a wanted change of a persisted type, run `scripts/tauten-check persisted --record` and commit
  the lock.
- There is no ratchet file here and none is to be added: fix the finding. Do not mark a function
  `#[tauten::startup]` only to silence `TAU-S050`.
