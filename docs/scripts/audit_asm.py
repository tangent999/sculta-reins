import re, sys
from pathlib import Path

def audit_asm(path, label):
    text = Path(path).read_text(errors="replace")
    bounds = len(re.findall(r"panic_bounds_check|slice_index_fail|slice_end_index_len_fail", text))
    unwrap_p = len(re.findall(r"unwrap_failed|expect_failed", text))
    fmt_calls = len(re.findall(r"core3fmt|fmt..Display|write_fmt", text))
    div_insns = len(re.findall(r"(?m)^\s+(?:divq|idivq)\b", text))
    # Also per-function inspection for hot symbols
    print(f"=== {label} ({Path(path).name}) ===")
    print(f"  panic_bounds_check / slice_index_fail calls: {bounds}")
    print(f"  unwrap_failed / expect_failed calls       : {unwrap_p}")
    print(f"  core::fmt / Display / write_fmt refs      : {fmt_calls}")
    print(f"  64-bit hardware divq/idivq instructions   : {div_insns}")
    # Inspect hot functions in sculta-kernel
    if "sculta_kernel" in label:
        cur = None
        funcs = {}
        for ln in text.splitlines():
            if ln.endswith(":") and not ln.startswith((" ", "\t", ".", "#")):
                cur = ln[:-1]
                funcs[cur] = {"bounds": 0, "divq": 0}
            elif cur is not None:
                if re.search(r"panic_bounds_check|slice_index_fail", ln):
                    funcs[cur]["bounds"] += 1
                if re.search(r"^\s+(?:divq|idivq)\b", ln):
                    funcs[cur]["divq"] += 1
        hot = {k: v for k, v in funcs.items() if any(t in k for t in ["emit_bridge", "append_f64", "append_ring", "append_xyz", "append_sweep", "append_closed_grid", "append_rail", "emit_solid", "emit_box_batch", "emit_all_faces", "dragonbox"])}
        for k, v in sorted(hot.items()):
            print(f"    {k[:80]}: bounds={v['bounds']} divq={v['divq']}")

audit_asm(sys.argv[1], "Upstream sculta-rattle (src/main.rt)")
audit_asm(sys.argv[2], "Upstream sculta-horology (horology.inc)")
audit_asm(sys.argv[3], "L3+ sculta-kernel (Verus + reins-proved-ops)")