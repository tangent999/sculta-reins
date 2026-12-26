# `sculta-reins` vs `sculta-rattle` 深度对比实验报告（性能、实机建模、代码质量、形式化证明与 Bug 实测）

> **实验目标**：使用 Rust 结合 **[`rust-rattle-reins`](https://github.com/tangent999/rust-rattle-reins)（L0–L3+ 分级治理与 `reins-proved-ops` 零边界检查加速框架）**，完整重写 GitHub 3D 建模项目 [`ShuaixinHuang/sculta-rattle`](https://github.com/ShuaixinHuang/sculta-rattle) 的全部核心几何与 Meridian 钟表重型建模模块，并在 **Windows 11** 与 **WSL2 (Ubuntu 24.04)** 双平台上与 `sculta-rattle` 进行端到端速度、大尺度 651 万面低方差压测、吞吐量、代码质量、形式化保证、Release 汇编与真实 Bug/崩溃的系统对比。

---

## 1. 核心结论一览

| 评估维度 | `sculta-rattle`（官方基线 / LTO 对照组） | `sculta-reins`（Rust + `rust-rattle-reins` L0–L3+） | 对比结论 |
| :--- | :--- | :--- | :--- |
| **功能与输出兼容** | 11 项核心命令 + 6 项 Meridian 钟表命令 | 11 项核心命令 + 6 项 Meridian 钟表命令 | **100% 逐字节 SHA-256 一致**（含 8 类 158–747 MiB 满预算单件、9/9 `geometry.py`、44/44 `compatibility.py`、22/22 `cases.txt`、7/7 Horology、12/12 实机腕表、10/10 651 万面、30k Box） |
| **10.15 GiB (10.90 GB) 纯计算稳态 (Win 11)** | 31.56 s (`CV 0.04%`) / 27.37 s (`CV 0.02%`) | **12.27 s** (`CV 0.13%`, **847.0 MiB/s**) | **2.57x**（vs 官方）/ **2.23x**（vs LTO），单核接近 0.9 GB/s |
| **10.15 GiB (10.90 GB) 纯计算稳态 (WSL2)** | 24.35 s (`CV 0.04%`) / 19.79 s (`CV 0.20%`) | **11.07 s** (`CV 0.15%`, **938.8 MiB/s**) | **2.20x**（vs 官方）/ **1.79x**（vs LTO），`sphere_max`/`turn_max`/`torus_max` 单核破 **1.0 GiB/s** |
| **10.15 GiB 真实落盘写盘 (WSL2 / Win)** | WSL2 写盘 28.81 / 23.65 s；Win+fsync 37.8 / 43.6 s | **WSL2 写盘 16.96 s (`1.70x/1.39x`)；+fsync 受限于 SSD 物理墙** | 写盘页缓存阶段仍快 **1.70x / 1.39x**；持续 30 GiB 触发消费级 SSD SLC 耗尽后全部撞上 ~120–236 MiB/s 物理墙 |
| **10 部件 651 万面超复杂压测 (Win 11)** | 944.00 ms (`CV 0.3%`) / 844.96 ms (`CV 0.4%`) | **479.19 ms** (`CV 2.3%`, **500.6 MiB/s**) | **1.97x**（vs 官方）/ **1.76x**（vs LTO），**7/7 轮、10/10 部件全胜** |
| **10 部件 651 万面超复杂压测 (WSL2)** | 760.73 ms (`CV 1.1%`) / 637.23 ms (`CV 2.3%`) | **428.01 ms** (`CV 3.6%`, **560.4 MiB/s**) | **1.78x**（vs 官方）/ **1.49x**（vs LTO），**7/7 轮、10/10 部件全胜** |
| **12 部件 Meridian 实机腕表 (176k 面)** | WSL2: 31.27 / 28.13 ms；Win: 113.80 / 112.53 ms | **WSL2: 19.54 ms；Win: 101.34 ms** | WSL2 **1.60x / 1.44x**；Win 扣除 ~87 ms 进程启动开销纯计算 **~1.9x** |
| **WSL2 22 组官方用例总耗时** | 32.313 ms（官方） / 28.117 ms（LTO） | **20.348 ms**（18/22 胜官方，15/22 胜 LTO） | **1.59x**（vs 官方）/ **1.38x**（vs LTO）；中大型网格 `torus_hi`/`sphere_hi` 达 **1.97x–2.00x** |
| **WSL2 Meridian 钟表 7 组总耗时** | 60.840 ms（官方） / 52.755 ms（LTO） | **31.997 ms**（**7/7 全胜**） | **1.90x**（vs 官方）/ **1.65x**（vs LTO）；`turn_fluted` 达 **2.10x / 1.80x** |
| **4096 边形 `extrude` 校验（WSL2）** | 30.838 ms（官方） / 29.662 ms（LTO） | **2.263 ms** | **13.63x**（vs 官方）/ **13.11x**（vs LTO），$O(N^2) \to O(N)$ 算法加速 |
| **30k Box 内存 OBJ 格式化吞吐** | Win 58.14 ms / WSL2 46.08 ms | **Win 3.73 ms / WSL2 2.44 ms** | **15.58x（Win） / 18.90x（WSL2）**，WSL2 峰值达 **3.73 GB/s** 零检查输出 |
| **30k Box 文件导出 / 500k 几何** | File: 59.37 / 50.35 ms；Geom: 3.41 / 2.24 ms | **File: 6.47 / 5.51 ms；Geom: 0.31 / 0.22 ms** | 文件导出 **9.17x / 9.14x**；500k 几何 **11.01x / 10.24x**（双平台 10/10 轮全胜） |
| **L0 严格 Clippy 违例（30 项 `forbid`）** | **217 处错误**（`main.rt` 90 + `horology.inc` 127） | **0 处错误**（全工作区 19 个文件 0 绕过） | 消除全部未受控索引、算术溢出、`unwrap` 与截断转换 |
| **Release 汇编边界检查 & `core::fmt`** | `panic_bounds_check`: 9/15；`core::fmt`: 88/90 | **`panic_bounds_check`: 0；`core::fmt`: 0** | L3+ 内核 `unsafe_code = "forbid"` 下真正实现零边界检查、零 `unwrap`、零 `fmt` |
| **形式化证明级别** | 官方 `rustc` 版无形式化证明；ARM64 原生版为 `--unproved` | **L0 + L1（覆盖率+变异）+ L2 Kani（13/13）+ L3+ Verus（155/155 `--no-cheating`）** | 全栈无界数学证明 + 边界模型检测 + 防篡改哈希锁 (`reins.lock` v3) |
| **实测 Bug / 崩溃探针（6 项）** | **6/6 触发**（3 项 `exit 101` Panic + 3 项静默错误几何） | **0/6 触发**（全部优雅退出或拒绝） | 零 Panic、零静默数据损坏 |

---

## 2. 实验环境与基线诚实性说明

### 2.1 硬件与双平台环境

| 项目 | Windows 11 原生宿主 | WSL2 (Ubuntu 24.04) |
| :--- | :--- | :--- |
| **CPU** | Intel Core Ultra 7 270K Plus（24 逻辑核心，AVX2） | 同物理机（WSL2 暴露 24 核） |
| **OS / 内核** | Windows 11 (10.0.26300) | Linux `6.6.114.1-microsoft-standard-WSL2` x86_64 (`glibc 2.39`) |
| **Rust 工具链** | `rustc 1.100.1-x86_64-pc-windows-msvc` | `rustc 1.101.0-x86_64-unknown-linux-gnu` |
| **验证工具链** | `cargo-reins` + `cargo-verus` (`vstd 0.0.0-2026-12-20-0236`) | `cargo-reins` + `cargo-kani 0.69.0` (CBMC 6.11.0) + `cargo-llvm-cov` + `cargo-mutants` |
| **计时器与隔离** | `time.perf_counter_ns()` + `SetProcessAffinityMask(CPU 2)` | 上游原版 C 计时器 `meter.c` (`clock_gettime` + `getrusage`) + `sched_setaffinity(CPU 2)`，全部运行在原生 ext4 & `/tmp` |

### 2.2 上游版本锁定与基线诚实性披露

- **上游锁定提交**：`ShuaixinHuang/sculta-rattle` @ `ed00cbd2ae5e921eb0c152c94020c62ef10b4f7d`（*Reject ambiguous 3MF mesh tables before converting geometry (#67)*）。
- **关于 `sculta-rattle` 编译基线的透明说明**：
  1. `sculta-rattle` 的**官方桌面与 CLI 发布版**（仓库根目录 `Makefile`、`tools/desktop.py`、以及 GitHub Releases 中的 `Sculta-Windows-x64.zip` / `Sculta-Linux-x64.zip`）均是通过剥离 `src/main.rt` 第 1 行 `#![dialect(Rust)]` 后直接调用 `rustc --edition=2021 -D warnings -O` 编译而成。
  2. 从源码自举 Anthropic 的 `rattle` 编译器（`tools/rattle-toolchain.sh`）需要 x86-64 Linux + Bazelisk + 32 GiB 内存 + 12 核 4–6 小时构建；本机 WSL2 仅分配 15 GiB 内存且未安装 Bazel，因此无法在本地编译 `rattle` 原生编译器。
  3. 为确保公平且消除编译参数干扰，我们在 Windows 11 与 WSL2 上**同时构建并轮换测试两组上游对照组**：
     - **`sculta-rattle (official)`**：严格复现上游 `Makefile` 与官方发布构建参数（`rustc --edition=2021 -O`）。
     - **`sculta-rattle (LTO 控制组)`**：使用与 `sculta-reins` 完全一致的极致优化参数（`-C opt-level=3 -C lto=fat -C codegen-units=1`），剥离 LTO/CGU 带来的红利，**纯粹衡量架构、算法、Dragonbox 与 L3+ 零边界检查带来的真实净加速**。
  4. 对于 `sculta-rattle` 仓库中已公开的 **ARM64 Rattle 原生实测**（`benchmarks/arm64/native/实测.txt`，22 组总耗时相对 ARM64 `rustc` 快 `1.65x`），我们在第 4.2 节中将其并列引用作为参照，并明确标注其差异：**不同架构（ARM64 Android 宿主机）、开启了 `--unproved`（未证明完整几何算法与 MIR 优化）、且与 Rust 文本仅 5/22 组逐字节一致（最大绝对误差 `1.7764e-15`）**；而 `sculta-reins` 在 **22/22 组全部逐字节完全一致** 且 **通过 L3+ Verus `--no-cheating` 完整证明** 的前提下，在 WSL2 x86-64 上达到了同等级（`1.59x` 总耗时、`2.00x` 重型网格）甚至更高的端到端加速。

---

## 3. 架构重写与 `rust-rattle-reins` L0–L3+ 治理映射

上游 `sculta-rattle` 将参数解析、几何计算、拓扑生成、浮点格式化与 I/O 全部耦合在单文件 `src/main.rt`（341 行）与 `horology.inc`（274 行）中。`sculta-reins` 按 `rust-rattle-reins` 的**分级保证原则（L0–L3+）**重构为清晰的三层受治理架构 + 不可变 TCB：

```text
sculta-reins/
├── src/                        [L1] CLI 调度、11 核心命令、6 钟表命令（三角函数预计算表、ExitCode、BrokenPipe/非UTF-8 安全处理）
│   ├── lib.rs, horology.rs, main.rs, bin/sculta_horology.rs
│   └── spec_cli.rs             (受 reins.lock 锁定保护)
├── crates/sculta-parse/        [L2] 参数校验、顶点数预算、O(N) 凸多边形判定、无 NaN 2D 叉积
│   ├── src/lib.rs              (13/13 pub fn 带 #[reins::requires/ensures] + 13 个 Kani proof_for_contract)
│   └── src/spec_parse.rs       (受锁保护的纯数学参考预言机，含 O(N^2) 凸多边形规格)
├── crates/sculta-kernel/       [L3+] 100% verus! 演绎证明零边界检查几何与 OBJ 发射内核（unsafe_code = "forbid"）
│   ├── src/spec_mesh.rs        (受锁保护的拓扑/流形/欧拉示性数/OBJ 字节规范)
│   ├── src/dragonbox_tables.rs (隔离的 619 项 128-bit Dragonbox 查找表 + 200 字节 DIGITS_200，by(compute) 证明)
│   ├── src/dragonbox_kernel.rs (纯整数 u32/u64/u128 binary64 -> 精确 Rust Display 格式化器，0 堆分配)
│   ├── src/fmt_kernel.rs       (零边界检查/零容量检查的整数、三角/四边面片、分组头写入器)
│   └── src/topology_kernel.rs  (VerifiedSpinPlan、VerifiedObjEmitter、emit_bridge_zero_check、emit_solid/box_batch、流形与欧拉定理证明)
└── crates/reins-{contracts,contracts-macros,proved-ops}/  [不可变 TCB，原样拷贝自 rust-rattle-reins 并锁定哈希]
```

### 核心加速与证明机理

1. **L3+ 零边界检查与零容量检查 (`P3-G` + `reins-proved-ops`)**：`sculta-kernel` 保持 `unsafe_code = "forbid"`，所有无检查写入（`ProvedBuf::push_unchecked`、`push2_unchecked`、`extend_from_subslice_unchecked`、`slice_get_unchecked`、`array_get_unchecked`、`proved_add`）均经 Z3 在编译期证明循环不变量与单次前置容量预留（`ensure_spare`），彻底消除热循环内全部 `panic_bounds_check` 与扩容分支。
2. **纯整数 Verus 证明版 Dragonbox 浮点格式化 + Z 轴环缓存**：在 `verus!` 内实现纯整数 128-bit Dragonbox（经 **2,072,815** 个有限 `f64` 与 Rust `Display` 穷举比对 0 差异），并配合 `append_ring_vertices_cached_z` 对同一圆环共享的 `z` 仅格式化 1 次（立减 33.3% 浮点转换），`box` 仅格式化 3 个半长 + 105 字节常量面表 `SOLID_FACES_BYTES`。
3. **无除法桥接循环 (`emit_bridge_zero_check`) 与三角函数预计算**：将 `bridge()` 分支外提并用 `i < n - 1` 拆分尾元素，消除热循环内 100% 硬件 64 位 `divq`；Meridian 钟表命令预计算圆周 `sin_cos()` 表与 `gear` 齿槽增量游标。
4. **$O(N^2) \to O(N)$ 凸多边形判定**：$N > 16$ 时切换为严格转向 + 精确 2 次半平面单调跳变检查，同时保留 $O(N^2)$ 规格预言机用于 Kani 与差分验证。

---

## 4. 双平台速度性能对比（Windows 11 + WSL2）

> **一致性硬前提**：所有 benchmark 脚本均在基线与候选之间执行强制 **SHA-256** 校验——全部测试套件均实现 **100% 逐字节完全一致（Zero-Diff）**。

### 4.1 `benchmarks/box/` 核心吞吐基准（500k 几何 / 30k 内存 / 30k 文件）

原始数据：[`data/box_bench_win.json`](data/box_bench_win.json)、[`data/box_bench_wsl.json`](data/box_bench_wsl.json)（交替配对 10 轮，30,000 个异尺寸 Box 生成完全一致的 `9,100,256` 字节 OBJ，`fnv1a64 = a6341a7a82c69575`）：

| 平台 | 测试项 | 对象数 | 上游 `sculta-rattle` 中位数 | `sculta-reins` (L3+) 中位数 | **加速比** | `reins` 胜率 | 吞吐量 (`reins`) |
| :--- | :--- | ---: | ---: | ---: | ---: | :---: | ---: |
| **Windows 11** | `geometry` (几何计算) | 500,000 | 3.414 ms | **0.310 ms** | **11.01x** | 10 / 10 | 1.61B boxes/s |
| **Windows 11** | `memory` (内存 OBJ 格式化) | 30,000 | 58.135 ms | **3.730 ms** | **15.58x** | 10 / 10 | **2.44 GB/s** |
| **Windows 11** | `file` (OBJ 导出至磁盘) | 30,000 | 59.367 ms | **6.475 ms** | **9.17x** | 10 / 10 | **1.41 GB/s** |
| **WSL2 Ubuntu** | `geometry` (几何计算) | 500,000 | 2.238 ms | **0.219 ms** | **10.24x** | 10 / 10 | 2.29B boxes/s |
| **WSL2 Ubuntu** | `memory` (内存 OBJ 格式化) | 30,000 | 46.083 ms | **2.439 ms** | **18.90x** | 10 / 10 | **3.73 GB/s** |
| **WSL2 Ubuntu** | `file` (OBJ 导出至 `/tmp`) | 30,000 | 50.348 ms | **5.511 ms** | **9.14x** | 10 / 10 | **1.65 GB/s** |

---

### 4.2 官方 22 组 `cases.txt` 端到端 CLI 对比（含进程启动 + 写出完整 OBJ）

原始数据：[`data/summary_win.json`](data/summary_win.json)、[`data/summary_wsl.json`](data/summary_wsl.json)、[`data/raw_win.csv`](data/raw_win.csv)、[`data/raw_wsl.csv`](data/raw_wsl.csv)（每组 1 轮预热 + 15 轮三路顺序轮换，22/22 逐字节一致，单位 ms）：

| 用例名 | 输出大小 (WSL2) | Win 官方 | Win LTO | **Win `reins`** | Win 加速 (vs官方/LTO) | WSL2 官方 | WSL2 LTO | **WSL2 `reins`** | WSL2 加速 (vs官方/LTO) | WSL2 RSS (官方→`reins`) |
| :--- | ---: | ---: | ---: | ---: | :---: | ---: | ---: | ---: | :---: | :---: |
| `box` | 197 B | 6.201 | 6.239 | 6.364 | 0.97x / 0.98x | 0.405 | 0.390 | 0.409 | 0.99x / 0.96x | 2304 → 2304 KiB |
| `frustum` | 197 B | 6.213 | 6.093 | 6.217 | 1.00x / 0.98x | 0.395 | 0.390 | 0.403 | 0.98x / 0.97x | 2304 → 2112 KiB |
| `cylinder` | 7.8 KB | 6.133 | 6.110 | 6.356 | 0.96x / 0.96x | 0.434 | 0.426 | 0.426 | 1.02x / 1.00x | 2496 → 2304 KiB |
| `cone` | 4.1 KB | 6.163 | 6.142 | 6.280 | 0.98x / 0.98x | 0.417 | 0.405 | 0.405 | 1.03x / 1.00x | 2496 → 2496 KiB |
| `pipe` | 22.9 KB | 6.318 | 6.305 | 6.393 | 0.99x / 0.99x | 0.496 | 0.476 | 0.497 | 1.00x / 0.96x | 2496 → 2496 KiB |
| `sphere` | 159.6 KB | 6.784 | 6.689 | **6.453** | 1.05x / 1.04x | 0.913 | 0.823 | **0.663** | **1.38x / 1.24x** | 2688 → 2496 KiB |
| `torus` | 159.6 KB | 6.893 | 6.726 | **6.627** | 1.04x / 1.01x | 0.927 | 0.846 | **0.664** | **1.40x / 1.27x** | 2688 → 2496 KiB |
| `revolve` | 11.6 KB | 6.222 | 6.142 | 6.252 | 1.00x / 0.98x | 0.449 | 0.435 | **0.425** | 1.06x / 1.02x | 2496 → 2496 KiB |
| `extrude` | 158 B | 6.086 | 5.997 | 6.112 | 1.00x / 0.98x | 0.408 | 0.394 | 0.395 | 1.03x / 1.00x | 2304 → 2112 KiB |
| `sweep` | 252 B | 6.041 | 6.045 | 6.237 | 0.97x / 0.97x | 0.410 | 0.396 | 0.398 | 1.03x / 0.99x | 2304 → 2112 KiB |
| `tolerance` | 28.0 KB | 6.280 | 6.191 | 6.553 | 0.96x / 0.94x | 0.511 | 0.486 | **0.483** | 1.06x / 1.01x | 2496 → 2304 KiB |
| **`torus_hi`** | **2.73 MB** | 15.607 | 14.346 | **9.798** | **1.59x / 1.46x** | 7.594 | 6.337 | **3.801** | **2.00x / 1.67x** | 2688 → 4992 KiB |
| **`sphere_hi`** | **2.74 MB** | 15.639 | 14.331 | **10.248** | **1.53x / 1.40x** | 7.720 | 6.452 | **3.910** | **1.97x / 1.65x** | 2688 → 4992 KiB |
| `offset` | 250 B | 6.193 | 6.125 | 6.288 | 0.98x / 0.97x | 0.392 | 0.380 | 0.396 | 0.99x / 0.96x | 2304 → 2304 KiB |
| `decimals` | 191.5 KB | 6.957 | 6.741 | **6.534** | 1.06x / 1.03x | 0.999 | 0.912 | **0.702** | **1.42x / 1.30x** | 2688 → 2496 KiB |
| **`torus_md`** | 366.1 KB | 7.611 | 7.352 | **6.903** | 1.10x / 1.07x | 1.516 | 1.313 | **0.921** | **1.65x / 1.43x** | 2688 → 2688 KiB |
| **`sphere_md`** | 366.5 KB | 8.118 | 7.825 | **7.275** | 1.12x / 1.08x | 1.512 | 1.360 | **0.903** | **1.67x / 1.51x** | 2688 → 2688 KiB |
| **`cylinder_4k`** | 559.8 KB | 8.971 | 8.521 | 8.778 | 1.02x / 0.97x | 2.100 | 1.768 | **1.274** | **1.65x / 1.39x** | 2688 → 3072 KiB |
| `cone_1k` | 71.2 KB | 6.796 | 6.576 | 6.631 | 1.02x / 0.99x | 0.679 | 0.628 | **0.603** | 1.13x / 1.04x | 2688 → 2688 KiB |
| **`pipe_2k`** | 528.9 KB | 8.204 | 8.042 | **7.700** | 1.07x / 1.04x | 2.081 | 1.738 | **1.230** | **1.69x / 1.41x** | 2688 → 2880 KiB |
| `revolve_1k` | 202.8 KB | 6.907 | 6.717 | 6.811 | 1.01x / 0.99x | 1.078 | 0.950 | **0.778** | **1.39x / 1.22x** | 2688 → 2496 KiB |
| `ring_512x4` | 142.8 KB | 6.679 | 6.581 | 6.681 | 1.00x / 0.98x | 0.877 | 0.811 | **0.662** | **1.32x / 1.22x** | 2688 → 2496 KiB |
| **22 组中位数之和** | — | **167.013** | **161.834** | **153.490** | **1.09x / 1.05x** | **32.313** | **28.117** | **20.348** | **1.59x / 1.38x** | — |

---

### 4.3 Meridian 01 钟表重型网格 7 组对比（`horology.inc` 全模块）

| 钟表模块用例 | 输出大小 | Win 官方 | Win LTO | **Win `reins`** | Win 加速 (vs官方/LTO) | WSL2 官方 | WSL2 LTO | **WSL2 `reins`** | WSL2 加速 (vs官方/LTO) | WSL2 RSS (官方→`reins`) |
| :--- | ---: | ---: | ---: | ---: | :---: | ---: | ---: | ---: | :---: | :---: |
| `turn_hi` (车削表壳) | 2.98 MB | 17.270 | 16.123 | **10.646** | **1.62x / 1.51x** | 8.815 | 7.459 | **4.370** | **2.02x / 1.71x** | 2688 → 5184 KiB |
| `turn_fluted` (120 槽纹表圈) | 2.98 MB | 17.523 | 16.268 | **10.788** | **1.62x / 1.51x** | 8.976 | 7.671 | **4.269** | **2.10x / 1.80x** | 2688 → 5376 KiB |
| `rose_dial` (机刻玫瑰表盘) | 5.60 MB | 28.317 | 25.970 | **16.944** | **1.67x / 1.53x** | 17.974 | 15.726 | **9.877** | **1.82x / 1.59x** | 2688 → 7872 KiB |
| `gear_120t` (120 齿渐开线齿轮) | 2.49 MB | 16.095 | 15.295 | **10.838** | **1.49x / 1.41x** | 7.838 | 6.963 | **4.112** | **1.91x / 1.69x** | 2688 → 4992 KiB |
| `arc_spiral` (阿基米德游丝) | 3.05 MB | 18.044 | 16.683 | **11.694** | **1.54x / 1.43x** | 9.435 | 8.031 | **5.069** | **1.86x / 1.58x** | 2688 → 5376 KiB |
| `beam_bezier` (贝塞尔表桥) | 1.52 MB | 12.001 | 11.471 | **9.271** | **1.29x / 1.24x** | 4.970 | 4.332 | **2.703** | **1.84x / 1.60x** | 2688 → 3840 KiB |
| `ring_lathe` (精密表环) | 793 KB | 9.316 | 8.985 | **8.001** | **1.16x / 1.12x** | 2.833 | 2.574 | **1.597** | **1.77x / 1.61x** | 2688 → 3264 KiB |
| **钟表 7 组中位数之和** | **19.4 MB** | **118.567** | **110.797** | **78.182** | **1.52x / 1.42x** | **60.840** | **52.755** | **31.997** | **1.90x / 1.65x** | **7/7 双平台全胜** |

---

### 4.4 大网格与多边形复杂度压力测试（`512×512` + `extrude` 512~4096）

| 压力测试用例 | 输出大小 | Win 官方 / LTO → **`reins`** | Win 加速 | WSL2 官方 | WSL2 LTO | **WSL2 `reins`** | WSL2 加速 (vs官方/LTO) |
| :--- | ---: | :---: | :---: | ---: | ---: | ---: | :---: |
| `torus_512x512` (262k 顶点) | **22.85 MB** | 80.34 / 70.09 → **40.22 ms** | **2.00x / 1.74x** | 58.913 | 48.851 | **29.754 ms** | **1.98x / 1.64x** |
| `sphere_512x512` (262k 顶点) | **22.74 MB** | 79.40 / 69.33 → **39.10 ms** | **2.03x / 1.77x** | 58.163 | 47.546 | **29.418 ms** | **1.98x / 1.62x** |
| `cylinder_64k` (截断至 4096 段) | 562.8 KB | 8.41 / 8.18 → 8.53 ms | 0.99x / 0.96x | 2.160 | 1.792 | **1.259 ms** | **1.72x / 1.42x** |
| `extrude_512` (512 边形拉伸) | 43.5 KB | 14.13 / 13.89 → 14.21 ms | 0.99x / 0.98x | 1.139 | 1.112 | **0.682 ms** | **1.67x / 1.63x** |
| `extrude_1024` (1024 边形拉伸) | 92.5 KB | 22.79 / 22.68 → **21.23 ms** | **1.07x / 1.07x** | 2.734 | 2.684 | **0.909 ms** | **3.01x / 2.95x** |
| `extrude_2048` (2048 边形拉伸) | 189.6 KB | *(超 Win 32KB argv 上限)* | — | 8.463 | 8.332 | **1.349 ms** | **6.27x / 6.18x** |
| **`extrude_4096` (4096 边形拉伸)** | **383.8 KB** | *(超 Win 32KB argv 上限)* | — | **30.838** | **29.662** | **2.263 ms** | **13.63x / 13.11x** |

---

### 4.5 实机建模对比：12 部件 Meridian 精密机械腕表总成（176,220 三角面）

原始数据：[`data/watch_demo_bench_win.json`](data/watch_demo_bench_win.json)、[`data/watch_demo_bench_wsl.json`](data/watch_demo_bench_wsl.json)；离线交互 3D 预览：[`demo/meridian_watch_3d.html`](demo/meridian_watch_3d.html)；构建脚本：[`scripts/build_demo_watch.py`](scripts/build_demo_watch.py)。

该实际工程由 12 个精密零件装配而成（88,122 顶点 / 176,220 三角面 / 7.03 MB 原始 OBJ），1 轮预热 + 9 轮三路顺序轮换，**12/12 逐字节 SHA-256 一致**：

| 部件 | OBJ 大小 | Win 官方 / LTO → **`reins`** (ms) | WSL2 官方 | WSL2 LTO | **WSL2 `reins`** | WSL2 加速 (vs官方/LTO) |
| :--- | ---: | :---: | ---: | ---: | ---: | :---: |
| `fluted_bezel` (36 槽纹表圈) | 1.67 MB | 13.55 / 12.86 → **9.83** | 5.968 | 5.096 | **3.031** | **1.97x / 1.68x** |
| `hairspring` (阿基米德游丝) | 1.53 MB | 12.84 / 12.42 → **10.05** | 5.195 | 4.582 | **2.991** | **1.74x / 1.53x** |
| `rose_dial` (机刻玫瑰表盘) | 1.39 MB | 12.77 / 12.39 → **10.03** | 5.125 | 4.552 | **2.922** | **1.75x / 1.56x** |
| `inner_ring` (玫瑰金内圈) | 744 KB | 9.81 / 9.79 → **8.48** | 2.972 | 2.568 | **1.865** | **1.59x / 1.38x** |
| `bridge` (贝塞尔表桥) | 742 KB | 10.33 / 10.09 → **8.79** | 3.340 | 3.041 | **2.006** | **1.66x / 1.52x** |
| `main_gear` (36 齿主轮) | 431 KB | 9.04 / 8.84 → **8.36** | 2.334 | 2.162 | **1.469** | **1.59x / 1.47x** |
| `pinion_gear` (18 齿小轮) | 236 KB | 8.18 / 8.00 → **7.85** | 1.516 | 1.253 | **1.138** | **1.33x / 1.10x** |
| `ruby_jewel` (红宝石轴承) | 164 KB | 7.56 / 7.46 → **7.45** | 1.169 | 1.012 | **0.921** | **1.27x / 1.10x** |
| `case_mid` (表壳中框) | 64 KB | 7.45 / 7.31 → 7.62 | 0.847 | 0.758 | 0.852 | 0.99x / 0.89x |
| `case_back` (斜切表底) | 34 KB | 7.13 / 7.22 → 7.59 | 0.724 | 0.727 | 0.731 | 0.99x / 0.99x |
| `crown` (三点位表冠) | 17 KB | 7.07 / 7.01 → 7.56 | 0.723 | 0.745 | **0.716** | 1.01x / 1.04x |
| `sword_hand` (拉伸指针) | 192 B | 7.35 / 7.27 → 7.45 | 1.068 | 1.000 | 1.172 | 0.91x / 0.85x |
| **12 部件合计** | **7.03 MB** | **113.80 / 112.53 → 101.34** (`1.12x/1.11x`) | **31.266** | **28.125** | **19.541** | **1.60x / 1.44x** |

---

### 4.6 大尺度低方差压测：10 部件超复杂 651 万面总成（239.87 MiB OBJ）

原始数据：[`data/ultra_complex_win.json`](data/ultra_complex_win.json)、[`data/ultra_complex_wsl.json`](data/ultra_complex_wsl.json)；脚本：[`scripts/bench_ultra_complex.py`](scripts/bench_ultra_complex.py)。

为消除短耗时测试的进程启动底噪与计时抖动，构建 10 部件超密总成（~326 万顶点 / ~651 万三角面 / **239.87 MiB** OBJ），将单次构建拉长至 **0.4–1.0 秒**，执行 **1 轮预热 + 7 轮三路顺序轮换**，**10/10 部件全量 SHA-256 逐字节一致**：

| 平台 | `sculta-rattle` (官方 `-O`) | `sculta-rattle` (同参数 LTO) | **`sculta-reins` (L3+ 零检查)** | **净加速比 (vs官方/LTO)** | `reins` 吞吐量 | 胜率 |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| **Windows 11**（NTFS 写盘） | **944.00 ms** (`CV 0.3%`, `941.2–949.9`) | **844.96 ms** (`CV 0.4%`, `839.8–848.4`) | **479.19 ms** (`CV 2.3%`, `472.1–504.7`) | **1.97x / 1.76x** | **500.6 MiB/s** | **7/7 轮<br>10/10 部件** |
| **WSL2 Ubuntu**（`meter` + `/tmp`） | **760.73 ms** (`CV 1.1%`, `741.1–765.1`) | **637.23 ms** (`CV 2.3%`, `620.5–660.8`) | **428.01 ms** (`CV 3.6%`, `399.3–441.9`) | **1.78x / 1.49x** | **560.4 MiB/s** | **7/7 轮<br>10/10 部件** |

逐部件明细（中位数 ms）：

| 部件（规模） | OBJ 体积 | Win 官方 → LTO → **`reins`** | Win 加速 | WSL2 官方 → LTO → **`reins`** | WSL2 加速 | WSL2 峰值 RSS (官方→`reins`) |
| :--- | ---: | :---: | :---: | :---: | :---: | :---: |
| `torus_1024x512` (524k 顶点) | 44.50 MiB | 152.55 → 132.25 → **74.63** | **2.04x / 1.77x** | 114.67 → 94.43 → **65.06** | **1.76x / 1.45x** | 2.6 → 46.9 MiB |
| `sphere_1024x512` (523k 顶点) | 43.78 MiB | 150.07 → 131.11 → **73.57** | **2.04x / 1.78x** | 126.67 → 104.67 → **67.19** | **1.89x / 1.56x** | 2.6 → 46.1 MiB |
| `rose_1024x256` (526k 顶点) | 22.07 MiB | 92.86 → 84.69 → **49.41** | **1.88x / 1.71x** | 83.42 → 72.86 → **49.70** | **1.68x / 1.47x** | 2.6 → 24.4 MiB |
| `turn_4096x16` (279k 顶点) | 22.93 MiB | 89.09 → 80.71 → **40.29** | **2.21x / 2.00x** | 71.49 → 61.55 → **37.51** | **1.91x / 1.64x** | 2.6 → 25.3 MiB |
| `gear_240t_q64` (257k 顶点) | 18.34 MiB | 77.56 → 70.61 → **38.84** | **2.00x / 1.82x** | 63.75 → 54.40 → **33.53** | **1.90x / 1.62x** | 2.6 → 21.9 MiB |
| `arc_4096x16` (279k 顶点) | 23.46 MiB | 91.64 → 84.22 → **49.48** | **1.85x / 1.70x** | 74.74 → 65.92 → **42.18** | **1.77x / 1.56x** | 2.6 → 25.7 MiB |
| `beam_4096x16` (279k 顶点) | 23.11 MiB | 93.42 → 85.80 → **48.06** | **1.94x / 1.79x** | 76.26 → 66.46 → **43.63** | **1.75x / 1.52x** | 2.6 → 25.3 MiB |
| `revolve_2048x128` (262k 顶点) | 19.11 MiB | 77.65 → 67.01 → **35.46** | **2.19x / 1.89x** | 65.39 → 48.88 → **34.28** | **1.91x / 1.43x** | 2.6 → 21.6 MiB |
| `ring_8192x32` (262k 顶点) | 18.91 MiB | 79.64 → 72.28 → **37.81** | **2.11x / 1.91x** | 61.56 → 54.04 → **31.48** | **1.96x / 1.72x** | 2.6 → 21.4 MiB |
| `sweep_128x512` (66k 顶点) | 3.66 MiB | 34.35 → 31.82 → **26.04** | **1.32x / 1.22x** | 21.45 → 16.01 → **12.71** | **1.69x / 1.26x** | 2.4 → 6.0 MiB |
| **10 部件总计（651 万面）** | **239.87 MiB** | **944.00 → 844.96 → 479.19** | **1.97x / 1.76x** | **760.73 → 637.23 → 428.01** | **1.78x / 1.49x** | — |

---

### 4.7 10 GB 级（10.15 GiB / 10.90 GB）双平台极限稳态对比报告

原始数据：[`data/bench_10gb_win.json`](data/bench_10gb_win.json)、[`data/bench_10gb_wsl.json`](data/bench_10gb_wsl.json)；压测脚本：[`scripts/bench_10gb.py`](scripts/bench_10gb.py)。

为了在完全消除冷启动、计时抖动和 L3 缓存效应的**十秒至分钟级超大规模稳态**下检验两者真实差距（并同时检验大内存与磁盘持久化边界），构造了 **3 批次 × 8 类满预算/满精度重型零件 = 24 个超大零件、总输出 `10.152 GiB`（`10.900 GB`、约 1.33 亿顶点 / 2.66 亿三角面）** 的连续工作负载（所有 8 类单件 158–747 MiB 模板均已通过 3 路全量 SHA-256 逐字节一致校验）：

#### （1）10.15 GiB 双平台总耗时与吞吐量对比

| 测试平台与模式 | `sculta-rattle` 官方 (`-O`) | `sculta-rattle` LTO 控制组 | **`sculta-reins` (L3+ 零检查)** | **加速比 (vs官方/LTO)** | `reins` 吞吐量 |
| :--- | :---: | :---: | :---: | :---: | ---: |
| **Win 11 · 10.15 GiB 纯计算 (`NUL`, 3 轮交替)** | **31.56 s** (`CV 0.04%`) | **27.37 s** (`CV 0.02%`) | **12.27 s** (`CV 0.13%`) | **2.57x / 2.23x** | **847.0 MiB/s** |
| **WSL2 · 10.15 GiB 纯计算 (`/dev/null`, 3 轮交替)** | **24.35 s** (`CV 0.04%`) | **19.79 s** (`CV 0.20%`) | **11.07 s** (`CV 0.15%`) | **2.20x / 1.79x** | **938.8 MiB/s** |
| **WSL2 · 10.15 GiB 真实 ext4 写盘（页缓存）** | 28.81 s | 23.65 s | **16.96 s** | **1.70x / 1.39x** | **612.9 MiB/s** |
| **Win 11 · 10.15 GiB 真实 NTFS 写盘 / `+fsync`** | 34.96 s / 37.79 s | 31.03 s / 43.62 s | 42.89 s / 44.06 s *(排第 3 撞 SLC 墙)* | 0.82x / 0.86x *(磁盘饱和)* | 235.9 MiB/s |
| **WSL2 · 10.15 GiB 真实 ext4 `+fsync` 落盘** | 31.49 s *(fsync 2.7s)* | 74.42 s *(fsync 50.8s)* | 88.34 s *(fsync 71.4s)* | *(VHDX/SSD 持久化墙)* | 117.7 MiB/s |

#### （2）8 类满预算/满精度单件明细（单件最高 747.2 MiB / 839 万顶点，纯计算中位数 ms）

| 满上限零件模板 | 单件体积 | Win 官方 / LTO → **`reins`** | Win 加速 | WSL2 官方 / LTO → **`reins`** | WSL2 加速 | WSL2 `reins` 吞吐 | WSL2 Peak RSS (官方→`reins`) |
| :--- | ---: | :---: | :---: | :---: | :---: | ---: | :---: |
| `torus_max_8.4M` (4096×2048) | **747.2 MiB** | 2070 / 1738 → **756.5 ms** | **2.74x / 2.30x** | 1606 / 1264 → **747.0 ms** | **2.15x / 1.69x** | **1,000.3 MiB/s** | 2.6 → **749.6 MiB** |
| `sphere_max_8.4M` (4096×2047) | **735.3 MiB** | 2058 / 1718 → **757.4 ms** | **2.72x / 2.27x** | 1583 / 1252 → **667.2 ms** | **2.37x / 1.88x** | **1,102.0 MiB/s** | 2.6 → **737.8 MiB** |
| `rose_max_8.4M` (4096×1023) | **369.7 MiB** | 1229 / 1093 → **554.4 ms** | **2.22x / 1.97x** | 968 / 812 → **456.7 ms** | **2.12x / 1.78x** | 809.5 MiB/s | 2.6 → 372.2 MiB |
| `turn_max_4.3M` (16384×64) | **373.6 MiB** | 1143 / 1008 → **401.6 ms** | **2.85x / 2.51x** | 861 / 713 → **341.7 ms** | **2.52x / 2.09x** | **1,093.4 MiB/s** | 2.6 → 376.3 MiB |
| `arc_max_4.3M` (32768×32) | **383.9 MiB** | 1207 / 1080 → **520.7 ms** | **2.32x / 2.07x** | 949 / 795 → **437.0 ms** | **2.17x / 1.82x** | 878.5 MiB/s | 2.6 → 385.9 MiB |
| `beam_max_4.3M` (32768×32) | **377.7 MiB** | 1234 / 1108 → **524.8 ms** | **2.35x / 2.11x** | 947 / 797 → **538.3 ms** | **1.76x / 1.48x** | 701.7 MiB/s | 2.6 → 380.1 MiB |
| `ring_max_4.2M` (16384×256) | **319.4 MiB** | 1069 / 952 → **395.4 ms** | **2.70x / 2.41x** | 814 / 681 → **330.2 ms** | **2.46x / 2.06x** | 967.3 MiB/s | 2.6 → 322.3 MiB |
| `revolve_max_2.1M` (4096×512) | **158.0 MiB** | 507 / 421 → **173.8 ms** | **2.92x / 2.42x** | 400 / 299 → **158.3 ms** | **2.53x / 1.89x** | **998.6 MiB/s** | 2.6 → 160.5 MiB |

#### （3）10 GB 级实验揭示的 3 条关键系统级结论（诚实呈现）

1. **计算与格式化吞吐达到单核 ~1 GiB/s，离散度几乎为零（CV 0.02%–0.20%）**：在持续 30.5 GiB 的交替运行中，`sculta-reins` 没有任何降频或退化，Windows 11 稳定快 **2.57x / 2.23x（847 MiB/s）**，WSL2 稳定快 **2.20x / 1.79x（939 MiB/s）**，`sphere_max`、`turn_max`、`torus_max` 单核文本 OBJ 生成全部突破 **1,000 MiB/s**。
2. **10 GB 实体落盘暴露了真实 SSD SLC 缓存墙与“整块缓冲 vs 流式重叠”差异**：
   - 在单轮连续写入 `3 × 10.15 GiB = 30.45 GiB` 实体文件的顺序测试中，排第 1 的 `official` 独占了空的 SSD SLC 写缓存（`fsync` 仅 2.7–2.8 s）；排第 2 的 `lto` 写到 ~15–20 GiB 撞上 SLC 耗尽，`fsync` 飙升至 12.6 s（Win）/ 50.8 s（WSL2 VHDX）；排第 3 的 `reins` 完全落入消费级 SSD 的 TLC 物理写回瓶颈（Win ~236 MiB/s，与 `lto` 的 238 MiB/s 完全重合）。
   - 更重要的是：**当存储带宽成为硬瓶颈时，上游 64 KiB 流式写出可以让 OS 后台回写与 CPU 计算并行重叠（`max(CPU, Disk)`），而 `sculta-reins` 当前的单件整块缓冲会把 `CPU + 单次 747 MiB write_all` 串行化**。
3. **Peak RSS 精确贴合 1.003× 输出大小**：在 747.2 MiB 满预算单件上，`sculta-reins` 峰值 RSS 为 **749.6 MiB**（无额外内存浪费），而上游流式 `BufWriter` 恒定 **2.6 MiB**。这也指明了下一步最明确的工程演进方向：在 `sculta-kernel` 中引入**固定 256 KiB–1 MiB 环形 `ProvedBuf<u8>` 分块冲刷**，即可在保持 100% L3+ 零边界检查与 ~1 GiB/s 计算吞吐的同时，将 Peak RSS 压回 ~3 MiB 并在重度落盘场景下恢复 CPU/I/O 并行重叠。

---

### 4.8 内存占用（Peak RSS）与二进制体积权衡（汇总）

1. **Peak RSS 内存权衡**：上游使用固定 64 KiB `BufWriter` 流式写出，峰值 RSS 始终稳定在 **2.3–3.1 MiB**；`sculta-reins` 当前为了单次 `ensure_spare` + 全程零扩容/零边界检查 + 单次 `write_all`，整块缓冲输出（峰值 RSS 约 `2.1 MiB + 1.05 × 输出大小`，44.5 MiB 网格时为 **46.9 MiB**）。未来若面向 GB 级网格，可改为按环分块冲刷固定容量 `ProvedBuf<u8>`，兼得 O(1) 内存与零边界检查速度。
2. **Release 二进制体积对比**：

| 可执行文件 | Windows 11 (`.exe`) | WSL2 未 strip | WSL2 `strip` 后 |
| :--- | ---: | ---: | ---: |
| `sculta-rattle-official` | 217,088 B (212 KiB) | 4,701,072 B (4.48 MiB) | 413,896 B (404 KiB) |
| `sculta-rattle-lto` | 207,872 B (203 KiB) | 2,153,504 B (2.05 MiB) | 366,408 B (358 KiB) |
| **`sculta-reins`**（含 Dragonbox 表 + L2/L3 内核） | **219,136 B (214 KiB)** | **460,104 B (449 KiB)** | **383,392 B (374 KiB)** |
| `sculta-horology-official` | 209,920 B (205 KiB) | 4,690,328 B (4.47 MiB) | 411,016 B (401 KiB) |
| `sculta-horology-lto` | 199,168 B (195 KiB) | 2,132,936 B (2.03 MiB) | 362,432 B (354 KiB) |
| **`sculta-horology-reins`** | **204,288 B (200 KiB)** | **444,608 B (434 KiB)** | **368,976 B (360 KiB)** |

---

## 5. 代码质量、形式化验证与 Release 汇编对比

### 5.1 全维度工程质量与证明矩阵

| 质量与安全指标 | `sculta-rattle` (`main.rt` + `horology.inc`) | `sculta-reins` (L0–L3+) | 原始日志 |
| :--- | :---: | :---: | :--- |
| **L0 严格 Clippy 错误数（30 项 `forbid`）** | **217 处错误** + 5 警告 | **0 处错误，0 警告** | [`upstream-sculta-l0-clippy.log`](logs/upstream-sculta-l0-clippy.log)、[`upstream-horology-l0-clippy.log`](logs/upstream-horology-l0-clippy.log) |
| **AST 反作弊审计** | 无治理 | **19 个 Rust 文件 0 次绕过** | [`reins-verify-win.log`](logs/reins-verify-win.log)、[`reins-verify-wsl.log`](logs/reins-verify-wsl.log) |
| **显式 `.unwrap()` / 业务层 `unsafe`** | 15 处 `.unwrap()` / 0 `unsafe` | **0 `.unwrap()` / 0 `unsafe`**（仅锁定 TCB `reins-proved-ops`） | — |
| **Release x86-64 汇编 `panic_bounds_check`** | **9** (`main.rt`) / **15** (`horology.inc`) | **0** (`sculta-kernel`) | [`asm-audit.txt`](logs/asm-audit.txt) |
| **Release x86-64 汇编 `unwrap_failed` / `core::fmt`** | **15/12** / **88/90** | **0 / 0** (`sculta-kernel`) | [`asm-audit.txt`](logs/asm-audit.txt) |
| **L1 源码覆盖率 (`cargo-llvm-cov`)** | 未强制 | `sculta-reins` **90.3%/83.1%**；`sculta-parse` **95.4%/95.4%**；`sculta-kernel` **96.2%/95.9%** | [`reins-coverage-wsl.log`](logs/reins-coverage-wsl.log) |
| **L1 变异测试 (`cargo-mutants`, `sculta-parse`)** | 无 | **251 个非 spec 变异体：82.8% 击杀率**（206 击杀 + 1 超时 / 250 有效） | [`reins-mutants-parse-clean-wsl.log`](logs/reins-mutants-parse-clean-wsl.log) |
| **L2 Kani 合约与有界模型检测** | 无 | **13/13 `pub fn` (100%)，13/13 Harness VERIFIED** | [`reins-kani-wsl.log`](logs/reins-kani-wsl.log) |
| **L3+ Verus 无界演绎证明 (`--no-cheating`)** | ARM64 原生版为 `--unproved` | **20/20 `pub fn`、22 `spec fn`、13 `proof fn` — 155 verified, 0 errors** | [`reins-verus-win.log`](logs/reins-verus-win.log) |
| **源码规模（维护成本诚实对比）** | 615 行 | 6,652 行（含 1,330 行 Dragonbox 表、~1,200 行规格/证明与 547 行测试） | — |

### 5.2 形式化验证在开发过程中真实拦截的 3 类缺陷

1. **L2 Kani CBMC 拦截符号浮点 `NaN` 传播缺陷**：在全符号 `f64` 探索中构造出极端大数中间减法/乘法溢出致 `NaN` 绕过 `<= 0.0` 判断的反例 -> 修复为带逐级 `.is_finite()` 守卫的 `checked_cross_2d`，Kani 13/13 通过。
2. **L3 Verus Z3 拦截 2 处理论容量减法下溢边界**：`append_closed_grid_faces` 与 `append_rail_faces` 中 `usize::MAX - g_overhead - self.buf.len()` 在极端缓冲区长度下的无符号下溢 -> 补齐显式前置守卫，Verus 155/155 通过。
3. **L1 `cargo-mutants` 拦截单测参数序盲区**：捕获 `validate_horology_grid_budget(n, rows)` 边界与多参 `NaN` 漏测 -> 补齐边界用例后击杀率由 79.6% 提升至 82.8%。

---

## 6. 实测 Bug 与崩溃探针对比（上游 6/6 复现 vs `sculta-reins` 0/6）

原始数据：[`data/bug_probes_win.json`](data/bug_probes_win.json)、[`data/bug_probes_wsl.json`](data/bug_probes_wsl.json)；脚本：[`scripts/bug_probes.py`](scripts/bug_probes.py)。

| # | 探针场景 | 缺陷类型 | `sculta-rattle` 实测结果 | `sculta-reins` 实测结果 |
| :---: | :--- | :--- | :--- | :--- |
| **1** | 管道提前关闭（`torus 8 2 256 128` 输出至 64 B 后关闭的管道） | **Panic 崩溃** | **Win & WSL2 均 PANIC (`exit 101`)**：`BrokenPipe` `.unwrap()` | **优雅退出 (`exit 0`，空 stderr)** |
| **2** | Horology 非数字参数（`turn 64 4 abc ...`） | **Panic 崩溃** | **Win & WSL2 均 PANIC (`exit 101`)**：`ParseFloatError` `.unwrap()` | **干净报错退出 (`exit 2`)** |
| **3** | Linux 非 UTF-8 命令行参数（`b"\xff"`） | **Panic 崩溃** | **WSL2 PANIC (`exit 101`)**：`env::args()` `.unwrap()` | **干净输出用法退出 (`exit 2`)** |
| **4** | 负数表圈齿数（`turn ... -5 0.4`） | **静默损坏几何** | **`exit 0`** 输出 37.9 KB 光面错误表圈（`-5.0 as usize == 0`） | **拒绝 (`exit 2`，0 B 输出)** |
| **5** | 小数表圈齿数（`turn ... 3.9 0.4`） | **静默参数截断** | **`exit 0`** 静默截断为 `3` 齿输出错误表圈 | **拒绝 (`exit 2`，0 B 输出)** |
| **6** | 负雕刻深度（`rose ... -0.5 12 6`） | **静默反转浮雕** | **`exit 0`** 静默输出 36.5 KB 浮雕反转错误表盘 | **拒绝 (`exit 2`，0 B 输出)** |

---

## 7. 原始数据、脚本与交互预览索引

- **原始基准 JSON/CSV**：[`docs/data/`](data/)
- **形式化证明、覆盖率、变异与汇编日志**：[`docs/logs/`](logs/)
- **复现与压测脚本**：[`docs/scripts/`](scripts/)
- **12 部件实机腕表离线 3D WebGL 预览**：[`docs/demo/meridian_watch_3d.html`](demo/meridian_watch_3d.html)（下载后本地浏览器直接双击打开即可交互旋转、分解视图、切换线框）
