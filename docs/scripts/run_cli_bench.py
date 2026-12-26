"""Cross-platform CPU-pinned interleaved CLI & horology benchmark harness."""
from __future__ import annotations

import argparse
import csv
import ctypes
import hashlib
import json
import math
import os
import platform
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path


def pin_to_cpu(cpu: int) -> None:
    if os.name != "nt":
        avail = sorted(os.sched_getaffinity(0))
        target = cpu if cpu in avail else avail[0]
        os.sched_setaffinity(0, {target})
        return
    kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel32.GetCurrentProcess.restype = ctypes.c_void_p
    kernel32.SetProcessAffinityMask.argtypes = [ctypes.c_void_p, ctypes.c_size_t]
    kernel32.SetProcessAffinityMask.restype = ctypes.c_int
    if not kernel32.SetProcessAffinityMask(kernel32.GetCurrentProcess(), 1 << cpu):
        raise OSError(ctypes.get_last_error(), "SetProcessAffinityMask failed")


def load_core_cases(cases_txt: Path) -> list[tuple[str, list[str]]]:
    cases = []
    for line in cases_txt.read_text(encoding="utf-8").splitlines():
        if not line.strip():
            continue
        parts = line.split()
        cases.append((parts[0], parts[1:]))
    return cases


def horology_cases() -> list[tuple[str, list[str]]]:
    return [
        ("turn_hi", ["turn", "1024", "8", "20", "14", "4", "0.3", "0", "0"]),
        ("turn_fluted", ["turn", "1024", "8", "20", "14", "4", "0.3", "120", "0.4"]),
        ("rose_dial", ["rose", "512", "128", "15", "6", "1.2", "0.2", "36", "12"]),
        ("gear_120t", ["gear", "120", "16", "0.5", "20.0", "2.0", "0.1"]),
        ("arc_spiral", ["arc", "1024", "8", "0.08", "4.0", "10.0", "0.0", "25.13274", "0.6", "0.5"]),
        (
            "beam_bezier",
            [
                "beam", "512", "8", "0.08",
                "0", "0", "0", "3", "1", "0.2", "6", "2", "0.5", "9", "1", "1.0",
                "1.0", "0.8", "0.6", "0.8", "0.7", "0.6",
            ],
        ),
        ("ring_lathe", ["ring", "2048", "10", "0", "12", "0", "12", "2", "10", "2", "9", "1.5", "9", "0.5"]),
    ]


def extrude_stress_cases() -> list[tuple[str, list[str]]]:
    out = [
        ("torus_512x512", ["torus", "10", "3", "512", "512"]),
        ("sphere_512x512", ["sphere", "10", "512", "512"]),
        ("cylinder_64k", ["cyl", "10", "30", "65536"]),
    ]
    # Windows CreateProcess caps argv at 32,767 chars; Linux ARG_MAX is 2 MiB.
    poly_sizes = (512, 1024) if os.name == "nt" else (512, 1024, 2048, 4096)
    for n in poly_sizes:
        poly = []
        for i in range(n):
            a = math.tau * i / n
            poly.append(f"{10.0 * math.cos(a):.6g}")
            poly.append(f"{10.0 * math.sin(a):.6g}")
        out.append((f"extrude_{n}", ["extrude", "4", *poly]))
    return out


def run_timed(exe: Path, args: list[str], out_file: Path, meter: Path | None) -> tuple[float, int, int, str]:
    if meter is not None:
        proc = subprocess.run(
            [str(meter), str(out_file), str(exe), *args],
            capture_output=True,
            text=True,
            check=True,
            timeout=120,
        )
        wall_ns, maxrss, cpu_us = map(int, proc.stdout.strip().split())
        data = out_file.read_bytes()
        sha = hashlib.sha256(data).hexdigest()
        return wall_ns / 1e6, len(data), maxrss, sha

    with out_file.open("wb") as fh:
        t0 = time.perf_counter_ns()
        subprocess.run([str(exe), *args], stdout=fh, stderr=subprocess.PIPE, check=True, timeout=120)
        wall_ns = time.perf_counter_ns() - t0
    data = out_file.read_bytes()
    sha = hashlib.sha256(data).hexdigest()
    return wall_ns / 1e6, len(data), 0, sha


def bench_suite(
    suite_name: str,
    cases: list[tuple[str, list[str]]],
    binaries: list[tuple[str, Path]],
    rounds: int,
    meter: Path | None,
    work_dir: Path,
) -> tuple[list[dict], list[dict]]:
    raw_rows: list[dict] = []
    summary_rows: list[dict] = []

    for case_name, args in cases:
        # Warm-up + SHA-256 verification across all variants
        ref_sha = None
        ref_bytes = None
        for label, exe in binaries:
            out_f = work_dir / f"{suite_name}_{case_name}_{label}.obj"
            _, nbytes, _, sha = run_timed(exe, args, out_f, meter)
            if ref_sha is None:
                ref_sha, ref_bytes = sha, nbytes
            elif sha != ref_sha or nbytes != ref_bytes:
                raise RuntimeError(
                    f"BYTE MISMATCH in {suite_name}/{case_name}: {label} sha={sha} bytes={nbytes} vs ref={ref_sha} bytes={ref_bytes}"
                )

        per_var_ms: dict[str, list[float]] = {label: [] for label, _ in binaries}
        per_var_rss: dict[str, list[int]] = {label: [] for label, _ in binaries}
        k = len(binaries)
        for r in range(1, rounds + 1):
            order = [binaries[(r + j) % k] for j in range(k)]
            for label, exe in order:
                out_f = work_dir / f"{suite_name}_{case_name}_{label}.obj"
                ms, nbytes, rss, sha = run_timed(exe, args, out_f, meter)
                if sha != ref_sha:
                    raise RuntimeError(f"Non-deterministic output in {case_name}/{label} round {r}")
                per_var_ms[label].append(ms)
                per_var_rss[label].append(rss)
                raw_rows.append(
                    {
                        "suite": suite_name,
                        "case": case_name,
                        "variant": label,
                        "round": r,
                        "ms": round(ms, 4),
                        "bytes": nbytes,
                        "maxrss_kib": rss,
                        "sha256": sha[:16],
                    }
                )

        med_off = statistics.median(per_var_ms["official"])
        med_lto = statistics.median(per_var_ms["lto"])
        med_reins = statistics.median(per_var_ms["reins"])
        summary_rows.append(
            {
                "suite": suite_name,
                "case": case_name,
                "bytes": ref_bytes,
                "sha256_prefix": ref_sha[:16],
                "rounds": rounds,
                "official_median_ms": round(med_off, 4),
                "lto_median_ms": round(med_lto, 4),
                "reins_median_ms": round(med_reins, 4),
                "speedup_vs_official": round(med_off / med_reins, 3),
                "speedup_vs_lto": round(med_lto / med_reins, 3),
                "official_rss_kib": int(statistics.median(per_var_rss["official"])),
                "reins_rss_kib": int(statistics.median(per_var_rss["reins"])),
            }
        )
        print(
            f"[{suite_name:8}] {case_name:14} ({ref_bytes:>9} B) | "
            f"off={med_off:8.3f} ms | lto={med_lto:8.3f} ms | reins={med_reins:8.3f} ms | "
            f"vs_off={med_off/med_reins:5.2f}x vs_lto={med_lto/med_reins:5.2f}x",
            flush=True,
        )

    return raw_rows, summary_rows


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--platform-tag", required=True)
    ap.add_argument("--cases-txt", type=Path, required=True)
    ap.add_argument("--official", type=Path, required=True)
    ap.add_argument("--lto", type=Path, required=True)
    ap.add_argument("--reins", type=Path, required=True)
    ap.add_argument("--horo-official", type=Path, required=True)
    ap.add_argument("--horo-lto", type=Path, required=True)
    ap.add_argument("--horo-reins", type=Path, required=True)
    ap.add_argument("--meter", type=Path, default=None)
    ap.add_argument("--core-rounds", type=int, default=15)
    ap.add_argument("--horo-rounds", type=int, default=9)
    ap.add_argument("--stress-rounds", type=int, default=9)
    ap.add_argument("--cpu", type=int, default=2)
    ap.add_argument("--out-dir", type=Path, required=True)
    args = ap.parse_args()

    pin_to_cpu(args.cpu)
    args.out_dir.mkdir(parents=True, exist_ok=True)
    core_bins = [("official", args.official), ("lto", args.lto), ("reins", args.reins)]
    horo_bins = [("official", args.horo_official), ("lto", args.horo_lto), ("reins", args.horo_reins)]

    all_raw: list[dict] = []
    all_sum: list[dict] = []

    with tempfile.TemporaryDirectory(prefix="sculta_bench_") as tmp:
        work = Path(tmp)
        r1, s1 = bench_suite("core22", load_core_cases(args.cases_txt), core_bins, args.core_rounds, args.meter, work)
        r2, s2 = bench_suite("horology", horology_cases(), horo_bins, args.horo_rounds, args.meter, work)
        r3, s3 = bench_suite("stress", extrude_stress_cases(), core_bins, args.stress_rounds, args.meter, work)
        all_raw.extend(r1 + r2 + r3)
        all_sum.extend(s1 + s2 + s3)

    tag = args.platform_tag
    raw_csv = args.out_dir / f"raw_{tag}.csv"
    with raw_csv.open("w", newline="", encoding="utf-8") as f:
        w = csv.DictWriter(f, fieldnames=list(all_raw[0].keys()))
        w.writeheader()
        w.writerows(all_raw)

    sum_csv = args.out_dir / f"summary_{tag}.csv"
    with sum_csv.open("w", newline="", encoding="utf-8") as f:
        w = csv.DictWriter(f, fieldnames=list(all_sum[0].keys()))
        w.writeheader()
        w.writerows(all_sum)

    totals = {}
    for suite in ("core22", "horology", "stress"):
        sub = [s for s in all_sum if s["suite"] == suite]
        s_off = sum(x["official_median_ms"] for x in sub)
        s_lto = sum(x["lto_median_ms"] for x in sub)
        s_reins = sum(x["reins_median_ms"] for x in sub)
        wins_off = sum(x["reins_median_ms"] < x["official_median_ms"] for x in sub)
        wins_lto = sum(x["reins_median_ms"] < x["lto_median_ms"] for x in sub)
        totals[suite] = {
            "cases": len(sub),
            "sum_official_ms": round(s_off, 3),
            "sum_lto_ms": round(s_lto, 3),
            "sum_reins_ms": round(s_reins, 3),
            "sum_speedup_vs_official": round(s_off / s_reins, 3),
            "sum_speedup_vs_lto": round(s_lto / s_reins, 3),
            "wins_vs_official": wins_off,
            "wins_vs_lto": wins_lto,
        }

    meta = {
        "platform_tag": tag,
        "system": platform.platform(),
        "machine": platform.machine(),
        "cpu_pin": args.cpu,
        "byte_identical_all_cases": True,
        "totals": totals,
        "summaries": all_sum,
    }
    (args.out_dir / f"summary_{tag}.json").write_text(json.dumps(meta, indent=2), encoding="utf-8")
    print("\n=== SUITE TOTALS ===")
    print(json.dumps(totals, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
