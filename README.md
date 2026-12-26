# sculta-reins

**L0–L3+ [`rust-rattle-reins`](https://github.com/tangent999/rust-rattle-reins) governed, Verus-proved, zero-bounds-check Rust rewrite of [`ShuaixinHuang/sculta-rattle`](https://github.com/ShuaixinHuang/sculta-rattle)'s core 3D modeling & Meridian horology geometry engine.**

- **100% Byte-for-Byte Compatible** (SHA-256 identical) with upstream `sculta-rattle` (`ed00cbd`) across all 11 core CLI commands (`box`, `frustum`, `cyl`, `cone`, `pipe`, `sphere`, `torus`, `revolve`, `extrude`, `sweep`, `--version`, `@tolerance`), all 6 Meridian 01 watchmaking commands (`turn`, `rose`, `gear`, `arc`, `beam`, `ring`), 9/9 `geometry.py`, 44/44 `compatibility.py`, 22/22 `cases.txt`, 12/12 watch demo parts, and 10/10 ultra-complex 6.51M-triangle parts.
- **Full-Stack Formal Assurance (L0–L3+)**:
  - **L0**: 30 `forbid` lints (`0` errors vs `217` in upstream), `syn` AST anti-cheating audit (`0` bypasses), `reins.lock` v3 tamper lock.
  - **L1**: Source coverage (`cargo-llvm-cov`: 90.3% / 95.4% / 96.2% lines) & mutation testing (`cargo-mutants`: 82.8% kill rate on `sculta-parse`).
  - **L2**: **13/13 Kani CBMC** `-Z function-contracts` harnesses verified (`100%` `pub fn` coverage in `sculta-parse`).
  - **L3+**: **155/155 Verus** deductive proofs (`--no-cheating`, `0` errors) in `sculta-kernel` with `unsafe_code = "forbid"`, lowering Z3-proved bounds/capacity invariants through the locked `reins-proved-ops` TCB → **0 `panic_bounds_check`**, **0 `unwrap_failed`**, **0 `core::fmt`** in Release x86-64 assembly.
- **Up to 2.0× End-to-End & 18.9× Core Formatting Speedup** with **0/6** reproducible bugs/crashes (vs **6/6** panics or silent geometry corruption in upstream).

> 完整中文深度对比测试报告见：[`docs/REPORT.md`](docs/REPORT.md)（含全部原始数据 [`docs/data/`](docs/data/)、形式化证明/覆盖率/变异/汇编日志 [`docs/logs/`](docs/logs/) 与 12 部件实机腕表 3D 交互预览 [`docs/demo/meridian_watch_3d.html`](docs/demo/meridian_watch_3d.html)）。

---

## Headline Cross-Platform Benchmark Results

Hardware: **Intel Core Ultra 7 270K Plus** (single-threaded, CPU 2 pinned, paired alternating rounds). All outputs verified **100% byte-for-byte SHA-256 identical** against both `sculta-rattle (official rustc -O)` and `sculta-rattle (LTO-matched control: opt-level=3, lto=fat, codegen-units=1)`.

| Benchmark Workload | Platform | `sculta-rattle` Official | `sculta-rattle` LTO | **`sculta-reins` (L3+)** | Speedup (vs Off / LTO) |
|---|---|---:|---:|---:|---:|
| **10.15 GiB (10.90 GB) Max-Ceiling Pure Compute** (24 parts, 3 rounds) | **Windows 11** | 31.56 s *(CV 0.04%)* | 27.37 s *(CV 0.02%)* | **12.27 s** *(847.0 MiB/s)* | **2.57× / 2.23×** |
| **10.15 GiB (10.90 GB) Max-Ceiling Pure Compute** (24 parts, 3 rounds) | **WSL2 Ubuntu** | 24.35 s *(CV 0.04%)* | 19.79 s *(CV 0.20%)* | **11.07 s** *(938.8 MiB/s)* | **2.20× / 1.79×** |
| **10.15 GiB Real Disk Write (cached)** (24 files materialized on ext4) | **WSL2 Ubuntu** | 28.81 s | 23.65 s | **16.96 s** *(612.9 MiB/s)* | **1.70× / 1.39×** |
| **Ultra-Complex 10-Part Assembly** (6.51M tris, 239.9 MiB OBJ, 7 rounds) | **Windows 11** | 944.00 ms *(CV 0.3%)* | 844.96 ms *(CV 0.4%)* | **479.19 ms** *(500.6 MiB/s)* | **1.97× / 1.76×** *(7/7)* |
| **Ultra-Complex 10-Part Assembly** (6.51M tris, 239.9 MiB OBJ, 7 rounds) | **WSL2 Ubuntu** | 760.73 ms *(CV 1.1%)* | 637.23 ms *(CV 2.3%)* | **428.01 ms** *(560.4 MiB/s)* | **1.78× / 1.49×** *(7/7)* |
| **Meridian 12-Part Watch Assembly** (176k tris, 7.03 MiB OBJ, 9 rounds) | **WSL2 Ubuntu** | 31.27 ms | 28.13 ms | **19.54 ms** | **1.60× / 1.44×** |
| **Meridian 12-Part Watch Assembly** (176k tris, 7.03 MiB OBJ, 9 rounds) | **Windows 11** | 113.80 ms | 112.53 ms | **101.34 ms** *(~87 ms Win spawn)* | **1.12× / 1.11×** |
| **Official 22-Case `cases.txt` Sum** (15 rounds, `meter` on WSL2) | **WSL2 Ubuntu** | 32.31 ms | 28.12 ms | **20.35 ms** | **1.59× / 1.38×** *(18/22)* |
| **Meridian Horology 7 Heavy Meshes Sum** (19.4 MB, 9 rounds) | **WSL2 Ubuntu** | 60.84 ms | 52.76 ms | **32.00 ms** | **1.90× / 1.65×** *(7/7)* |
| **4096-gon Convex `extrude`** ($O(N^2) \to O(N)$) | **WSL2 Ubuntu** | 30.84 ms | 29.66 ms | **2.26 ms** | **13.63× / 13.11×** |
| **`benchmarks/box` 30k Memory OBJ Format** (9.1 MB, 10 rounds) | **Win / WSL2** | 58.14 / 46.08 ms | — | **3.73 / 2.44 ms** *(3.73 GB/s)* | **15.58× / 18.90×** |
| **`benchmarks/box` 30k File Export** (9.1 MB, 10 rounds) | **Win / WSL2** | 59.37 / 50.35 ms | — | **6.47 / 5.51 ms** | **9.17× / 9.14×** |

---

## Code Quality, Formal Proofs & Live Bug Probes

| Metric | `sculta-rattle` (`main.rt` + `horology.inc`) | `sculta-reins` (L0–L3+) |
|---|---:|---:|
| L0 Strict Clippy `forbid` Violations (30 lints) | **217** | **0** |
| Non-Test `.unwrap()` Calls | **15** | **0** |
| Release x86-64 ASM `panic_bounds_check` / `unwrap_failed` / `core::fmt` | 9–15 / 12–15 / 88–90 | **0 / 0 / 0** (`sculta-kernel`) |
| L1 Line Coverage (`cargo-llvm-cov`) | Unenforced | **90.3% / 95.4% / 96.2%** |
| L1 Mutation Kill Rate (`cargo-mutants`, `sculta-parse`) | None | **82.8%** (207/250) |
| L2 Kani `-Z function-contracts` Harnesses | None | **13 / 13 VERIFIED** |
| L3+ Verus Deductive Proofs (`--no-cheating`) | `--unproved` (ARM64 native) / None (`rustc`) | **155 verified, 0 errors** |
| Live Bug / Crash Probes (BrokenPipe, ParseFloat, Non-UTF8, `-5`/`3.9` flutes, `-0.5` rose depth) | **6 / 6 reproduced** (3 panics + 3 silent corruptions) | **0 / 6** (all clean exit 0/2) |

---

## Architecture

| Crate / Path | Tier | Purpose |
|---|---|---|
| `src/` (`sculta-reins`, `sculta-horology-reins`) | **L1** | 11 core CLI commands + 6 Meridian horology commands, precomputed trig tables, clean `BrokenPipe` & non-UTF-8 handling |
| [`crates/sculta-parse`](crates/sculta-parse) | **L2** | Parameter validation, vertex budget, $O(N)$ convex polygon validator, Kani-proved NaN-free 2D cross product (13/13 Kani harnesses) |
| [`crates/sculta-kernel`](crates/sculta-kernel) | **L3+** | 100% `verus!` zero-bounds-check geometry & OBJ emitter: pure-integer Dragonbox `f64` formatter, Z-cached rings, division-free bridge loop, manifold half-edge twin & Euler characteristic ($\chi = 0/2$) proofs |
| `crates/reins-{contracts,contracts-macros,proved-ops}` | **TCB** | Untouched human-owned `rust-rattle-reins` governance & zero-check TCB crates locked in `reins.lock` |
| [`docs/`](docs/) | — | Full report ([`REPORT.md`](docs/REPORT.md)), raw CSV/JSON ([`data/`](docs/data/)), proof/audit logs ([`logs/`](docs/logs/)), benchmark scripts ([`scripts/`](docs/scripts/)), and offline 3D demo ([`demo/meridian_watch_3d.html`](docs/demo/meridian_watch_3d.html)) |

---

## Quick Start

```sh
# Build both release binaries
cargo build --release --bins

# Generate parametric solids & Meridian watchmaking meshes (OBJ to stdout)
./target/release/sculta-reins torus 15.3 0.58 192 48 > ring.obj
./target/release/sculta-horology-reins gear 36 8 0.32 2.5 1.05 0.06 > gear.obj
./target/release/sculta-horology-reins rose 256 64 15.0 2.0 0.80 0.28 24 8 > dial.obj

# Run rust-rattle-reins L0-L3+ verification gates
cargo reins verify
cargo reins coverage   # L1 source coverage (requires cargo-llvm-cov)
cargo reins kani       # L2 Kani proofs (Linux/macOS/WSL2)
cargo reins verus      # L3+ Verus deductive proofs (--no-cheating)
```

---

## Attribution & License

- Built with and governed by **[`tangent999/rust-rattle-reins`](https://github.com/tangent999/rust-rattle-reins)** (Apache-2.0).
- CLI command interface, test compatibility targets, and Meridian horology geometric formulas follow **[`ShuaixinHuang/sculta-rattle`](https://github.com/ShuaixinHuang/sculta-rattle)** (`ed00cbd`) for 100% byte-for-byte differential benchmarking. See [`NOTICE.md`](NOTICE.md) and [`LICENSE`](LICENSE).
