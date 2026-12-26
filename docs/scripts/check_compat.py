import hashlib, math, subprocess, sys
from pathlib import Path

orig, reins, orig_h, reins_h, cases_file = sys.argv[1:6]

def run_bytes(exe, args):
    p = subprocess.run([exe, *args], capture_output=True, timeout=30)
    return p.returncode, p.stdout, p.stderr

# 22 benchmark cases
matches = 0
total = 0
for line in Path(cases_file).read_text().splitlines():
    if not line.strip(): continue
    name, *args = line.split()
    total += 1
    a = run_bytes(orig, args)
    b = run_bytes(reins, args)
    if a != b:
        print(f"DIFF case {name}: rc=({a[0]},{b[0]}) len=({len(a[1])},{len(b[1])}) err=({a[2][:80]},{b[2][:80]})")
        # find first diff line
        al, bl = a[1].splitlines(), b[1].splitlines()
        for idx, (la, lb) in enumerate(zip(al, bl)):
            if la != lb:
                print(f"  first diff line {idx+1}:\n    orig : {la}\n    reins: {lb}")
                break
    else:
        matches += 1
print(f"22 official cases.txt byte-for-byte match: {matches}/{total}")

# 36 UTF-8 compatibility.py cases
def compat_cases():
    yield ["--version"]
    yield ["box", "40", "24", "12"]
    yield ["cylinder", "5", "10", "6"]
    yield ["cone", "-0.0", "5.5", "10", "@0.015"]
    yield ["box", "1e-8", "999999999999999", "+4.5"]
    yield ["frustum", "4.2", "0.20", "0.0000001234567", "1e20", "0.003"]
    yield ["torus", "93.55", "2.25", "17", "14"]
    for radius in ("0", "1e-10", "1e-9", "2e-9"):
        yield ["cone", radius, "5", "10", "8"]
        yield ["cone", "5", radius, "10", "8"]
    for n in (127, 128, 129):
        yield ["pipe", "7", "3", "1", str(n)]
    for n in (63, 64, 65, 66):
        yield ["sphere", "3", "9", str(n)]
    for n in (13, 14, 15, 16, 17):
        polygon = [str(w) for i in range(n) for w in (math.cos(math.tau*i/n), math.sin(math.tau*i/n))]
        yield ["extrude", "4", *polygon]
    for n in (7, 8, 9):
        stations = [str(c) for z in range(n) for c in (z / 5, z / 6, z)]
        yield ["sweep", "0", "0", "1", "0", "0", "1", "--", *stations]
    yield ["sweep", "0", "0", "1", "0", "0", "1", "--", "0", "0", "5", "0", "0", "1"]
    yield ["extrude", "1", "0", "0", "2", "1", "2", "0", "0", "2"]
    yield ["pipe", "3", "5", "2", "15"]
    yield ["torus", "1", "1", "8", "8"]
    yield ["torus", "2", "1", "4096", "4096"]
    yield ["cyl", "1", "1", "@1e-120"]
    for invalid in ("", "-", "..", "nan", "0", "-0", "2.bad", "1.2.3"):
        yield ["box", "2", "3", invalid]

c_ok, c_tot = 0, 0
for case in compat_cases():
    c_tot += 1
    a = run_bytes(orig, case)
    b = run_bytes(reins, case)
    if a != b:
        print(f"COMPAT DIFF {case[:6]}: rc=({a[0]},{b[0]}) stdout=({len(a[1])},{len(b[1])}) stderr_eq={a[2]==b[2]}")
        if a[2] != b[2]:
            print(f"  orig err: {a[2]!r}\n  reins err: {b[2]!r}")
    else:
        c_ok += 1
print(f"36 UTF-8 compatibility.py cases exact match (stdout+stderr+rc): {c_ok}/{c_tot}")

# 6 Meridian horology commands
horo_cases = [
    ("turn_plain", ["turn", "256", "4", "20", "14", "4", "0.3", "0", "0"]),
    ("turn_fluted", ["turn", "360", "4", "20", "14", "4", "0.3", "60", "0.4"]),
    ("rose_dial", ["rose", "256", "64", "15", "6", "1.2", "0.2", "24", "8"]),
    ("gear_60t", ["gear", "60", "6", "0.5", "8.0", "1.5", "0.1"]),
    ("arc_spiral", ["arc", "200", "4", "0.08", "4.0", "8.0", "0.0", "12.56637", "0.6", "0.5"]),
    ("beam_bezier", ["beam", "64", "4", "0.08", "0", "0", "0", "3", "1", "0.2", "6", "2", "0.5", "9", "1", "1.0", "1.0", "0.8", "0.6", "0.8", "0.7", "0.6"]),
    ("ring_lathe", ["ring", "256", "10", "0", "12", "0", "12", "2", "10", "2"]),
]
h_ok = 0
for name, args in horo_cases:
    a = run_bytes(orig_h, args)
    b = run_bytes(reins_h, args)
    if a == b:
        h_ok += 1
        print(f"HOROLOGY {name}: BYTE-IDENTICAL ({len(a[1])} B)")
    else:
        # Check max vertex float diff & face exactness
        al, bl = a[1].splitlines(), b[1].splitlines()
        max_diff = 0.0
        face_diffs = 0
        for la, lb in zip(al, bl):
            if la != lb:
                if la.startswith(b"v ") and lb.startswith(b"v "):
                    va = [float(x) for x in la.split()[1:]]
                    vb = [float(x) for x in lb.split()[1:]]
                    for xa, xb in zip(va, vb):
                        max_diff = max(max_diff, abs(xa - xb))
                else:
                    face_diffs += 1
        print(f"HOROLOGY {name}: lines=({len(al)},{len(bl)}) face_diffs={face_diffs} max_v_diff={max_diff:.3e}")
print(f"Horology byte-identical: {h_ok}/{len(horo_cases)}")