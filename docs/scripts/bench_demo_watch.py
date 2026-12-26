"""Paired CPU-pinned benchmark comparing exact generation time of the 12-part
Meridian watch assembly (88,122 verts / 176,220 tris) across:
  1. sculta-rattle (official `rustc -O`)
  2. sculta-rattle (LTO-matched control)
  3. sculta-reins  (L0-L3+ Verus zero-check)
Verifies 100% byte-for-byte SHA-256 identity for every single part!
"""
from __future__ import annotations

import argparse
import ctypes
import hashlib
import json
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


PARTS = [
    ("case_back",    "cli",  ["cone", "18.8", "16.4", "1.6", "256"]),
    ("case_mid",     "cli",  ["pipe", "18.8", "17.3", "5.0", "256"]),
    ("rose_dial",    "horo", ["rose", "256", "64", "15.0", "2.0", "0.80", "0.28", "24", "8"]),
    ("inner_ring",   "cli",  ["torus", "15.3", "0.58", "192", "48"]),
    ("fluted_bezel", "horo", ["turn", "576", "8", "18.6", "15.0", "2.2", "0.32", "36", "0.34"]),
    ("main_gear",    "horo", ["gear", "36", "8", "0.32", "2.5", "1.05", "0.06"]),
    ("pinion_gear",  "horo", ["gear", "18", "8", "0.32", "1.0", "1.15", "0.05"]),
    ("hairspring",   "horo", ["arc", "512", "8", "0.12", "1.2", "4.5", "0.0", "25.13274", "0.32", "0.26"]),
    (
        "bridge", "horo",
        [
            "beam", "256", "8", "0.10",
            "-12.5", "-4.2", "3.4",
            "-4.2", "1.9", "4.3",
            "4.6", "-1.8", "4.35",
            "12.2", "3.6", "3.4",
            "1.45", "1.05", "0.85", "1.05", "0.80", "0.70",
        ],
    ),
    ("sword_hand",   "cli",  ["extrude", "0.30", "-2.2", "0.0", "0.0", "-0.95", "12.8", "0.0", "0.0", "0.95"]),
    ("ruby_jewel",   "cli",  ["sphere", "0.95", "64", "32"]),
    ("crown",        "cli",  ["cyl", "2.3", "3.0", "128"]),
]


def run_one(exe: Path, args: list[str], meter: Path | None, tmp_out: Path) -> tuple[float, int, str]:
    if meter is not None:
        p = subprocess.run([str(meter), str(tmp_out), str(exe), *args], capture_output=True, text=True, check=True)
        wall_ns = int(p.stdout.strip().split()[0])
        data = tmp_out.read_bytes()
        return wall_ns / 1e6, len(data), hashlib.sha256(data).hexdigest()
    with tmp_out.open("wb") as fh:
        t0 = time.perf_counter_ns()
        subprocess.run([str(exe), *args], stdout=fh, stderr=subprocess.PIPE, check=True)
        wall_ns = time.perf_counter_ns() - t0
    data = tmp_out.read_bytes()
    return wall_ns / 1e6, len(data), hashlib.sha256(data).hexdigest()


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
    ap.add_argument("--rounds", type=int, default=9)
    ap.add_argument("--cpu", type=int, default=2)
    ap.add_argument("--out-json", type=Path, required=True)
    args = ap.parse_args()

    pin_to_cpu(args.cpu)
    args.tmp_dir.mkdir(parents=True, exist_ok=True)
    tmp_out = args.tmp_dir / f"watch_bench_{args.tag}.obj"

    variants = [
        ("official", {"cli": args.off_cli, "horo": args.off_horo}),
        ("lto", {"cli": args.lto_cli, "horo": args.lto_horo}),
        ("reins", {"cli": args.reins_cli, "horo": args.reins_horo}),
    ]

    # Measure full 12-part assembly in alternating rounds (round 0 warmup, 1..=rounds measured)
    part_samples = {pid: {v: [] for v, _ in variants} for pid, _, _ in PARTS}
    total_samples = {v: [] for v, _ in variants}
    part_bytes = {}
    part_sha = {}

    for r in range(args.rounds + 1):
        order = [variants[(i + r) % 3] for i in range(3)]
        for vname, bins in order:
            assembly_ms = 0.0
            for pid, kind, cmd_args in PARTS:
                ms, nbytes, sha = run_one(bins[kind], cmd_args, args.meter, tmp_out)
                if pid not in part_sha:
                    part_sha[pid] = sha
                    part_bytes[pid] = nbytes
                else:
                    if sha != part_sha[pid]:
                        raise RuntimeError(f"BYTE MISMATCH on {pid} ({vname})!")
                assembly_ms += ms
                if r > 0:
                    part_samples[pid][vname].append(ms)
            if r > 0:
                total_samples[vname].append(assembly_ms)

    tmp_out.unlink(missing_ok=True)

    rows = []
    print(f"=== 12-Part Meridian Watch Assembly Benchmark ({args.tag}, {args.rounds} paired rounds) ===")
    print(f"{'Part':14s} | {'OBJ Bytes':>10s} | {'Official':>9s} | {'LTO':>9s} | {'Reins':>9s} | {'vs Off':>6s} | {'vs LTO':>6s}")
    print("-" * 80)
    for pid, _, _ in PARTS:
        m_off = statistics.median(part_samples[pid]["official"])
        m_lto = statistics.median(part_samples[pid]["lto"])
        m_re = statistics.median(part_samples[pid]["reins"])
        print(
            f"{pid:14s} | {part_bytes[pid]:10,d} | {m_off:7.3f}ms | {m_lto:7.3f}ms | {m_re:7.3f}ms | "
            f"{m_off/m_re:5.2f}x | {m_lto/m_re:5.2f}x"
        )
        rows.append({
            "part": pid,
            "bytes": part_bytes[pid],
            "sha256_prefix": part_sha[pid][:16],
            "official_ms": round(m_off, 4),
            "lto_ms": round(m_lto, 4),
            "reins_ms": round(m_re, 4),
            "speedup_vs_official": round(m_off / m_re, 3),
            "speedup_vs_lto": round(m_lto / m_re, 3),
        })

    tot_off = statistics.median(total_samples["official"])
    tot_lto = statistics.median(total_samples["lto"])
    tot_re = statistics.median(total_samples["reins"])
    tot_bytes = sum(part_bytes.values())
    print("-" * 80)
    print(
        f"{'TOTAL (12件)':12s} | {tot_bytes:10,d} | {tot_off:7.3f}ms | {tot_lto:7.3f}ms | {tot_re:7.3f}ms | "
        f"{tot_off/tot_re:5.2f}x | {tot_lto/tot_re:5.2f}x"
    )
    print("Byte-for-byte identical across all 12 parts: YES (12/12 SHA-256 match)")

    res = {
        "platform": args.tag,
        "rounds": args.rounds,
        "total_bytes": tot_bytes,
        "byte_identical_all_12": True,
        "total_official_ms": round(tot_off, 4),
        "total_lto_ms": round(tot_lto, 4),
        "total_reins_ms": round(tot_re, 4),
        "speedup_vs_official": round(tot_off / tot_re, 3),
        "speedup_vs_lto": round(tot_lto / tot_re, 3),
        "total_samples": {k: [round(x, 4) for x in v] for k, v in total_samples.items()},
        "parts": rows,
    }
    args.out_json.write_text(json.dumps(res, indent=2), encoding="utf-8")


if __name__ == "__main__":
    main()
