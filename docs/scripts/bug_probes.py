"""Live crash, corruption, and safety probe suite comparing upstream sculta-rattle vs sculta-reins."""
from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
from pathlib import Path


def probe_broken_pipe(exe: Path, args: list[str]) -> dict:
    """Pipe a large mesh (2.5 MB torus_hi) to a consumer that closes stdout after reading 64 bytes."""
    proc = subprocess.Popen(
        [str(exe), *args],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )
    assert proc.stdout is not None and proc.stderr is not None
    _ = proc.stdout.read(64)
    proc.stdout.close()
    stderr = proc.stderr.read().decode("utf-8", errors="replace")
    rc = proc.wait(timeout=15)
    panicked = ("panicked at" in stderr) or (rc == 101)
    return {
        "exit_code": rc,
        "panicked": panicked,
        "stderr_head": stderr.strip().splitlines()[:3],
    }


def probe_cmd(exe: Path, argv: list[str | bytes]) -> dict:
    proc = subprocess.run([str(exe), *argv], capture_output=True, timeout=15)
    stderr = proc.stderr.decode("utf-8", errors="replace")
    panicked = ("panicked at" in stderr) or (proc.returncode == 101)
    return {
        "exit_code": proc.returncode,
        "stdout_bytes": len(proc.stdout),
        "panicked": panicked,
        "stderr_head": stderr.strip().splitlines()[:2],
    }


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--platform-tag", required=True)
    ap.add_argument("--orig-cli", type=Path, required=True)
    ap.add_argument("--reins-cli", type=Path, required=True)
    ap.add_argument("--orig-horo", type=Path, required=True)
    ap.add_argument("--reins-horo", type=Path, required=True)
    ap.add_argument("--out-json", type=Path, required=True)
    args = ap.parse_args()

    results = {}

    # Probe 1: BrokenPipe on large torus_hi output
    results["broken_pipe_torus_hi"] = {
        "description": "Pipe `torus 8 2 256 128` (~2.5 MB) to consumer closing stdout after 64 bytes",
        "sculta_rattle": probe_broken_pipe(args.orig_cli, ["torus", "8", "2", "256", "128"]),
        "sculta_reins": probe_broken_pipe(args.reins_cli, ["torus", "8", "2", "256", "128"]),
    }

    # Probe 2: Horology non-numeric argument crash (`unwrap()` in horology.inc)
    results["horology_non_numeric_arg"] = {
        "description": "Pass non-numeric token `abc` to `horology turn`",
        "sculta_rattle": probe_cmd(args.orig_horo, ["turn", "abc", "2", "20", "14", "4", "0.3", "0", "0"]),
        "sculta_reins": probe_cmd(args.reins_horo, ["turn", "abc", "2", "20", "14", "4", "0.3", "0", "0"]),
    }

    # Probe 3: Horology negative `dents` silent truncation (`-5.0 as usize == 0`)
    results["horology_negative_dents"] = {
        "description": "Pass negative flute count `-5` to `horology turn` (upstream casts `-5.0 as usize == 0`)",
        "sculta_rattle": probe_cmd(args.orig_horo, ["turn", "48", "2", "20", "14", "4", "0.3", "-5", "0.4"]),
        "sculta_reins": probe_cmd(args.reins_horo, ["turn", "48", "2", "20", "14", "4", "0.3", "-5", "0.4"]),
    }

    # Probe 4: Horology fractional `dents` silent truncation (`3.9 as usize == 3`)
    results["horology_fractional_dents"] = {
        "description": "Pass fractional flute count `3.9` to `horology turn` (upstream truncates silently to 3)",
        "sculta_rattle": probe_cmd(args.orig_horo, ["turn", "48", "2", "20", "14", "4", "0.3", "3.9", "0.4"]),
        "sculta_reins": probe_cmd(args.reins_horo, ["turn", "48", "2", "20", "14", "4", "0.3", "3.9", "0.4"]),
    }

    # Probe 5: Horology negative engraving depth in `rose`
    results["horology_negative_rose_depth"] = {
        "description": "Pass negative engraving depth `-0.5` to `horology rose` (upstream silently inverts relief)",
        "sculta_rattle": probe_cmd(args.orig_horo, ["rose", "48", "8", "15", "6", "1.2", "-0.5", "12", "4"]),
        "sculta_reins": probe_cmd(args.reins_horo, ["rose", "48", "8", "15", "6", "1.2", "-0.5", "12", "4"]),
    }

    # Probe 6: Non-UTF-8 OS argument (Linux/WSL only — Windows argv is UTF-16)
    if os.name != "nt":
        results["non_utf8_cli_arg"] = {
            "description": "Pass invalid UTF-8 byte sequence b'\\xff' as CLI argument (upstream `env::args()` panics)",
            "sculta_rattle": probe_cmd(args.orig_cli, ["box", "2", "3", b"\xff"]),
            "sculta_reins": probe_cmd(args.reins_cli, ["box", "2", "3", b"\xff"]),
        }

    args.out_json.parent.mkdir(parents=True, exist_ok=True)
    args.out_json.write_text(json.dumps(results, indent=2), encoding="utf-8")
    print(json.dumps(results, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
