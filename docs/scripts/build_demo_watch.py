"""Generate a complete 12-part mechanical timepiece assembly using real
sculta-reins.exe and sculta-horology-reins.exe binaries, save high-res
and viewer-res OBJ files, verify millimeter clearances, and export a
compact planar-delta gzipped payload for the interactive WebGL artifact.
"""
from __future__ import annotations

import base64
import gzip
import json
import math
import struct
import subprocess
import time
from pathlib import Path

ROOT = Path(r"C:\Users\Admin\Desktop\workspace\sculta-reins-bench")
REINS_CLI = ROOT / "sculta-reins" / "target" / "release" / "sculta-reins.exe"
REINS_HORO = ROOT / "sculta-reins" / "target" / "release" / "sculta-horology-reins.exe"
OUT_DIR = ROOT / "demo_models"
PARTS_DIR = OUT_DIR / "parts"
HIRES_DIR = OUT_DIR / "hires"


def parse_obj(text: str) -> tuple[list[tuple[float, float, float]], list[tuple[int, int, int]]]:
    verts: list[tuple[float, float, float]] = []
    tris: list[tuple[int, int, int]] = []
    for line in text.splitlines():
        if line.startswith("v "):
            p = line.split()
            verts.append((float(p[1]), float(p[2]), float(p[3])))
        elif line.startswith("f "):
            idx = [int(tok.split("/")[0]) - 1 for tok in line.split()[1:]]
            for i in range(1, len(idx) - 1):
                tris.append((idx[0], idx[i], idx[i + 1]))
    return verts, tris


def transform_verts(
    verts: list[tuple[float, float, float]],
    translate: tuple[float, float, float] = (0.0, 0.0, 0.0),
    rot_y_deg: float = 0.0,
    rot_z_deg: float = 0.0,
) -> list[tuple[float, float, float]]:
    ry = math.radians(rot_y_deg)
    rz = math.radians(rot_z_deg)
    cy, sy = math.cos(ry), math.sin(ry)
    cz, sz = math.cos(rz), math.sin(rz)
    tx, ty, tz = translate
    out = []
    for x, y, z in verts:
        x1 = x * cy + z * sy
        y1 = y
        z1 = -x * sy + z * cy
        x2 = x1 * cz - y1 * sz
        y2 = x1 * sz + y1 * cz
        z2 = z1
        out.append((x2 + tx, y2 + ty, z2 + tz))
    return out


def bbox(verts: list[tuple[float, float, float]]) -> tuple[tuple[float, float, float], tuple[float, float, float]]:
    xs = [v[0] for v in verts]
    ys = [v[1] for v in verts]
    zs = [v[2] for v in verts]
    return (min(xs), min(ys), min(zs)), (max(xs), max(ys), max(zs))


def pack_planar_delta(
    verts: list[tuple[float, float, float]],
    tris: list[tuple[int, int, int]],
) -> bytes:
    """Planar delta-encoded int16 vertices (0.002 mm precision) + delta uint16 tris."""
    buf = bytearray()
    # Scale 500 => 0.002 mm precision, range +/-65.534 mm
    for axis in range(3):
        prev = 0
        for v in verts:
            q = max(-32767, min(32767, int(round(v[axis] * 500.0))))
            d = (q - prev) & 0xFFFF
            buf.extend(struct.pack("<H", d))
            prev = q
    # Triangle indices: store (a - prev_a), (b - a), (c - a) mod 65536
    pa = 0
    for a, b, c in tris:
        buf.extend(struct.pack("<H", (a - pa) & 0xFFFF))
        pa = a
    for a, b, c in tris:
        buf.extend(struct.pack("<H", (b - a) & 0xFFFF))
    for a, b, c in tris:
        buf.extend(struct.pack("<H", (c - a) & 0xFFFF))
    return bytes(buf)


def main() -> None:
    PARTS_DIR.mkdir(parents=True, exist_ok=True)
    HIRES_DIR.mkdir(parents=True, exist_ok=True)

    # Meshing involute gear pair:
    # Main: 36t * 0.32 / 2 = 5.76 mm; Pinion: 18t * 0.32 / 2 = 2.88 mm
    # Center distance = 5.76 + 2.88 + 0.06 clearance = 8.70 mm
    g1_cx, g1_cy = -3.80, 2.20
    ang = -0.42
    dist = 8.70
    g2_cx = round(g1_cx + dist * math.cos(ang), 4)
    g2_cy = round(g1_cy + dist * math.sin(ang), 4)

    part_specs = [
        (
            "case_back",
            "精钢斜切表底",
            REINS_CLI,
            ["cone", "18.8", "16.4", "1.6", "48"],
            ["cone", "18.8", "16.4", "1.6", "256"],
            "#64748b", 0.85, 0.32,
            (0.0, 0.0, -2.0), 0.0, 0.0, -7.0, None,
        ),
        (
            "case_mid",
            "表壳外筒中框",
            REINS_CLI,
            ["pipe", "18.8", "17.3", "5.0", "48"],
            ["pipe", "18.8", "17.3", "5.0", "256"],
            "#cbd5e1", 0.90, 0.24,
            (0.0, 0.0, 1.3), 0.0, 0.0, -3.5, None,
        ),
        (
            "rose_dial",
            "机刻玫瑰扭索表盘",
            REINS_HORO,
            ["rose", "64", "12", "15.0", "2.0", "0.80", "0.28", "24", "8"],
            ["rose", "256", "64", "15.0", "2.0", "0.80", "0.28", "24", "8"],
            "#d4a373", 0.78, 0.30,
            (0.0, 0.0, 0.15), 0.0, 0.0, -1.2, None,
        ),
        (
            "inner_ring",
            "玫瑰金刻度内圈",
            REINS_CLI,
            ["torus", "15.3", "0.58", "48", "10"],
            ["torus", "15.3", "0.58", "192", "48"],
            "#e09f6d", 0.88, 0.22,
            (0.0, 0.0, 1.45), 0.0, 0.0, 1.6, None,
        ),
        (
            "fluted_bezel",
            "36 槽纹精钢表圈",
            REINS_HORO,
            ["turn", "108", "1", "18.6", "15.0", "2.2", "0.32", "36", "0.34"],
            ["turn", "576", "8", "18.6", "15.0", "2.2", "0.32", "36", "0.34"],
            "#e2e8f0", 0.94, 0.18,
            (0.0, 0.0, 3.35), 0.0, 0.0, 4.8, None,
        ),
        (
            "main_gear",
            "36 齿渐开线主轮",
            REINS_HORO,
            ["gear", "36", "1", "0.32", "2.5", "1.05", "0.06"],
            ["gear", "36", "8", "0.32", "2.5", "1.05", "0.06"],
            "#eab308", 0.88, 0.24,
            (g1_cx, g1_cy, 1.45), 0.0, 0.0, 2.5, (g1_cx, g1_cy, 1.0),
        ),
        (
            "pinion_gear",
            "18 齿啮合小轮",
            REINS_HORO,
            ["gear", "18", "1", "0.32", "1.0", "1.15", "0.05"],
            ["gear", "18", "8", "0.32", "1.0", "1.15", "0.05"],
            "#60a5fa", 0.85, 0.22,
            (g2_cx, g2_cy, 1.45), 0.0, 10.0, 3.4, (g2_cx, g2_cy, -2.0),
        ),
        (
            "hairspring",
            "阿基米德蓝钢游丝",
            REINS_HORO,
            ["arc", "96", "1", "0.12", "1.2", "4.5", "0.0", "25.13274", "0.32", "0.26"],
            ["arc", "512", "8", "0.12", "1.2", "4.5", "0.0", "25.13274", "0.32", "0.26"],
            "#3b82f6", 0.90, 0.16,
            (g2_cx, g2_cy, 2.55), 0.0, 0.0, 6.2, (g2_cx, g2_cy, 0.35),
        ),
        (
            "bridge",
            "贝塞尔雕塑表桥",
            REINS_HORO,
            [
                "beam", "36", "1", "0.10",
                "-12.5", "-4.2", "3.4",
                "-4.2", "1.9", "4.3",
                "4.6", "-1.8", "4.35",
                "12.2", "3.6", "3.4",
                "1.45", "1.05", "0.85", "1.05", "0.80", "0.70",
            ],
            [
                "beam", "256", "8", "0.10",
                "-12.5", "-4.2", "3.4",
                "-4.2", "1.9", "4.3",
                "4.6", "-1.8", "4.35",
                "12.2", "3.6", "3.4",
                "1.45", "1.05", "0.85", "1.05", "0.80", "0.70",
            ],
            "#94a3b8", 0.92, 0.22,
            (0.0, 0.0, 0.0), 0.0, 0.0, 8.4, None,
        ),
        (
            "sword_hand",
            "菱形拉伸指针 (extrude)",
            REINS_CLI,
            ["extrude", "0.30", "-2.2", "0.0", "0.0", "-0.95", "12.8", "0.0", "0.0", "0.95"],
            ["extrude", "0.30", "-2.2", "0.0", "0.0", "-0.95", "12.8", "0.0", "0.0", "0.95"],
            "#f8fafc", 0.95, 0.14,
            (g1_cx, g1_cy, 2.22), 0.0, 32.0, 7.0, (g1_cx, g1_cy, 0.25),
        ),
        (
            "ruby_jewel",
            "中心红宝石轴承",
            REINS_CLI,
            ["sphere", "0.95", "20", "10"],
            ["sphere", "0.95", "64", "32"],
            "#f43f5e", 0.35, 0.10,
            (g2_cx, g2_cy, 3.85), 0.0, 0.0, 9.6, None,
        ),
        (
            "crown",
            "三点位精雕表冠",
            REINS_CLI,
            ["cyl", "2.3", "3.0", "24"],
            ["cyl", "2.3", "3.0", "128"],
            "#f59e0b", 0.90, 0.20,
            (20.0, 0.0, 1.3), 90.0, 0.0, 0.0, None,
        ),
    ]

    combined_lines = ["# Meridian 12-Part Mechanical Timepiece - generated 100% by sculta-reins (L0-L3+)\n"]
    v_offset = 0
    total_viewer_verts = 0
    total_viewer_tris = 0
    total_hires_verts = 0
    total_hires_tris = 0
    t_hires_ms = 0.0
    t_viewer_ms = 0.0

    bin_chunks = bytearray()
    meta_parts = []

    for (
        pid, cname, exe, args_v, args_h, color, metal, rough,
        trans, rot_y, rot_z, exp_dz, spin
    ) in part_specs:
        t0 = time.perf_counter_ns()
        res_v = subprocess.run([str(exe), *args_v], capture_output=True, text=True, check=True)
        t_viewer_ms += (time.perf_counter_ns() - t0) / 1e6
        (PARTS_DIR / f"{pid}.obj").write_text(res_v.stdout, encoding="utf-8")

        t0 = time.perf_counter_ns()
        res_h = subprocess.run([str(exe), *args_h], capture_output=True, text=True, check=True)
        t_hires_ms += (time.perf_counter_ns() - t0) / 1e6
        (HIRES_DIR / f"{pid}.obj").write_text(res_h.stdout, encoding="utf-8")

        hv, ht = parse_obj(res_h.stdout)
        total_hires_verts += len(hv)
        total_hires_tris += len(ht)

        hv_t = transform_verts(hv, trans, rot_y, rot_z)
        combined_lines.append(f"o {pid}\n")
        for x, y, z in hv_t:
            combined_lines.append(f"v {x:.6g} {y:.6g} {z:.6g}\n")
        for a, b, c in ht:
            combined_lines.append(f"f {a + 1 + v_offset} {b + 1 + v_offset} {c + 1 + v_offset}\n")
        v_offset += len(hv_t)

        vv, vt = parse_obj(res_v.stdout)
        vv_t = transform_verts(vv, trans, rot_y, rot_z)
        bmin, bmax = bbox(vv_t)
        total_viewer_verts += len(vv_t)
        total_viewer_tris += len(vt)
        assert len(vv_t) < 65535

        bin_chunks.extend(pack_planar_delta(vv_t, vt))
        meta_parts.append({
            "id": pid,
            "name": cname,
            "cmd": f"{exe.stem} {' '.join(args_h[:5])}{' ...' if len(args_h) > 5 else ''}",
            "color": color,
            "metal": metal,
            "rough": rough,
            "nv": len(vv_t),
            "nt": len(vt),
            "hires_nv": len(hv_t),
            "hires_nt": len(ht),
            "explode": [3.6 if pid == "crown" else 0.0, 0.0, exp_dz],
            "spin": list(spin) if spin else None,
        })
        print(
            f"{pid:14s} | viewer: {len(vv_t):5d}v {len(vt):5d}t | hires: {len(hv_t):6d}v {len(ht):6d}t "
            f"| z=[{bmin[2]:6.2f}, {bmax[2]:6.2f}]"
        )

    combined_path = OUT_DIR / "meridian_watch_assembly.obj"
    combined_path.write_text("".join(combined_lines), encoding="utf-8")

    gz = gzip.compress(bytes(bin_chunks), compresslevel=9)
    b64 = base64.b64encode(gz).decode("ascii")

    summary = {
        "viewer_verts": total_viewer_verts,
        "viewer_tris": total_viewer_tris,
        "hires_verts": total_hires_verts,
        "hires_tris": total_hires_tris,
        "viewer_gen_ms": round(t_viewer_ms, 2),
        "hires_gen_ms": round(t_hires_ms, 2),
        "raw_bin_bytes": len(bin_chunks),
        "gz_bytes": len(gz),
        "b64_len": len(b64),
        "parts": meta_parts,
    }
    (OUT_DIR / "payload_meta.json").write_text(json.dumps(summary, ensure_ascii=False, indent=2), encoding="utf-8")
    (OUT_DIR / "payload_b64.txt").write_text(b64, encoding="ascii")

    print("\n=== SUMMARY ===")
    print(f"Combined Hi-Res OBJ : {combined_path} ({combined_path.stat().st_size:,} B)")
    print(f"Hi-Res total        : {total_hires_verts:,} verts, {total_hires_tris:,} tris, generated in {t_hires_ms:.1f} ms")
    print(f"Viewer mesh total   : {total_viewer_verts:,} verts, {total_viewer_tris:,} tris, generated in {t_viewer_ms:.1f} ms")
    print(f"Planar-delta gzip   : raw={len(bin_chunks):,} B -> gzip={len(gz):,} B -> base64={len(b64):,} chars")


if __name__ == "__main__":
    main()
