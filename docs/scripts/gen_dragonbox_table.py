"""Generate and mathematically verify exact 128-bit Dragonbox binary64 cache table."""
import math
from pathlib import Path

# IEEE-754 binary64 parameters (Jeon 2020, Dragonbox)
# For binary64:
#   regular case: e in [-1074, 971], k = kappa - floor(e * log10(2)) with kappa = 2
#   shorter interval case: e in [-1074, 971], k = -floor(e * log10(2) - log10(4/3))
# Let's compute exact floor using Jeon's integer multiplier approximations:
#   floor_log10_pow2(e) = (e * 315653) >> 20   (exact for e in [-2620, 2620])
#   floor_log10_pow2_minus_log10_4_over_3(e) = (e * 315653 - 131072) >> 20 (exact for e in [-2985, 2936])
#   floor_log2_pow10(k) = (k * 1741647) >> 19  (exact for k in [-1233, 1233])

def floor_log10_pow2(e: int) -> int:
    return (e * 315653) >> 20

def floor_log10_pow2_minus_log10_4_over_3(e: int) -> int:
    return (e * 315653 - 131072) >> 20

def floor_log2_pow10(k: int) -> int:
    return (k * 1741647) >> 19

# Verify integer approximations against exact arbitrary-precision arithmetic!
for e in range(-1075, 973):
    # Exact floor(e * log10(2)): largest m s.t. 10^m <= 2^e
    m = floor_log10_pow2(e)
    # Check 10^m <= 2^e < 10^(m+1)
    # Multiply out negative exponents
    shift = max(0, -e)
    p10_shift = max(0, -m)
    lhs = (10 ** (m + p10_shift)) << shift
    mid = (1 << (e + shift)) * (10 ** p10_shift)
    rhs = (10 ** (m + 1 + p10_shift)) << shift
    assert lhs <= mid < rhs, f"floor_log10_pow2 failed at e={e}"

    # Exact floor(e * log10(2) - log10(4/3)): largest m s.t. 4 * 10^m <= 3 * 2^e
    m2 = floor_log10_pow2_minus_log10_4_over_3(e)
    p10_s2 = max(0, -m2)
    lhs2 = 4 * (10 ** (m2 + p10_s2)) << shift
    mid2 = 3 * (1 << (e + shift)) * (10 ** p10_s2)
    rhs2 = 4 * (10 ** (m2 + 1 + p10_s2)) << shift
    assert lhs2 <= mid2 < rhs2, f"floor_log10_pow2_minus_log10_4_over_3 failed at e={e}"

ks_reg = [2 - floor_log10_pow2(e) for e in range(-1074, 972)]
ks_short = [-floor_log10_pow2_minus_log10_4_over_3(e) for e in range(-1074, 972)]
k_min = min(min(ks_reg), min(ks_short))
k_max = max(max(ks_reg), max(ks_short))
print(f"k range: [{k_min}, {k_max}], count = {k_max - k_min + 1}")

# For Dragonbox binary64 cache entry at index (k - k_min) corresponding to power 10^(-k):
# Let p = -k (Wait: in Jeon's notation, cache stores phi_tilde_k approximating 10^k * 2^{...}
# where we multiply by 10^k! Let's follow Jeon's exact paper Section 5.1 / 6.1:
#   k = kappa - floor(e * log10(2)), so 2^e * 10^k = 2^e * 10^k >= 10^kappa.
#   We want beta = e + floor_log2_pow10(k) - kappa...
#   Specifically: cache_k = ceil(10^k * 2^{127 - floor_log2_pow10(k)}) for k < 0,
#   and for k >= 0:
#     if 10^k * 2^{127 - floor_log2_pow10(k)} is exact integer (0 <= k <= 55? wait 5^k < 2^128 -> 0 <= k <= 55):
#       exact value, else ceil(...) -> in Jeon's paper (binary64):
#       For k >= 0: floor(10^k * 2^{127 - floor_log2_pow10(k)}) + (0 if exact else 1) -- wait:
#       In Jeon's Dragonbox binary64, phi_tilde_k = floor(10^k * 2^{127 - floor_log2_pow10(k)}) + 1 for k < 0,
#       and floor(10^k * 2^{127 - floor_log2_pow10(k)}) + (0 if k <= 55? Wait: 5^k <= 2^128 => k <= 55)
#       Actually let's compute exact ceil(10^k * 2^(127 - floor_log2_pow10(k)))!
entries = []
for k in range(k_min, k_max + 1):
    fl2 = floor_log2_pow10(k)
    # Check 2^fl2 <= 10^k < 2^(fl2+1)
    if k >= 0:
        assert (1 << fl2) <= (10 ** k) < (1 << (fl2 + 1))
    else:
        assert (10 ** (-k)) <= (1 << (-fl2)) < 2 * (10 ** (-k))

    # Exact rational value: V = 10^k * 2^(127 - fl2)
    # Since 2^fl2 <= 10^k < 2^(fl2+1), we have 2^127 <= V < 2^128!
    shift = 127 - fl2
    if k >= 0:
        if shift >= 0:
            val = (10 ** k) << shift
            exact = True
        else:
            num = 10 ** k
            den = 1 << (-shift)
            q, r = divmod(num, den)
            val = q + (1 if r != 0 else 0)
            exact = (r == 0)
    else:
        # 10^k = 1 / 10^(-k). shift = 127 - fl2 > 0
        num = 1 << shift
        den = 10 ** (-k)
        q, r = divmod(num, den)
        assert r != 0
        val = q + 1
        exact = False

    assert (1 << 127) <= val < (1 << 128), f"out of 128-bit range at k={k}"
    hi = val >> 64
    lo = val & ((1 << 64) - 1)
    entries.append((k, hi, lo))

out_path = Path(r"C:\Users\Admin\Desktop\workspace\sculta-reins-bench\bench\dragonbox_table.txt")
lines = [f"pub const DRAGONBOX_MIN_K: i32 = {k_min};",
         f"pub const DRAGONBOX_MAX_K: i32 = {k_max};",
         f"pub const DRAGONBOX_CACHE_LEN: usize = {len(entries)};",
         f"pub static DRAGONBOX_CACHE_HI: [u64; {len(entries)}] = ["]
for _, hi, _ in entries:
    lines.append(f"    0x{hi:016x},")
lines.append("];")
lines.append(f"pub static DRAGONBOX_CACHE_LO: [u64; {len(entries)}] = [")
for _, _, lo in entries:
    lines.append(f"    0x{lo:016x},")
lines.append("];")
out_path.write_text("\n".join(lines) + "\n", encoding="utf-8")
print(f"Wrote {len(entries)} verified 128-bit entries to {out_path}")
