"""10 GB-scale (>10.0 GiB / >10.74 GB) cross-platform performance comparison
between `sculta-rattle` (official & LTO-matched) and `sculta-reins` (L3+ Verus
zero-bounds-check).

Measures TWO complementary 10+ GiB modes using real CLI binaries:
  1. `sink` mode (stdout -> NUL / /dev/null): isolates pure CPU geometry +
     OBJ formatting + write-syscall throughput at 10+ GiB steady-state scale
     (3 alternating paired rounds = >30 GiB per variant for low-variance stats).
  2. `disk` mode (real 10+ GiB `.obj` files materialized simultaneously on disk
     before cleanup): captures real OS page-cache, dirty-writeback, and SSD
     export behavior (reporting both write time and fsync-inclusive time).

Also verifies 100% byte-for-byte SHA-256 identity across all 8 max-ceiling
part templates (each up to Sculta's hard 8,388,608-vertex ceiling, ~370-760 MiB
per part) and records exact Peak RSS on WSL2 via upstream `meter`.
"""
from __future__ import annotations

import argparse
import ctypes
import hashlib
import json
import math
import os
import shutil
import statistics
import subprocess
import time
from pathlib import Path


def pin_to_cpu(cpu: int) -> None:
    if os.name != "nt":
        avail = sorted(os.sched_getaffinity(0))
        os.sched_setaffinity(0, {cpu if cpu in avail else avail[0]})
        return
    k32 = ctypes.WinDLL("kernel32", use_last_error=True)
    k32.GetCurrentProcess.restype = ctypes.c_void_p
    k32.SetProcessAffinityMask.argtypes = [ctypes.c_void_p, ctypes.c_size_t]
    k32.SetProcessAffinityMask.restype = ctypes.c_int
    k32.SetProcessAffinityMask(k32.GetCurrentProcess(), 1 << cpu)


def build_max_parts(batch_idx: int = 0) -> list[tuple[str, str, str, list[str]]]:
    """8 diverse max-ceiling 3D modeling parts (~3.7 GiB total per batch).
    Small deterministic per-batch dimension jitter prevents trivial identical-file caching.
    """
    j = batch_idx * 0.07
    # 512-point open revolve profile (4096 * 512 = 2,097,154 verts; ~190 MiB; ~9 KB argv)
    rev_args = ["revolve", "4096"]
    for i in range(512):
        t = i / 511.0
        z = (40.0 + j) * t
        r = 6.0 + 3.2 * math.sin(math.pi * t) + 1.1 * math.sin(5.0 * math.pi * t) + 0.05 * j
        rev_args.append(f"{r:.4f}")
        rev_args.append(f"{z:.4f}")

    # 256-point closed stepped case profile for horology `ring` (16384 * 256 = 4,194,304 verts; ~370 MiB; ~4.5 KB argv)
    ring_args = ["ring", "16384"]
    for i in range(256):
        a = math.tau * i / 256.0
        r = 16.5 + j + 2.2 * math.cos(a) + 0.35 * math.cos(3.0 * a)
        z = 2.0 + 1.8 * math.sin(a) + 0.25 * math.sin(2.0 * a)
        ring_args.append(f"{r:.4f}")
        ring_args.append(f"{z:.4f}")

    return [
        (
            "torus_max_8.4M", "cli", "满预算圆环 (4096×2048 = 8.39M 顶点)",
            ["torus", f"{15.3 + j:.3f}", "0.58", "4096", "2048"],
        ),
        (
            "sphere_max_8.4M", "cli", "满预算球体 (4096×2047 = 8.38M 顶点)",
            ["sphere", f"{10.0 + j:.3f}", "4096", "2047"],
        ),
        (
            "rose_max_8.4M", "horo", "满预算机刻表盘 (4096×1023 = 8.39M 顶点)",
            ["rose", "4096", "1023", f"{15.0 + j:.3f}", "2.0", "0.80", "0.28", "64", "24"],
        ),
        (
            "turn_max_4.3M", "horo", "满精度槽纹表圈 (16384×64 = 4.26M 顶点)",
            ["turn", "16384", "64", f"{18.6 + j:.3f}", "15.0", "2.2", "0.32", "180", "0.34"],
        ),
        (
            "arc_max_4.3M", "horo", "满精度阿基米德游丝 (32768×32 = 4.33M 顶点)",
            ["arc", "32768", "32", "0.12", "1.2", f"{8.5 + j:.3f}", "0.0", "50.26548", "0.32", "0.26"],
        ),
        (
            "beam_max_4.3M", "horo", "满精度贝塞尔表桥 (32768×32 = 4.33M 顶点)",
            [
                "beam", "32768", "32", "0.10",
                "-12.5", "-4.2", "3.4",
                "-4.2", "1.9", f"{4.3 + j:.3f}",
                "4.6", "-1.8", "4.35",
                "12.2", "3.6", "3.4",
                "1.45", "1.05", "0.85", "1.05", "0.80", "0.70",
            ],
        ),
        (
            "ring_max_4.2M", "horo", "256 截面车削表环 (16384×256 = 4.19M 顶点)",
            ring_args,
        ),
        (
            "revolve_max_2.1M", "cli", "512 段旋转雕塑柱 (4096×512 = 2.10M 顶点)",
            rev_args,
        ),
    ]


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        while True:
            buf = f.read(4 << 20)
            if not buf:
                break
            h.update(buf)
    return h.hexdigest()


def run_to_file(exe: Path, args: list[str], out_path: Path, meter: Path | None, do_fsync: bool) -> tuple[float, float, int, int]:
    """Returns (write_ms, fsync_ms, bytes, maxrss_kib)."""
    if meter is not None:
        p = subprocess.run([str(meter), str(out_path), str(exe), *args], capture_output=True, text=True, check=True)
        wall_ns, maxrss, _cpu_us = map(int, p.stdout.strip().split())
        fsync_ms = 0.0
        if do_fsync:
            t1 = time.perf_counter_ns()
            fd = os.open(str(out_path), os.O_RDONLY)
            try:
                os.fsync(fd)
            finally:
                os.close(fd)
            fsync_ms = (time.perf_counter_ns() - t1) / 1e6
        return wall_ns / 1e6, fsync_ms, out_path.stat().st_size, maxrss

    t0 = time.perf_counter_ns()
    with out_path.open("wb") as fh:
        subprocess.run([str(exe), *args], stdout=fh, stderr=subprocess.PIPE, check=True)
        write_ms = (time.perf_counter_ns() - t0) / 1e6
        fsync_ms = 0.0
        if do_fsync:
            t1 = time.perf_counter_ns()
            fh.flush()
            os.fsync(fh.fileno())
            fsync_ms = (time.perf_counter_ns() - t1) / 1e6
    return write_ms, fsync_ms, out_path.stat().st_size, 0


def run_to_sink(exe: Path, args: list[str], meter: Path | None) -> tuple[float, int]:
    """Pipes stdout directly to NUL / /dev/null. Returns (wall_ms, maxrss_kib)."""
    sink = "NUL" if os.name == "nt" else "/dev/null"
    if meter is not None:
        p = subprocess.run([str(meter), sink, str(exe), *args], capture_output=True, text=True, check=True)
        wall_ns, maxrss, _cpu_us = map(int, p.stdout.strip().split())
        return wall_ns / 1e6, maxrss

    with open(os.devnull, "wb") as devnull:
        t0 = time.perf_counter_ns()
        subprocess.run([str(exe), *args], stdout=devnull, stderr=subprocess.PIPE, check=True)
        wall_ns = time.perf_counter_ns() - t0
    return wall_ns / 1e6, 0


def stats(xs: list[float]) -> dict[str, float]:
    med = statistics.median(xs)
    mean = statistics.mean(xs)
    sd = statistics.stdev(xs) if len(xs) > 1 else 0.0
    cv = (sd / mean * 100.0) if mean > 0 else 0.0
    return {
        "median_s": round(med, 3),
        "mean_s": round(mean, 3),
        "stdev_s": round(sd, 3),
        "cv_pct": round(cv, 2),
        "min_s": round(min(xs), 3),
        "max_s": round(max(xs), 3),
    }


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--tag", required=True)
    ap.add_argument("--off-cli", type=Path, required=True)
    ap.add_argument("--off-horo", type=Path, required=True)
    ap.add_argument("--lto-cli", type=Path, required=True)
    ap.add_argument("--lto-horo", type=Path, required=True)
    ap.add_argument("--reins-cli", type=Path, required=True)
    ap.add_argument("--reins-horo", type=Path, required=True)
    ap.add_argument("--meter", type=Path, default=None)
    ap.add_argument("--work-dir", type=Path, required=True)
    ap.add_argument("--batches", type=int, default=3, help="Number of 8-part max-ceiling batches per 10GB+ run (3 => ~10.8 GiB)")
    ap.add_argument("--sink-rounds", type=int, default=3)
    ap.add_argument("--disk-rounds", type=int, default=1)
    ap.add_argument("--cpu", type=int, default=2)
    ap.add_argument("--smoke", action="store_true")
    ap.add_argument("--out-json", type=Path, required=True)
    args = ap.parse_args()

    pin_to_cpu(args.cpu)
    args.work_dir.mkdir(parents=True, exist_ok=True)

    variants = [
        ("official", {"cli": args.off_cli, "horo": args.off_horo}),
        ("lto",      {"cli": args.lto_cli, "horo": args.lto_horo}),
        ("reins",    {"cli": args.reins_cli, "horo": args.reins_horo}),
    ]

    # Phase 0: Verify 8/8 max-ceiling part templates byte-for-byte SHA-256 identity & record sizes + peak RSS
    print(f"[{args.tag}] Phase 0: Validating 8 max-ceiling templates (byte-for-byte SHA-256)...", flush=True)
    template_parts = build_max_parts(0)
    part_meta: list[dict] = []
    batch0_bytes = 0
    tmp_check = args.work_dir / f"check_{args.tag}.obj"
    for pid, kind, desc, cmd_args in template_parts:
        shas = {}
        sizes = {}
        rss_map = {}
        times_map = {}
        for vname, bins in variants:
            w_ms, _, sz, rss = run_to_file(bins[kind], cmd_args, tmp_check, args.meter, do_fsync=False)
            shas[vname] = sha256_file(tmp_check)
            sizes[vname] = sz
            rss_map[vname] = rss
            times_map[vname] = round(w_ms, 2)
        if not (shas["official"] == shas["lto"] == shas["reins"] and sizes["official"] == sizes["lto"] == sizes["reins"]):
            raise RuntimeError(f"SHA-256 mismatch on max template {pid}!")
        sz = sizes["reins"]
        batch0_bytes += sz
        part_meta.append({
            "part": pid,
            "desc": desc,
            "bytes": sz,
            "mib": round(sz / (1024 * 1024), 2),
            "sha256_prefix": shas["reins"][:16],
            "official_rss_kib": rss_map["official"],
            "reins_rss_kib": rss_map["reins"],
            "warmup_disk_ms": times_map,
        })
        print(
            f"  OK {pid:18s}: {sz/(1024*1024):6.2f} MiB | sha={shas['reins'][:12]} "
            f"| off={times_map['official']:7.1f}ms lto={times_map['lto']:7.1f}ms reins={times_map['reins']:7.1f}ms "
            f"| rss(off->reins)={rss_map['official']//1024}->{rss_map['reins']//1024} MiB",
            flush=True,
        )
    tmp_check.unlink(missing_ok=True)
    est_gib = (batch0_bytes * args.batches) / (1024 ** 3)
    print(f"[{args.tag}] 1 batch = {batch0_bytes/(1024**3):.3f} GiB; {args.batches} batches = ~{est_gib:.3f} GiB (~{batch0_bytes*args.batches/1e9:.3f} GB)", flush=True)
    if args.smoke:
        return

    all_jobs: list[tuple[int, str, str, list[str]]] = []
    for b in range(args.batches):
        for pid, kind, _desc, cmd_args in build_max_parts(b):
            all_jobs.append((b, pid, kind, cmd_args))

    # Measure exact total bytes across all batches once (from reins disk phase or compute exact via disk pass first)
    # Phase 1: 10+ GiB Pure Compute / Zero-Disk-Ceiling (`sink` mode, paired alternating rounds)
    print(f"\n[{args.tag}] Phase 1: 10+ GiB SINK mode ({args.sink_rounds} alternating rounds x {len(all_jobs)} max parts)...", flush=True)
    sink_round_s: dict[str, list[float]] = {v: [] for v, _ in variants}
    sink_part_ms: dict[str, dict[str, list[float]]] = {
        pid: {v: [] for v, _ in variants} for pid, _, _, _ in template_parts
    }
    sink_peak_rss: dict[str, int] = {v: 0 for v, _ in variants}

    for r in range(args.sink_rounds):
        order = [variants[(i + r) % 3] for i in range(3)]
        for vname, bins in order:
            tot_ms = 0.0
            for _b, pid, kind, cmd_args in all_jobs:
                ms, rss = run_to_sink(bins[kind], cmd_args, args.meter)
                tot_ms += ms
                sink_part_ms[pid][vname].append(ms)
                if rss > sink_peak_rss[vname]:
                    sink_peak_rss[vname] = rss
            sink_round_s[vname].append(tot_ms / 1000.0)
        print(
            f"  [{args.tag} sink r{r+1}/{args.sink_rounds}] "
            f"off={sink_round_s['official'][-1]:.2f}s | lto={sink_round_s['lto'][-1]:.2f}s | reins={sink_round_s['reins'][-1]:.2f}s",
            flush=True,
        )

    # Phase 2: 10+ GiB REAL DISK EXPORT (materialize all 10+ GiB files simultaneously on disk, measure write + fsync, then clean up)
    print(f"\n[{args.tag}] Phase 2: 10+ GiB REAL DISK EXPORT ({args.disk_rounds} round(s), {len(all_jobs)} files materialized on disk)...", flush=True)
    disk_write_s: dict[str, list[float]] = {v: [] for v, _ in variants}
    disk_fsync_s: dict[str, list[float]] = {v: [] for v, _ in variants}
    disk_total_s: dict[str, list[float]] = {v: [] for v, _ in variants}
    disk_total_bytes = 0

    for r in range(args.disk_rounds):
        order = [variants[(i + r) % 3] for i in range(3)]
        for vname, bins in order:
            run_dir = args.work_dir / f"disk_{args.tag}_{vname}_r{r}"
            if run_dir.exists():
                shutil.rmtree(run_dir)
            run_dir.mkdir(parents=True)
            w_tot = 0.0
            f_tot = 0.0
            b_tot = 0
            try:
                for idx, (b, pid, kind, cmd_args) in enumerate(all_jobs):
                    fp = run_dir / f"{idx:02d}_b{b}_{pid}.obj"
                    w_ms, fs_ms, sz, rss = run_to_file(bins[kind], cmd_args, fp, args.meter, do_fsync=True)
                    w_tot += w_ms
                    f_tot += fs_ms
                    b_tot += sz
                    if rss > sink_peak_rss[vname]:
                        sink_peak_rss[vname] = rss
            finally:
                shutil.rmtree(run_dir, ignore_errors=True)
            if disk_total_bytes == 0:
                disk_total_bytes = b_tot
            elif b_tot != disk_total_bytes:
                raise RuntimeError(f"10GB disk byte count mismatch: {b_tot} vs {disk_total_bytes}!")
            disk_write_s[vname].append(w_tot / 1000.0)
            disk_fsync_s[vname].append(f_tot / 1000.0)
            disk_total_s[vname].append((w_tot + f_tot) / 1000.0)
        print(
            f"  [{args.tag} disk r{r+1}/{args.disk_rounds}] ({disk_total_bytes/(1024**3):.3f} GiB = {disk_total_bytes/1e9:.3f} GB) "
            f"write: off={disk_write_s['official'][-1]:.2f}s lto={disk_write_s['lto'][-1]:.2f}s reins={disk_write_s['reins'][-1]:.2f}s | "
            f"+fsync: off={disk_total_s['official'][-1]:.2f}s lto={disk_total_s['lto'][-1]:.2f}s reins={disk_total_s['reins'][-1]:.2f}s",
            flush=True,
        )

    total_gib = disk_total_bytes / (1024 ** 3)
    total_gb_dec = disk_total_bytes / 1e9
    total_mib = disk_total_bytes / (1024 ** 2)

    s_off = stats(sink_round_s["official"])
    s_lto = stats(sink_round_s["lto"])
    s_re = stats(sink_round_s["reins"])

    dw_off = statistics.median(disk_write_s["official"])
    dw_lto = statistics.median(disk_write_s["lto"])
    dw_re = statistics.median(disk_write_s["reins"])

    dt_off = statistics.median(disk_total_s["official"])
    dt_lto = statistics.median(disk_total_s["lto"])
    dt_re = statistics.median(disk_total_s["reins"])

    # Per-part sink medians
    part_sink_rows = []
    for pm in part_meta:
        pid = pm["part"]
        mo = statistics.median(sink_part_ms[pid]["official"])
        ml = statistics.median(sink_part_ms[pid]["lto"])
        mr = statistics.median(sink_part_ms[pid]["reins"])
        part_sink_rows.append({
            **pm,
            "sink_official_ms": round(mo, 2),
            "sink_lto_ms": round(ml, 2),
            "sink_reins_ms": round(mr, 2),
            "sink_speedup_vs_official": round(mo / mr, 3),
            "sink_speedup_vs_lto": round(ml / mr, 3),
            "reins_mib_per_s": round(pm["mib"] / (mr / 1000.0), 1),
        })

    print(f"\n=== 10 GB-SCALE SUMMARY ({args.tag}: {total_gib:.3f} GiB / {total_gb_dec:.3f} GB, {len(all_jobs)} max-ceiling parts) ===")
    print(
        f"SINK ({args.sink_rounds} rounds): off={s_off['median_s']:.2f}s (CV {s_off['cv_pct']}%) | "
        f"lto={s_lto['median_s']:.2f}s (CV {s_lto['cv_pct']}%) | "
        f"reins={s_re['median_s']:.2f}s (CV {s_re['cv_pct']}%) | "
        f"speedup={s_off['median_s']/s_re['median_s']:.2f}x vs off, {s_lto['median_s']/s_re['median_s']:.2f}x vs lto | "
        f"reins={total_mib/s_re['median_s']:.1f} MiB/s"
    )
    print(
        f"DISK write:      off={dw_off:.2f}s | lto={dw_lto:.2f}s | reins={dw_re:.2f}s | "
        f"speedup={dw_off/dw_re:.2f}x vs off, {dw_lto/dw_re:.2f}x vs lto | reins={total_mib/dw_re:.1f} MiB/s"
    )
    print(
        f"DISK + fsync:    off={dt_off:.2f}s | lto={dt_lto:.2f}s | reins={dt_re:.2f}s | "
        f"speedup={dt_off/dt_re:.2f}x vs off, {dt_lto/dt_re:.2f}x vs lto | reins={total_mib/dt_re:.1f} MiB/s"
    )

    out = {
        "platform": args.tag,
        "batches": args.batches,
        "parts_per_run": len(all_jobs),
        "total_bytes": disk_total_bytes,
        "total_gib": round(total_gib, 4),
        "total_gb_decimal": round(total_gb_dec, 4),
        "byte_identical_all_templates": True,
        "peak_rss_kib": sink_peak_rss,
        "sink": {
            "rounds": args.sink_rounds,
            "official": s_off,
            "lto": s_lto,
            "reins": s_re,
            "speedup_vs_official": round(s_off["median_s"] / s_re["median_s"], 3),
            "speedup_vs_lto": round(s_lto["median_s"] / s_re["median_s"], 3),
            "reins_mib_per_s": round(total_mib / s_re["median_s"], 1),
            "official_mib_per_s": round(total_mib / s_off["median_s"], 1),
            "lto_mib_per_s": round(total_mib / s_lto["median_s"], 1),
            "samples_s": {k: [round(x, 3) for x in v] for k, v in sink_round_s.items()},
        },
        "disk": {
            "rounds": args.disk_rounds,
            "write_median_s": {"official": round(dw_off, 3), "lto": round(dw_lto, 3), "reins": round(dw_re, 3)},
            "fsync_median_s": {
                "official": round(statistics.median(disk_fsync_s["official"]), 3),
                "lto": round(statistics.median(disk_fsync_s["lto"]), 3),
                "reins": round(statistics.median(disk_fsync_s["reins"]), 3),
            },
            "total_with_fsync_s": {"official": round(dt_off, 3), "lto": round(dt_lto, 3), "reins": round(dt_re, 3)},
            "write_speedup_vs_official": round(dw_off / dw_re, 3),
            "write_speedup_vs_lto": round(dw_lto / dw_re, 3),
            "total_speedup_vs_official": round(dt_off / dt_re, 3),
            "total_speedup_vs_lto": round(dt_lto / dt_re, 3),
            "reins_write_mib_per_s": round(total_mib / dw_re, 1),
            "reins_total_mib_per_s": round(total_mib / dt_re, 1),
        },
        "part_templates": part_sink_rows,
    }
    args.out_json.write_text(json.dumps(out, ensure_ascii=False, indent=2), encoding="utf-8")


if __name__ == "__main__":
    main()
