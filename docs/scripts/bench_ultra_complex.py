"""Ultra-complex multi-part 3D CAD assembly benchmark (~3.26M vertices,
~6.51M triangles, ~293 MB OBJ per full build) across:
  1. sculta-rattle (official `rustc -O`)
  2. sculta-rattle (LTO-matched control)
  3. sculta-reins  (L0-L3+ Verus zero-check)

Designed so each full assembly run takes ~0.5 - 1.5 seconds (making process
startup overhead negligible and random jitter < 1-2%), with strict 10/10
byte-for-byte SHA-256 verification, full variance statistics (median, mean,
stddev, CV%, min, max), and WSL2 peak RSS via upstream `meter`.
"""
from __future__ import annotations

import argparse
import ctypes
import hashlib
import json
import math
import os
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


def build_parts() -> list[tuple[str, str, str, list[str]]]:
    # 128-point sculpted vase/column revolve profile (revolve auto-caps poles at first/last z)
    rev_args = ["revolve", "2048"]
    for i in range(128):
        t = i / 127.0
        z = 40.0 * t
        r = 6.0 + 3.2 * math.sin(math.pi * t) + 1.1 * math.sin(5.0 * math.pi * t)
        rev_args.append(f"{r:.5f}")
        rev_args.append(f"{z:.5f}")

    # 32-point closed stepped watch-case lathe cross-section for horology `ring`
    ring_args = ["ring", "8192"]
    for i in range(32):
        a = math.tau * i / 32.0
        r = 16.5 + 2.2 * math.cos(a) + 0.35 * math.cos(3.0 * a)
        z = 2.0 + 1.8 * math.sin(a) + 0.25 * math.sin(2.0 * a)
        ring_args.append(f"{r:.5f}")
        ring_args.append(f"{z:.5f}")

    # 128-gon helical sweep along 512 stations (~14 KB argv -> valid on Windows & Linux)
    sweep_args = ["sweep"]
    for i in range(128):
        a = math.tau * i / 128.0
        sweep_args.append(f"{2.4 * math.cos(a):.5f}")
        sweep_args.append(f"{2.4 * math.sin(a):.5f}")
    sweep_args.append("--")
    for s in range(512):
        t = s / 511.0
        th = 4.0 * math.tau * t
        sweep_args.append(f"{8.0 * math.cos(th):.4f}")
        sweep_args.append(f"{8.0 * math.sin(th):.4f}")
        sweep_args.append(f"{30.0 * t:.4f}")

    return [
        ("torus_1024x512",  "cli",  "高密圆环主框 (1024×512)",
         ["torus", "15.3", "0.58", "1024", "512"]),
        ("sphere_1024x512", "cli",  "高密球面穹顶 (1024×512)",
         ["sphere", "10.0", "1024", "512"]),
        ("rose_1024x256",   "horo", "超密机刻玫瑰表盘 (1024×256)",
         ["rose", "1024", "256", "15.0", "2.0", "0.80", "0.28", "48", "16"]),
        ("turn_4096x16",    "horo", "120 槽纹高密表圈 (4096×16)",
         ["turn", "4096", "16", "18.6", "15.0", "2.2", "0.32", "120", "0.34"]),
        ("gear_240t_q64",   "horo", "240 齿超高精度渐开线齿轮",
         ["gear", "240", "64", "0.32", "25.0", "1.05", "0.06"]),
        ("arc_4096x16",     "horo", "6 圈高密阿基米德游丝 (4096×16)",
         ["arc", "4096", "16", "0.12", "1.2", "6.5", "0.0", "37.69911", "0.32", "0.26"]),
        ("beam_4096x16",    "horo", "高密贝塞尔雕塑表桥 (4096×16)",
         [
             "beam", "4096", "16", "0.10",
             "-12.5", "-4.2", "3.4",
             "-4.2", "1.9", "4.3",
             "4.6", "-1.8", "4.35",
             "12.2", "3.6", "3.4",
             "1.45", "1.05", "0.85", "1.05", "0.80", "0.70",
         ]),
        ("revolve_2048x128","cli",  "128 段旋转雕塑柱 (2048×128)",
         rev_args),
        ("ring_8192x32",    "horo", "32 截面精密车削环 (8192×32)",
         ring_args),
        ("sweep_128x512",   "cli",  "128 边形 512 站螺旋扫掠",
         sweep_args),
    ]


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        while True:
            chunk = f.read(1 << 20)
            if not chunk:
                break
            h.update(chunk)
    return h.hexdigest()


def run_one(
    exe: Path, args: list[str], meter: Path | None, tmp_out: Path, verify_hash: bool
) -> tuple[float, int, int, str | None]:
    if meter is not None:
        p = subprocess.run([str(meter), str(tmp_out), str(exe), *args], capture_output=True, text=True, check=True)
        wall_ns, maxrss, _cpu_us = map(int, p.stdout.strip().split())
        nbytes = tmp_out.stat().st_size
        sha = sha256_file(tmp_out) if verify_hash else None
        return wall_ns / 1e6, nbytes, maxrss, sha

    with tmp_out.open("wb") as fh:
        t0 = time.perf_counter_ns()
        subprocess.run([str(exe), *args], stdout=fh, stderr=subprocess.PIPE, check=True)
        wall_ns = time.perf_counter_ns() - t0
    nbytes = tmp_out.stat().st_size
    sha = sha256_file(tmp_out) if verify_hash else None
    return wall_ns / 1e6, nbytes, 0, sha


def stats_block(samples: list[float]) -> dict[str, float]:
    med = statistics.median(samples)
    mean = statistics.mean(samples)
    sd = statistics.stdev(samples) if len(samples) > 1 else 0.0
    cv = (sd / mean * 100.0) if mean > 0 else 0.0
    return {
        "median_ms": round(med, 3),
        "mean_ms": round(mean, 3),
        "stdev_ms": round(sd, 3),
        "cv_pct": round(cv, 2),
        "min_ms": round(min(samples), 3),
        "max_ms": round(max(samples), 3),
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
    ap.add_argument("--tmp-dir", type=Path, required=True)
    ap.add_argument("--rounds", type=int, default=7)
    ap.add_argument("--cpu", type=int, default=2)
    ap.add_argument("--out-json", type=Path, required=True)
    args = ap.parse_args()

    pin_to_cpu(args.cpu)
    args.tmp_dir.mkdir(parents=True, exist_ok=True)
    tmp_out = args.tmp_dir / f"ultra_bench_{args.tag}.obj"
    parts = build_parts()

    variants = [
        ("official", {"cli": args.off_cli, "horo": args.off_horo}),
        ("lto",      {"cli": args.lto_cli, "horo": args.lto_horo}),
        ("reins",    {"cli": args.reins_cli, "horo": args.reins_horo}),
    ]

    part_samples = {pid: {v: [] for v, _ in variants} for pid, _, _, _ in parts}
    part_rss = {pid: {v: [] for v, _ in variants} for pid, _, _, _ in parts}
    total_samples = {v: [] for v, _ in variants}
    part_bytes: dict[str, int] = {}
    part_sha: dict[str, str] = {}

    for r in range(args.rounds + 1):
        order = [variants[(i + r) % 3] for i in range(3)]
        for vname, bins in order:
            assembly_ms = 0.0
            for pid, kind, _desc, cmd_args in parts:
                # Full SHA-256 verification on warm-up round 0; exact byte-length check on every round
                ms, nbytes, maxrss, sha = run_one(bins[kind], cmd_args, args.meter, tmp_out, verify_hash=(r == 0))
                if r == 0:
                    if pid not in part_sha:
                        assert sha is not None
                        part_sha[pid] = sha
                        part_bytes[pid] = nbytes
                    else:
                        if sha != part_sha[pid] or nbytes != part_bytes[pid]:
                            raise RuntimeError(f"BYTE MISMATCH on {pid} ({vname})!")
                else:
                    if nbytes != part_bytes[pid]:
                        raise RuntimeError(f"SIZE MISMATCH on {pid} ({vname}) round {r}!")
                    part_samples[pid][vname].append(ms)
                    part_rss[pid][vname].append(maxrss)
                assembly_ms += ms
            if r > 0:
                total_samples[vname].append(assembly_ms)
        if r == 0:
            print(f"[{args.tag}] Warm-up + 10/10 SHA-256 byte-for-byte verification PASSED ({sum(part_bytes.values())/1e6:.2f} MB OBJ)!", flush=True)
        else:
            print(
                f"[{args.tag}] Round {r}/{args.rounds}: off={total_samples['official'][-1]:.1f}ms | "
                f"lto={total_samples['lto'][-1]:.1f}ms | reins={total_samples['reins'][-1]:.1f}ms",
                flush=True,
            )

    tmp_out.unlink(missing_ok=True)

    rows = []
    print(f"\n=== Ultra-Complex 10-Part Assembly ({args.tag}, {args.rounds} paired rounds) ===")
    print(f"{'Part':18s} | {'MB':>6s} | {'Official (CV%)':>18s} | {'LTO (CV%)':>18s} | {'Reins (CV%)':>18s} | {'vsOff':>6s} | {'vsLTO':>6s}")
    print("-" * 106)
    for pid, _kind, desc, _cmd in parts:
        so = stats_block(part_samples[pid]["official"])
        sl = stats_block(part_samples[pid]["lto"])
        sr = stats_block(part_samples[pid]["reins"])
        mb = part_bytes[pid] / (1024 * 1024)
        print(
            f"{pid:18s} | {mb:6.2f} | "
            f"{so['median_ms']:8.2f} ({so['cv_pct']:4.1f}%) | "
            f"{sl['median_ms']:8.2f} ({sl['cv_pct']:4.1f}%) | "
            f"{sr['median_ms']:8.2f} ({sr['cv_pct']:4.1f}%) | "
            f"{so['median_ms']/sr['median_ms']:5.2f}x | {sl['median_ms']/sr['median_ms']:5.2f}x"
        )
        rows.append({
            "part": pid,
            "desc": desc,
            "bytes": part_bytes[pid],
            "sha256_prefix": part_sha[pid][:16],
            "official": so,
            "lto": sl,
            "reins": sr,
            "speedup_vs_official": round(so["median_ms"] / sr["median_ms"], 3),
            "speedup_vs_lto": round(sl["median_ms"] / sr["median_ms"], 3),
            "official_rss_kib": int(statistics.median(part_rss[pid]["official"])),
            "reins_rss_kib": int(statistics.median(part_rss[pid]["reins"])),
        })

    to = stats_block(total_samples["official"])
    tl = stats_block(total_samples["lto"])
    tr = stats_block(total_samples["reins"])
    tot_bytes = sum(part_bytes.values())
    tot_mb = tot_bytes / (1024 * 1024)
    wins_off = sum(b < a for a, b in zip(total_samples["official"], total_samples["reins"]))
    wins_lto = sum(b < a for a, b in zip(total_samples["lto"], total_samples["reins"]))
    print("-" * 106)
    print(
        f"{'TOTAL (10件)':16s} | {tot_mb:6.2f} | "
        f"{to['median_ms']:8.2f} ({to['cv_pct']:4.1f}%) | "
        f"{tl['median_ms']:8.2f} ({tl['cv_pct']:4.1f}%) | "
        f"{tr['median_ms']:8.2f} ({tr['cv_pct']:4.1f}%) | "
        f"{to['median_ms']/tr['median_ms']:5.2f}x | {tl['median_ms']/tr['median_ms']:5.2f}x"
    )
    print(
        f"Throughput (reins): {tot_mb / (tr['median_ms']/1000.0):.1f} MiB/s | "
        f"Wins: {wins_off}/{args.rounds} vs official, {wins_lto}/{args.rounds} vs LTO"
    )

    out = {
        "platform": args.tag,
        "rounds": args.rounds,
        "total_bytes": tot_bytes,
        "total_mib": round(tot_mb, 3),
        "byte_identical_all_10": True,
        "total_official": to,
        "total_lto": tl,
        "total_reins": tr,
        "speedup_vs_official": round(to["median_ms"] / tr["median_ms"], 3),
        "speedup_vs_lto": round(tl["median_ms"] / tr["median_ms"], 3),
        "wins_vs_official": wins_off,
        "wins_vs_lto": wins_lto,
        "total_samples": {k: [round(x, 3) for x in v] for k, v in total_samples.items()},
        "parts": rows,
    }
    args.out_json.write_text(json.dumps(out, ensure_ascii=False, indent=2), encoding="utf-8")


if __name__ == "__main__":
    main()
