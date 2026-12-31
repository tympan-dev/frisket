# Frisket Lean 4 Proofs

`proofs/` verifies `crates/frisket-kernel` end-to-end inside `ghcr.io/tauten-dev/tauten-lean:v2.10.0`:

1. **Extraction (`proofs/extract.sh`)**: translates `crates/frisket-kernel` via Charon + Aeneas
   (`-abort-on-error`) into `proofs/Extracted/FrisketKernel.lean` with zero opaque axioms.
2. **Theorems (`proofs/Proofs/Kernel.lean`)**: proves totality, soundness, and exactness over
   the extracted integer-only Rust functions (`units`, `syntax`, `sema`, `typeset`).
3. **Axiom audit (`proofs/Audit.lean`)**: verifies every theorem in `Proofs` uses only Lean's
   standard three axioms (`propext`, `Classical.choice`, `Quot.sound`).
4. **In-Lean calibration (`proofs/Calibrate.lean`)**: replays perturbations of every proved kernel
   function via `TautenMachine.Calibrate` to guarantee every theorem catches real mutations.
5. **Offline record (`proofs/claims.json`)**: checked offline in `scripts/gate` (`scripts/proofs check`).
