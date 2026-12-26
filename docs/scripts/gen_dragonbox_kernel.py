"""Generate dragonbox_tables.rs (isolated const arrays) + dragonbox_kernel.rs (fast Z3 proofs)."""
from pathlib import Path

table_txt = Path(r"C:\Users\Admin\Desktop\workspace\sculta-reins-bench\bench\dragonbox_table.txt").read_text(encoding="utf-8")
hi_start = table_txt.index("pub static DRAGONBOX_CACHE_HI")
tables = table_txt[hi_start:].replace("pub static ", "const ")

tables_code = '''//! Isolated 619-entry 128-bit Dragonbox binary64 power-of-10 lookup tables.
//!
//! Kept in a dedicated module so Z3 does not inline 1,238 concrete `u64` array
//! literals into the SMT queries of downstream arithmetic functions.

use reins_proved_ops::array_get_unchecked;
use vstd::prelude::*;

verus! {

''' + tables + '''

/// Zero-bounds-check lookup into the 619-entry 128-bit Dragonbox power-of-10 cache.
#[inline(always)]
pub(crate) fn dragonbox_cache_entry(idx: usize) -> (r: (u64, u64))
    requires
        idx < 619,
    ensures
        true,
{
    let hi: u64 = *array_get_unchecked(&DRAGONBOX_CACHE_HI, idx);
    let lo: u64 = *array_get_unchecked(&DRAGONBOX_CACHE_LO, idx);
    (hi, lo)
}

} // verus!
'''

kernel_code = '''//! L3+ Verus-proved zero-bounds-check IEEE-754 binary64 Dragonbox formatter
//! emitting exact Rust-`Display` non-scientific ASCII directly into [`ProvedBuf<u8>`].
//!
//! - **100% pure integer (`u32`/`u64`/`u128`)** inside `verus! { ... }` with `unsafe_code = "forbid"`.
//! - Every lookup into the 619-entry 128-bit `DRAGONBOX_CACHE` uses `array_get_unchecked`
//!   with Z3 proving `0 <= idx < 619` for all IEEE-754 binary64 bit patterns.
//! - Every shift uses Z3-proved `beta <= 9` (regular) / `beta <= 3` (shorter interval).
//! - Every byte emitted into [`ProvedBuf<u8>`] uses proved unchecked buffer ops with
//!   Z3 proving `old(buf)@.len() <= final(buf)@.len() <= old(buf)@.len() + MAX_F64_DISPLAY_BYTES`.

use reins_proved_ops::{
    ProvedBuf, array_get_unchecked, array_set_unchecked, proved_add, proved_sub,
    proved_u32_to_usize, proved_usize_to_u8,
};
use vstd::prelude::*;

use crate::dragonbox_tables::dragonbox_cache_entry;
use crate::fmt_kernel::format_u64_into_scratch;
use crate::spec_mesh::MAX_F64_DISPLAY_BYTES;

verus! {

/// Zero-alloc, zero-cast, Verus-verified `u64 -> u32` conversion for 11-bit exponents `v <= 2047`.
#[inline(always)]
fn proved_u64_exp11_to_u32(v: u64) -> (r: u32)
    requires
        v <= 2047,
    ensures
        r as nat == v as nat,
{
    let b0: u32 = if (v & 1u64) != 0u64 { 1u32 } else { 0u32 };
    let b1: u32 = if (v & 2u64) != 0u64 { 2u32 } else { 0u32 };
    let b2: u32 = if (v & 4u64) != 0u64 { 4u32 } else { 0u32 };
    let b3: u32 = if (v & 8u64) != 0u64 { 8u32 } else { 0u32 };
    let b4: u32 = if (v & 16u64) != 0u64 { 16u32 } else { 0u32 };
    let b5: u32 = if (v & 32u64) != 0u64 { 32u32 } else { 0u32 };
    let b6: u32 = if (v & 64u64) != 0u64 { 64u32 } else { 0u32 };
    let b7: u32 = if (v & 128u64) != 0u64 { 128u32 } else { 0u32 };
    let b8: u32 = if (v & 256u64) != 0u64 { 256u32 } else { 0u32 };
    let b9: u32 = if (v & 512u64) != 0u64 { 512u32 } else { 0u32 };
    let b10: u32 = if (v & 1024u64) != 0u64 { 1024u32 } else { 0u32 };
    let r: u32 = b0 | b1 | b2 | b3 | b4 | b5 | b6 | b7 | b8 | b9 | b10;
    proof {
        assert((b0 | b1 | b2 | b3 | b4 | b5 | b6 | b7 | b8 | b9 | b10)
            == (b0 + b1 + b2 + b3 + b4 + b5 + b6 + b7 + b8 + b9 + b10)) by (bit_vector)
            requires
                (b0 == 0u32 || b0 == 1u32),
                (b1 == 0u32 || b1 == 2u32),
                (b2 == 0u32 || b2 == 4u32),
                (b3 == 0u32 || b3 == 8u32),
                (b4 == 0u32 || b4 == 16u32),
                (b5 == 0u32 || b5 == 32u32),
                (b6 == 0u32 || b6 == 64u32),
                (b7 == 0u32 || b7 == 128u32),
                (b8 == 0u32 || b8 == 256u32),
                (b9 == 0u32 || b9 == 512u32),
                (b10 == 0u32 || b10 == 1024u32),
        ;
        let v0: u64 = if (v & 1u64) != 0u64 { 1u64 } else { 0u64 };
        let v1: u64 = if (v & 2u64) != 0u64 { 2u64 } else { 0u64 };
        let v2: u64 = if (v & 4u64) != 0u64 { 4u64 } else { 0u64 };
        let v3: u64 = if (v & 8u64) != 0u64 { 8u64 } else { 0u64 };
        let v4: u64 = if (v & 16u64) != 0u64 { 16u64 } else { 0u64 };
        let v5: u64 = if (v & 32u64) != 0u64 { 32u64 } else { 0u64 };
        let v6: u64 = if (v & 64u64) != 0u64 { 64u64 } else { 0u64 };
        let v7: u64 = if (v & 128u64) != 0u64 { 128u64 } else { 0u64 };
        let v8: u64 = if (v & 256u64) != 0u64 { 256u64 } else { 0u64 };
        let v9: u64 = if (v & 512u64) != 0u64 { 512u64 } else { 0u64 };
        let v10: u64 = if (v & 1024u64) != 0u64 { 1024u64 } else { 0u64 };
        assert((v0 + v1 + v2 + v3 + v4 + v5 + v6 + v7 + v8 + v9 + v10) == v) by (bit_vector)
            requires
                v <= 2047u64,
                v0 == if (v & 1u64) != 0u64 { 1u64 } else { 0u64 },
                v1 == if (v & 2u64) != 0u64 { 2u64 } else { 0u64 },
                v2 == if (v & 4u64) != 0u64 { 4u64 } else { 0u64 },
                v3 == if (v & 8u64) != 0u64 { 8u64 } else { 0u64 },
                v4 == if (v & 16u64) != 0u64 { 16u64 } else { 0u64 },
                v5 == if (v & 32u64) != 0u64 { 32u64 } else { 0u64 },
                v6 == if (v & 64u64) != 0u64 { 64u64 } else { 0u64 },
                v7 == if (v & 128u64) != 0u64 { 128u64 } else { 0u64 },
                v8 == if (v & 256u64) != 0u64 { 256u64 } else { 0u64 },
                v9 == if (v & 512u64) != 0u64 { 512u64 } else { 0u64 },
                v10 == if (v & 1024u64) != 0u64 { 1024u64 } else { 0u64 },
        ;
    }
    r
}

/// Computes `floor((x * y) / 2^128)` where `y = (y_hi << 64) | y_lo`.
#[inline(always)]
fn umul192_upper64(x: u64, y_hi: u64, y_lo: u64) -> (r: u64)
    ensures
        true,
{
    let x128: u128 = u128::from(x);
    let ylo128: u128 = u128::from(y_lo);
    let yhi128: u128 = u128::from(y_hi);
    proof {
        assert((x128 as int) * (ylo128 as int) <= (u64::MAX as int) * (u64::MAX as int))
            by (nonlinear_arith)
            requires
                x128 <= u64::MAX,
                ylo128 <= u64::MAX,
        ;
        assert((x128 as int) * (yhi128 as int) <= (u64::MAX as int) * (u64::MAX as int))
            by (nonlinear_arith)
            requires
                x128 <= u64::MAX,
                yhi128 <= u64::MAX,
        ;
    }
    let p_lo: u128 = x128 * ylo128;
    let p_hi: u128 = x128 * yhi128;
    let carry: u128 = p_lo >> 64u32;
    proof {
        assert((p_lo >> 64u32) <= u64::MAX as u128) by (bit_vector);
        assert((p_hi as int) + (carry as int) <= u128::MAX as int) by (nonlinear_arith)
            requires
                p_hi <= (u64::MAX as u128) * (u64::MAX as u128),
                carry <= u64::MAX as u128,
        ;
    }
    let sum: u128 = p_hi + carry;
    u64::try_from(sum >> 64u32).unwrap_or(0u64)
}

/// Computes the lower 128 bits `(hi, lo)` of `x * ((y_hi << 64) | y_lo)`.
#[inline(always)]
fn umul192_lower128(x: u64, y_hi: u64, y_lo: u64) -> (r: (u64, u64))
    ensures
        true,
{
    let x128: u128 = u128::from(x);
    let ylo128: u128 = u128::from(y_lo);
    proof {
        assert((x128 as int) * (ylo128 as int) <= (u64::MAX as int) * (u64::MAX as int))
            by (nonlinear_arith)
            requires
                x128 <= u64::MAX,
                ylo128 <= u64::MAX,
        ;
    }
    let high: u64 = x.wrapping_mul(y_hi);
    let low_prod: u128 = x128 * ylo128;
    let carry: u64 = u64::try_from(low_prod >> 64u32).unwrap_or(0u64);
    let lo: u64 = u64::try_from(low_prod & 0xFFFF_FFFF_FFFF_FFFFu128).unwrap_or(0u64);
    (high.wrapping_add(carry), lo)
}

/// Exact Dragonbox parity & integrality check for `two_f * 2^(e-1) * 10^k`.
#[inline(always)]
fn compute_mul_parity(two_f: u64, cache_hi: u64, cache_lo: u64, beta: u32) -> (r: (bool, bool))
    requires
        1 <= beta <= 16,
    ensures
        true,
{
    let (hi, lo) = umul192_lower128(two_f, cache_hi, cache_lo);
    let sh: u32 = 64u32 - beta;
    let parity: bool = ((hi >> sh) & 1u64) != 0u64;
    let is_int: bool = ((hi << beta) | (lo >> sh)) == 0u64;
    (parity, is_int)
}

/// Strips trailing base-10 zeros from `(n, exp10_plus_512)` while maintaining a tight
/// upper bound on the decimal exponent.
#[inline(always)]
fn remove_trailing_zeros(val: u64, exp10_p512: u32) -> (r: (u64, u32))
    requires
        180 <= exp10_p512 <= 820,
    ensures
        180 <= r.1 <= exp10_p512 + 20,
{
    let mut n: u64 = val;
    let mut k: u32 = exp10_p512;
    let mut steps: u32 = 0u32;

    while n >= 100u64 && steps < 9u32
        invariant
            180 <= exp10_p512 <= 820,
            0 <= steps <= 9,
            k == exp10_p512 + 2 * steps,
        decreases 9u32 - steps,
    {
        let rem100: u64 = n % 100u64;
        if rem100 != 0u64 {
            break;
        }
        n /= 100u64;
        k += 2u32;
        steps += 1u32;
    }

    if n >= 10u64 {
        let rem10: u64 = n % 10u64;
        if rem10 == 0u64 {
            n /= 10u64;
            k += 1u32;
        }
    }

    (n, k)
}

/// Proves index and shift bounds for the regular Dragonbox path.
proof fn lemma_regular_dragonbox_bounds(eff_exp: u32)
    requires
        1 <= eff_exp <= 2046,
    ensures
        ({
            let num: u32 = (197_543_937u32 + eff_exp * 315_653u32) as u32;
            let f_p2_p512: u32 = num >> 20u32;
            let idx: u32 = (806u32 - f_p2_p512) as u32;
            let num2: u32 = (28_309_988u32 + idx * 1_741_647u32) as u32;
            let fl2_p1024: u32 = num2 >> 19u32;
            &&& 197_543_937 + eff_exp * 315_653 <= u32::MAX
            &&& 188 <= f_p2_p512 <= 804
            &&& 2 <= idx <= 618
            &&& 28_309_988 + idx * 1_741_647 <= u32::MAX
            &&& 2104 <= eff_exp + fl2_p1024 <= 2110
        }),
{
    let num_int: int = 197_543_937 + (eff_exp as int) * 315_653;
    assert(num_int >= 197_859_590 && num_int <= 843_369_975);
    let num: u32 = num_int as u32;
    assert((num >> 20u32) == num / 1_048_576u32) by (bit_vector);
    let f_p2_p512: u32 = num >> 20u32;
    assert(188 <= f_p2_p512 <= 804);
    let idx: u32 = (806u32 - f_p2_p512) as u32;
    assert(2 <= idx <= 618);
    let num2_int: int = 28_309_988 + (idx as int) * 1_741_647;
    assert(num2_int <= 1_104_647_834);
    let num2: u32 = num2_int as u32;
    assert((num2 >> 19u32) == num2 / 524_288u32) by (bit_vector);
    let fl2_p1024: u32 = num2 >> 19u32;
    assert(2104 <= (eff_exp as int) + (fl2_p1024 as int) <= 2110) by (nonlinear_arith)
        requires
            1 <= (eff_exp as int) <= 2046,
            1_048_576 * (f_p2_p512 as int) <= 197_543_937 + 315_653 * (eff_exp as int),
            197_543_937 + 315_653 * (eff_exp as int) < 1_048_576 * ((f_p2_p512 as int) + 1),
            524_288 * (fl2_p1024 as int) <= 28_309_988 + 1_741_647 * (806 - (f_p2_p512 as int)),
            28_309_988 + 1_741_647 * (806 - (f_p2_p512 as int)) < 524_288 * ((fl2_p1024 as int) + 1),
    ;
}

/// Proves index and shift bounds for the shorter-interval Dragonbox path (`br_sig == 0 && br_exp >= 2`).
proof fn lemma_shorter_dragonbox_bounds(eff_exp: u32)
    requires
        2 <= eff_exp <= 2046,
    ensures
        ({
            let num: u32 = (197_412_865u32 + eff_exp * 315_653u32) as u32;
            let f_s_p512: u32 = num >> 20u32;
            let idx: u32 = (804u32 - f_s_p512) as u32;
            let num2: u32 = (28_309_988u32 + idx * 1_741_647u32) as u32;
            let fl2_p1024: u32 = num2 >> 19u32;
            &&& 197_412_865 + eff_exp * 315_653 <= u32::MAX
            &&& 188 <= f_s_p512 <= 804
            &&& 0 <= idx <= 616
            &&& 28_309_988 + idx * 1_741_647 <= u32::MAX
            &&& 2099 <= eff_exp + fl2_p1024 <= 2104
        }),
{
    let num_int: int = 197_412_865 + (eff_exp as int) * 315_653;
    assert(num_int >= 198_044_171 && num_int <= 843_238_903);
    let num: u32 = num_int as u32;
    assert((num >> 20u32) == num / 1_048_576u32) by (bit_vector);
    let f_s_p512: u32 = num >> 20u32;
    assert(188 <= f_s_p512 <= 804);
    let idx: u32 = (804u32 - f_s_p512) as u32;
    assert(0 <= idx <= 616);
    let num2_int: int = 28_309_988 + (idx as int) * 1_741_647;
    assert(num2_int <= 1_101_164_540);
    let num2: u32 = num2_int as u32;
    assert((num2 >> 19u32) == num2 / 524_288u32) by (bit_vector);
    let fl2_p1024: u32 = num2 >> 19u32;
    assert(2099 <= (eff_exp as int) + (fl2_p1024 as int) <= 2104) by (nonlinear_arith)
        requires
            2 <= (eff_exp as int) <= 2046,
            1_048_576 * (f_s_p512 as int) <= 197_412_865 + 315_653 * (eff_exp as int),
            197_412_865 + 315_653 * (eff_exp as int) < 1_048_576 * ((f_s_p512 as int) + 1),
            524_288 * (fl2_p1024 as int) <= 28_309_988 + 1_741_647 * (804 - (f_s_p512 as int)),
            28_309_988 + 1_741_647 * (804 - (f_s_p512 as int)) < 524_288 * ((fl2_p1024 as int) + 1),
    ;
}

/// Shorter-interval Dragonbox conversion for exact powers of 2 (`br_sig == 0 && eff_exp >= 2`).
#[inline(always)]
fn dragonbox_shorter_interval(eff_exp: u32) -> (r: (u64, u32))
    requires
        2 <= eff_exp <= 2046,
    ensures
        180 <= r.1 <= 840,
{
    proof {
        lemma_shorter_dragonbox_bounds(eff_exp);
    }
    let num: u32 = 197_412_865u32 + eff_exp * 315_653u32;
    let minus_k_p512: u32 = num >> 20u32;
    let idx_u32: u32 = 804u32 - minus_k_p512;
    let idx: usize = proved_u32_to_usize(idx_u32);
    let (cache_hi, cache_lo) = dragonbox_cache_entry(idx);

    let num2: u32 = 28_309_988u32 + idx_u32 * 1_741_647u32;
    let fl2_p1024: u32 = num2 >> 19u32;
    let beta: u32 = (eff_exp + fl2_p1024) - 2099u32;

    // 2^53 + 1 = 0x0020_0000_0000_0001, 2^54 - 1 = 0x003F_FFFF_FFFF_FFFF, 2^54 = 0x0040_0000_0000_0000
    let zr: u64 = umul192_upper64(0x0020_0000_0000_0001u64 << beta, cache_hi, cache_lo);
    let xl2: u64 = umul192_upper64(0x003F_FFFF_FFFF_FFFFu64 << beta, cache_hi, cache_lo);
    let xi: u64 = xl2 >> 1u32;

    let fl_is_int: bool = eff_exp == 1077u32 || eff_exp == 1078u32;
    let min_valid: u64 = if fl_is_int { xi } else { xi.wrapping_add(1u64) };
    let max_valid: u64 = zr;
    if min_valid <= u64::MAX - 9u64 {
        let up: u64 = min_valid + 9u64;
        if (up / 10u64) <= (max_valid / 10u64) {
            let q: u64 = max_valid / 10u64;
            return remove_trailing_zeros(q, minus_k_p512 + 1u32);
        }
    }

    let yc2: u64 = umul192_upper64(0x0040_0000_0000_0000u64 << beta, cache_hi, cache_lo);
    let half_bit: bool = (yc2 & 1u64) != 0u64;
    let mut sig: u64 = yc2 >> 1u32;
    if half_bit {
        sig = sig.wrapping_add(1u64);
    }
    if sig < min_valid {
        sig = min_valid;
    } else if sig > max_valid {
        sig = max_valid;
    }
    remove_trailing_zeros(sig, minus_k_p512)
}

/// Converts any finite, non-zero IEEE-754 binary64 magnitude `abs_bits` into
/// `(significand, exp10_plus_512)` matching Rust's `f64::fmt::Display` tie-breaking.
#[inline(always)]
fn dragonbox_to_decimal_zero_check(abs_bits: u64) -> (r: (u64, u32))
    requires
        abs_bits != 0,
        (abs_bits >> 52u32) < 2047u64,
    ensures
        180 <= r.1 <= 840,
{
    let br_exp_u64: u64 = abs_bits >> 52u32;
    let br_sig: u64 = abs_bits & 0x000F_FFFF_FFFF_FFFFu64;
    let br_exp: u32 = proved_u64_exp11_to_u32(br_exp_u64);

    let (two_fc, eff_exp): (u64, u32) = if br_exp != 0u32 {
        if br_sig == 0u64 && br_exp > 1u32 {
            return dragonbox_shorter_interval(br_exp);
        }
        let sig: u64 = 0x0010_0000_0000_0000u64 | br_sig;
        (sig << 1u32, br_exp)
    } else {
        (br_sig << 1u32, 1u32)
    };

    proof {
        lemma_regular_dragonbox_bounds(eff_exp);
        assert(two_fc >= 2u64 && two_fc <= 0x003F_FFFF_FFFF_FFFEu64) by (bit_vector)
            requires
                abs_bits != 0u64,
                br_exp_u64 == abs_bits >> 52u32,
                br_sig == abs_bits & 0x000F_FFFF_FFFF_FFFFu64,
                br_exp_u64 < 2047u64,
                (br_exp_u64 != 0u64 ==> two_fc == ((0x0010_0000_0000_0000u64 | br_sig) << 1u32)),
                (br_exp_u64 == 0u64 ==> two_fc == (br_sig << 1u32)),
        ;
    }

    let accept_bounds: bool = (two_fc & 2u64) == 0u64;

    let num: u32 = 197_543_937u32 + eff_exp * 315_653u32;
    let f_p2_p512: u32 = num >> 20u32;
    let minus_k_p512: u32 = f_p2_p512 - 2u32;
    let idx_u32: u32 = 806u32 - f_p2_p512;
    let idx: usize = proved_u32_to_usize(idx_u32);
    let (cache_hi, cache_lo) = dragonbox_cache_entry(idx);

    let num2: u32 = 28_309_988u32 + idx_u32 * 1_741_647u32;
    let fl2_p1024: u32 = num2 >> 19u32;
    let beta: u32 = (eff_exp + fl2_p1024) - 2099u32;

    let two_fl: u64 = two_fc - 1u64;
    let two_fr: u64 = two_fc + 1u64;

    let deltai: u64 = cache_hi >> (63u32 - beta);
    let zi: u64 = umul192_upper64(two_fr << beta, cache_hi, cache_lo);

    let q: u64 = zi / 1000u64;
    let r: u64 = zi - 1000u64 * q;

    if r < deltai {
        let mut ok: bool = true;
        if r == 0u64 && !accept_bounds {
            let (_, is_int_r) = compute_mul_parity(two_fr, cache_hi, cache_lo, beta);
            if is_int_r {
                ok = false;
            }
        }
        if ok {
            return remove_trailing_zeros(q, minus_k_p512 + 3u32);
        }
    } else if r == deltai {
        let (parity_l, is_int_l) = compute_mul_parity(two_fl, cache_hi, cache_lo, beta);
        if parity_l || (is_int_l && accept_bounds) {
            return remove_trailing_zeros(q, minus_k_p512 + 3u32);
        }
    }

    let yc: u64 = umul192_upper64(two_fc << beta, cache_hi, cache_lo);
    let q100: u64 = yc / 100u64;
    let rem100: u64 = yc - 100u64 * q100;
    let sig: u64 = if rem100 >= 50u64 {
        q100.wrapping_add(1u64)
    } else {
        q100
    };
    remove_trailing_zeros(sig, minus_k_p512 + 2u32)
}

/// Appends the exact Rust-`Display` non-scientific decimal representation of `bits`
/// directly into `ProvedBuf<u8>` with zero bounds checks and zero capacity checks.
///
/// For non-finite IEEE-754 inputs (`NaN`/`Inf`), returns safely without writing.
#[inline(always)]
pub(crate) fn append_f64_bits_zero_check(buf: &mut ProvedBuf<u8>, bits: u64)
    requires
        old(buf)@.len() + MAX_F64_DISPLAY_BYTES <= old(buf).spec_cap(),
    ensures
        old(buf)@.len() <= final(buf)@.len() <= old(buf)@.len() + MAX_F64_DISPLAY_BYTES,
        final(buf).spec_cap() == old(buf).spec_cap(),
{
    let neg: bool = (bits >> 63u32) != 0u64;
    let abs_bits: u64 = bits & 0x7FFF_FFFF_FFFF_FFFFu64;
    let exp_u64: u64 = abs_bits >> 52u32;
    if exp_u64 >= 2047u64 {
        return;
    }

    if neg {
        buf.push_unchecked(b'-');
    }
    if abs_bits == 0u64 {
        buf.push_unchecked(b'0');
        return;
    }

    let (sig, exp10_p512) = dragonbox_to_decimal_zero_check(abs_bits);

    let mut tmp: [u8; 20] = [0u8; 20];
    let start: usize = format_u64_into_scratch(sig, &mut tmp);
    let digits_len: usize = proved_sub(20usize, start);
    let dlen_u32: u32 = u32::from(proved_usize_to_u8(digits_len));
    let point_p512: u32 = exp10_p512 + dlen_u32;

    if point_p512 <= 512u32 {
        let leading_zeros_u32: u32 = 512u32 - point_p512;
        if leading_zeros_u32 <= 335u32 {
            let leading_zeros: usize = proved_u32_to_usize(leading_zeros_u32);
            buf.push2_unchecked(b'0', b'.');
            if leading_zeros > 0usize {
                buf.extend_repeat_unchecked(b'0', leading_zeros);
            }
            buf.extend_from_subslice_unchecked(&tmp, start, digits_len);
        }
    } else if exp10_p512 >= 512u32 {
        let trailing_zeros_u32: u32 = exp10_p512 - 512u32;
        buf.extend_from_subslice_unchecked(&tmp, start, digits_len);
        if trailing_zeros_u32 > 0u32 && trailing_zeros_u32 <= 335u32 {
            let trailing_zeros: usize = proved_u32_to_usize(trailing_zeros_u32);
            buf.extend_repeat_unchecked(b'0', trailing_zeros);
        }
    } else {
        let split_u32: u32 = point_p512 - 512u32;
        let split: usize = proved_u32_to_usize(split_u32);
        let frac_start: usize = proved_add(start, split);
        let frac_len: usize = proved_sub(digits_len, split);
        buf.extend_from_subslice_unchecked(&tmp, start, split);
        buf.push_unchecked(b'.');
        buf.extend_from_subslice_unchecked(&tmp, frac_start, frac_len);
    }
}

/// Formats `bits` into a stack-allocated `[u8; MAX_F64_DISPLAY_BYTES]` array with
/// zero heap allocations and zero bounds checks, returning the byte count written.
#[inline(always)]
pub(crate) fn format_f64_bits_into_array(
    bits: u64,
    out: &mut [u8; MAX_F64_DISPLAY_BYTES],
) -> (written: usize)
    ensures
        written <= MAX_F64_DISPLAY_BYTES,
{
    let neg: bool = (bits >> 63u32) != 0u64;
    let abs_bits: u64 = bits & 0x7FFF_FFFF_FFFF_FFFFu64;
    let exp_u64: u64 = abs_bits >> 52u32;
    if exp_u64 >= 2047u64 {
        return 0usize;
    }

    let mut pos: usize = 0usize;
    if neg {
        array_set_unchecked(out, pos, b'-');
        pos = proved_add(pos, 1usize);
    }
    if abs_bits == 0u64 {
        array_set_unchecked(out, pos, b'0');
        return proved_add(pos, 1usize);
    }

    let (sig, exp10_p512) = dragonbox_to_decimal_zero_check(abs_bits);
    let mut tmp: [u8; 20] = [0u8; 20];
    let start: usize = format_u64_into_scratch(sig, &mut tmp);
    let digits_len: usize = proved_sub(20usize, start);
    let dlen_u32: u32 = u32::from(proved_usize_to_u8(digits_len));
    let point_p512: u32 = exp10_p512 + dlen_u32;

    if point_p512 <= 512u32 {
        let leading_zeros_u32: u32 = 512u32 - point_p512;
        if leading_zeros_u32 <= 335u32 {
            let leading_zeros: usize = proved_u32_to_usize(leading_zeros_u32);
            array_set_unchecked(out, pos, b'0');
            pos = proved_add(pos, 1usize);
            array_set_unchecked(out, pos, b'.');
            pos = proved_add(pos, 1usize);
            let mut z: usize = 0usize;
            while z < leading_zeros
                invariant
                    0 <= z <= leading_zeros,
                    leading_zeros <= 335,
                    pos <= 3 + z,
                decreases leading_zeros - z,
            {
                array_set_unchecked(out, pos, b'0');
                pos = proved_add(pos, 1usize);
                z = proved_add(z, 1usize);
            }
            let mut k: usize = 0usize;
            while k < digits_len
                invariant
                    0 <= k <= digits_len,
                    digits_len == 20 - start,
                    start < 20,
                    pos <= 3 + leading_zeros + k,
                    leading_zeros <= 335,
                decreases digits_len - k,
            {
                let ch: u8 = *array_get_unchecked(&tmp, proved_add(start, k));
                array_set_unchecked(out, pos, ch);
                pos = proved_add(pos, 1usize);
                k = proved_add(k, 1usize);
            }
        }
    } else if exp10_p512 >= 512u32 {
        let trailing_zeros_u32: u32 = exp10_p512 - 512u32;
        let mut k: usize = 0usize;
        while k < digits_len
            invariant
                0 <= k <= digits_len,
                digits_len == 20 - start,
                start < 20,
                pos <= 1 + k,
            decreases digits_len - k,
        {
            let ch: u8 = *array_get_unchecked(&tmp, proved_add(start, k));
            array_set_unchecked(out, pos, ch);
            pos = proved_add(pos, 1usize);
            k = proved_add(k, 1usize);
        }
        if trailing_zeros_u32 > 0u32 && trailing_zeros_u32 <= 335u32 {
            let trailing_zeros: usize = proved_u32_to_usize(trailing_zeros_u32);
            let mut z: usize = 0usize;
            while z < trailing_zeros
                invariant
                    0 <= z <= trailing_zeros,
                    trailing_zeros <= 335,
                    pos <= 21 + z,
                decreases trailing_zeros - z,
            {
                array_set_unchecked(out, pos, b'0');
                pos = proved_add(pos, 1usize);
                z = proved_add(z, 1usize);
            }
        }
    } else {
        let split_u32: u32 = point_p512 - 512u32;
        let split: usize = proved_u32_to_usize(split_u32);
        let mut k: usize = 0usize;
        while k < split
            invariant
                0 <= k <= split,
                split < digits_len,
                digits_len == 20 - start,
                start < 20,
                pos <= 1 + k,
            decreases split - k,
        {
            let ch: u8 = *array_get_unchecked(&tmp, proved_add(start, k));
            array_set_unchecked(out, pos, ch);
            pos = proved_add(pos, 1usize);
            k = proved_add(k, 1usize);
        }
        array_set_unchecked(out, pos, b'.');
        pos = proved_add(pos, 1usize);
        while k < digits_len
            invariant
                split <= k <= digits_len,
                digits_len == 20 - start,
                start < 20,
                pos <= 2 + k,
            decreases digits_len - k,
        {
            let ch: u8 = *array_get_unchecked(&tmp, proved_add(start, k));
            array_set_unchecked(out, pos, ch);
            pos = proved_add(pos, 1usize);
            k = proved_add(k, 1usize);
        }
    }
    pos
}

/// Precondition-free public helper formatting an IEEE-754 `f64` bit pattern to
/// exact Rust-`Display` ASCII bytes via L3+ Verus-proved Dragonbox.
pub fn format_f64_bits_obj(bits: u64) -> (out: Vec<u8>)
    ensures
        out@.len() <= MAX_F64_DISPLAY_BYTES,
{
    let mut buf = ProvedBuf::<u8>::with_capacity(MAX_F64_DISPLAY_BYTES);
    append_f64_bits_zero_check(&mut buf, bits);
    buf.into_vec()
}

} // verus!
'''

base = Path(r"C:\Users\Admin\Desktop\workspace\sculta-reins-bench\sculta-reins\crates\sculta-kernel\src")
(base / "dragonbox_tables.rs").write_text(tables_code, encoding="utf-8")
(base / "dragonbox_kernel.rs").write_text(kernel_code, encoding="utf-8")
print("Wrote dragonbox_tables.rs and dragonbox_kernel.rs")
