//! L3+ Verus-proved zero-bounds-check ASCII decimal integer & OBJ face/group
//! formatting primitives into [`ProvedBuf<u8>`].
//!
//! Every function here is mathematically proved under `cargo reins verus`
//! (`--no-cheating`) to match [`crate::spec_mesh`] byte-for-byte with zero
//! bounds checks, zero capacity checks, and `unsafe_code = "forbid"`.

use reins_proved_ops::{
    ProvedBuf, array_set_unchecked, proved_add, proved_sub, proved_usize_to_u8,
};
use vstd::prelude::*;

use crate::dragonbox_tables::digits_200_pair;
use crate::spec_mesh::MAX_USIZE_DEC_BYTES;
#[cfg(verus_only)]
use crate::spec_mesh::{
    MAX_QUAD_LINE_BYTES, MAX_TRI_LINE_BYTES, spec_group_line, spec_quad_line, spec_tri_line,
    spec_usize_digits,
};

verus! {

/// Power-of-10 length upper bound for `spec_usize_digits`.
pub proof fn lemma_usize_digits_len_bound(v: nat)
    requires
        v <= u64::MAX as nat,
    ensures
        1 <= spec_usize_digits(v).len() <= MAX_USIZE_DEC_BYTES,
{
    lemma_digits_len_pow10(v, 20, 100_000_000_000_000_000_000nat);
}

proof fn lemma_digits_len_pow10(v: nat, k: nat, p: nat)
    requires
        k >= 1,
        v < p,
        (k == 1 ==> p == 10),
        (k == 2 ==> p == 100),
        (k == 3 ==> p == 1_000),
        (k == 4 ==> p == 10_000),
        (k == 5 ==> p == 100_000),
        (k == 6 ==> p == 1_000_000),
        (k == 7 ==> p == 10_000_000),
        (k == 8 ==> p == 100_000_000),
        (k == 9 ==> p == 1_000_000_000),
        (k == 10 ==> p == 10_000_000_000),
        (k == 11 ==> p == 100_000_000_000),
        (k == 12 ==> p == 1_000_000_000_000),
        (k == 13 ==> p == 10_000_000_000_000),
        (k == 14 ==> p == 100_000_000_000_000),
        (k == 15 ==> p == 1_000_000_000_000_000),
        (k == 16 ==> p == 10_000_000_000_000_000),
        (k == 17 ==> p == 100_000_000_000_000_000),
        (k == 18 ==> p == 1_000_000_000_000_000_000),
        (k == 19 ==> p == 10_000_000_000_000_000_000),
        (k == 20 ==> p == 100_000_000_000_000_000_000),
        k <= 20,
    ensures
        1 <= spec_usize_digits(v).len() <= k,
    decreases k,
{
    if v < 10 {
        assert(spec_usize_digits(v).len() == 1);
    } else {
        let next_k = (k - 1) as nat;
        let next_p = p / 10;
        assert(v / 10 < next_p);
        lemma_digits_len_pow10(v / 10, next_k, next_p);
    }
}

/// Base-100 decomposition lemma: `spec_usize_digits(v)` equals
/// `spec_usize_digits(v / 100) + [tens, ones]` for all `v >= 100`.
proof fn lemma_digits_base100(v: nat)
    requires
        v >= 100,
    ensures
        spec_usize_digits(v) =~= spec_usize_digits(v / 100) + seq![
            (48 + (((v % 100) / 10) as int)) as u8,
            (48 + (((v % 100) % 10) as int)) as u8,
        ],
{
    let q10 = v / 10;
    let r10 = v % 10;
    assert(q10 >= 10);
    assert(q10 / 10 == v / 100);
    assert(q10 % 10 == (v % 100) / 10);
    assert(r10 == (v % 100) % 10);
    assert(spec_usize_digits(v) == spec_usize_digits(q10).push((48 + (r10 as int)) as u8));
    assert(spec_usize_digits(q10) == spec_usize_digits(q10 / 10).push(
        (48 + ((q10 % 10) as int)) as u8,
    ));
}

/// Base-100 decomposition for two-digit numbers `10 <= v < 100`.
proof fn lemma_digits_two(v: nat)
    requires
        10 <= v < 100,
    ensures
        spec_usize_digits(v) =~= seq![
            (48 + ((v / 10) as int)) as u8,
            (48 + ((v % 10) as int)) as u8,
        ],
{
    assert(v / 10 < 10);
    assert(spec_usize_digits(v) == spec_usize_digits(v / 10).push((48 + ((v % 10) as int)) as u8));
}

/// Zero-alloc, zero-cast, Verus-verified `u64 -> usize` conversion for `v < 100`.
/// LLVM optimizes the 7-bit reconstruction to a single register move.
#[inline(always)]
pub(crate) fn proved_u64_small_to_usize(v: u64) -> (r: usize)
    requires
        v < 100,
    ensures
        r as nat == v as nat,
{
    let b0: usize = if (v & 1u64) != 0u64 { 1usize } else { 0usize };
    let b1: usize = if (v & 2u64) != 0u64 { 2usize } else { 0usize };
    let b2: usize = if (v & 4u64) != 0u64 { 4usize } else { 0usize };
    let b3: usize = if (v & 8u64) != 0u64 { 8usize } else { 0usize };
    let b4: usize = if (v & 16u64) != 0u64 { 16usize } else { 0usize };
    let b5: usize = if (v & 32u64) != 0u64 { 32usize } else { 0usize };
    let b6: usize = if (v & 64u64) != 0u64 { 64usize } else { 0usize };
    let r: usize = b0 | b1 | b2 | b3 | b4 | b5 | b6;
    proof {
        let bv0: u64 = if (v & 1u64) != 0u64 { 1u64 } else { 0u64 };
        let bv1: u64 = if (v & 2u64) != 0u64 { 2u64 } else { 0u64 };
        let bv2: u64 = if (v & 4u64) != 0u64 { 4u64 } else { 0u64 };
        let bv3: u64 = if (v & 8u64) != 0u64 { 8u64 } else { 0u64 };
        let bv4: u64 = if (v & 16u64) != 0u64 { 16u64 } else { 0u64 };
        let bv5: u64 = if (v & 32u64) != 0u64 { 32u64 } else { 0u64 };
        let bv6: u64 = if (v & 64u64) != 0u64 { 64u64 } else { 0u64 };
        assert((b0 | b1 | b2 | b3 | b4 | b5 | b6) == (b0 + b1 + b2 + b3 + b4 + b5 + b6)) by (bit_vector)
            requires
                (b0 == 0usize || b0 == 1usize),
                (b1 == 0usize || b1 == 2usize),
                (b2 == 0usize || b2 == 4usize),
                (b3 == 0usize || b3 == 8usize),
                (b4 == 0usize || b4 == 16usize),
                (b5 == 0usize || b5 == 32usize),
                (b6 == 0usize || b6 == 64usize),
        ;
        assert((bv0 + bv1 + bv2 + bv3 + bv4 + bv5 + bv6) == v) by (bit_vector)
            requires
                v < 100u64,
                bv0 == if (v & 1u64) != 0u64 { 1u64 } else { 0u64 },
                bv1 == if (v & 2u64) != 0u64 { 2u64 } else { 0u64 },
                bv2 == if (v & 4u64) != 0u64 { 4u64 } else { 0u64 },
                bv3 == if (v & 8u64) != 0u64 { 8u64 } else { 0u64 },
                bv4 == if (v & 16u64) != 0u64 { 16u64 } else { 0u64 },
                bv5 == if (v & 32u64) != 0u64 { 32u64 } else { 0u64 },
                bv6 == if (v & 64u64) != 0u64 { 64u64 } else { 0u64 },
        ;
    }
    r
}

/// Formats `val: u64` into a 20-byte stack scratch buffer `[u8; 20]` using
/// 2-digit lookups (`DIGITS_200`) with zero bounds checks, returning the start
/// index `start` such that `tmp[start..20]` equals `spec_usize_digits(val as nat)`.
#[inline(always)]
pub(crate) fn format_u64_into_scratch(val: u64, tmp: &mut [u8; 20]) -> (start: usize)
    ensures
        start < 20,
        final(tmp)@.subrange(start as int, 20) =~= spec_usize_digits(val as nat),
{
    let mut n: u64 = val;
    let mut pos: usize = 20;

    proof {
        lemma_usize_digits_len_bound(val as nat);
    }

    // Emit four digits per iteration. The two base-100 lookups share
    // the input, leaving a shorter serial chain for long significands.
    while n >= 10_000u64
        invariant
            0 <= pos <= 20,
            spec_usize_digits(val as nat) =~= spec_usize_digits(n as nat) + tmp@.subrange(
                pos as int,
                20,
            ),
            spec_usize_digits(val as nat).len() <= 20,
            spec_usize_digits(n as nat).len() >= 1,
        decreases n,
    {
        let mid = n / 100u64;
        let q = n / 10_000u64;
        proof {
            lemma_digits_base100(n as nat);
            lemma_digits_base100(mid as nat);
            assert(mid / 100 == q);
            assert(spec_usize_digits(n as nat).len() >= 5);
            assert(pos >= 5);
        }
        let (a, b) = digits_200_pair(proved_u64_small_to_usize(mid % 100u64));
        let (c, d) = digits_200_pair(proved_u64_small_to_usize(n % 100u64));
        pos = proved_sub(pos, 4);
        array_set_unchecked(tmp, pos, a);
        array_set_unchecked(tmp, proved_add(pos, 1), b);
        array_set_unchecked(tmp, proved_add(pos, 2), c);
        array_set_unchecked(tmp, proved_add(pos, 3), d);
        proof {
            assert(tmp@.subrange(pos as int, 20) =~= seq![a, b] + seq![c, d]
                + tmp@.subrange((pos + 4) as int, 20));
        }
        n = q;
    }

    if n >= 100u64 {
        let rem: u64 = n % 100u64;
        let q: u64 = n / 100u64;
        proof {
            lemma_digits_base100(n as nat);
            assert(spec_usize_digits(n as nat).len() >= 3);
            assert(pos >= 3);
        }
        let d2: usize = proved_u64_small_to_usize(rem);
        let (d_hi, d_lo) = digits_200_pair(d2);

        pos = proved_sub(pos, 2);
        array_set_unchecked(tmp, pos, d_hi);
        array_set_unchecked(tmp, proved_add(pos, 1), d_lo);
        n = q;
        proof {
            assert(tmp@.subrange(pos as int, 20) =~= seq![d_hi, d_lo] + tmp@.subrange(
                (pos + 2) as int,
                20,
            ));
        }
    }

    if n >= 10u64 {
        proof {
            lemma_digits_two(n as nat);
            assert(pos >= 2);
        }
        let d2: usize = proved_u64_small_to_usize(n);
        let (d_hi, d_lo) = digits_200_pair(d2);
        pos = proved_sub(pos, 2);
        array_set_unchecked(tmp, pos, d_hi);
        array_set_unchecked(tmp, proved_add(pos, 1), d_lo);
        proof {
            assert(tmp@.subrange(pos as int, 20) =~= seq![d_hi, d_lo] + tmp@.subrange(
                (pos + 2) as int,
                20,
            ));
        }
    } else {
        proof {
            assert(pos >= 1);
            assert(spec_usize_digits(n as nat) =~= seq![(48 + (n as int)) as u8]);
        }
        let d_usize: usize = proved_u64_small_to_usize(n);
        let ch: u8 = proved_usize_to_u8(proved_add(48usize, d_usize));
        pos = proved_sub(pos, 1);
        array_set_unchecked(tmp, pos, ch);
        proof {
            assert(tmp@.subrange(pos as int, 20) =~= seq![ch] + tmp@.subrange(
                (pos + 1) as int,
                20,
            ));
        }
    }

    pos
}

/// Emit a non-padded decimal prefix, then extend it two digits at a time.
#[inline(always)]
fn append_decimal_head(buf: &mut ProvedBuf<u8>, head: usize)
    requires
        head < 100,
        old(buf)@.len() + 2 <= old(buf).spec_cap(),
    ensures
        final(buf)@ =~= old(buf)@ + spec_usize_digits(head as nat),
        final(buf)@.len() <= old(buf)@.len() + 2,
        final(buf).spec_cap() == old(buf).spec_cap(),
{
    if head < 10usize {
        buf.push_unchecked(proved_usize_to_u8(proved_add(48usize, head)));
    } else {
        proof { lemma_digits_two(head as nat); }
        let (hi, lo) = digits_200_pair(head);
        buf.push2_unchecked(hi, lo);
    }
}

#[inline(always)]
fn append_decimal_tail(buf: &mut ProvedBuf<u8>, n: usize)
    requires
        n >= 100,
        old(buf)@.len() + 2 <= old(buf).spec_cap(),
    ensures
        forall|prefix: Seq<u8>| old(buf)@ == #[trigger] (prefix + spec_usize_digits(n as nat / 100))
            ==> final(buf)@ == prefix + spec_usize_digits(n as nat),
        final(buf)@.len() == old(buf)@.len() + 2,
        final(buf).spec_cap() == old(buf).spec_cap(),
{
    proof { lemma_digits_base100(n as nat); }
    let (hi, lo) = digits_200_pair(n % 100usize);
    buf.push2_unchecked(hi, lo);
    proof {
        assert forall|prefix: Seq<u8>| old(buf)@ == #[trigger] (prefix + spec_usize_digits(n as nat / 100))
            implies buf@ == prefix + spec_usize_digits(n as nat) by {
            assert(buf@ =~= prefix + spec_usize_digits(n as nat));
        }
    }
}

/// Appends decimal ASCII digits of `val: usize` directly into `ProvedBuf<u8>`
/// with zero bounds checks and zero capacity checks.
#[inline(always)]
pub(crate) fn append_usize_zero_check(buf: &mut ProvedBuf<u8>, val: usize)
    requires
        val <= u64::MAX,
        old(buf)@.len() + MAX_USIZE_DEC_BYTES <= old(buf).spec_cap(),
    ensures
        final(buf)@ =~= old(buf)@ + spec_usize_digits(val as nat),
        final(buf).spec_cap() == old(buf).spec_cap(),
{
    // Even the largest supported mesh (8,388,608 vertices) needs at most
    // four digit pairs. Write those directly, retaining a full-width fallback.
    if val < 100_000_000usize {
        let ghost prefix = buf@;
        if val >= 10_000usize {
            let top = val / 10_000usize;
            if top >= 100usize {
                append_decimal_head(buf, top / 100usize);
                append_decimal_tail(buf, top);
            } else {
                append_decimal_head(buf, top);
            }
            let mid = val / 100usize;
            proof {
                assert(mid / 100 == top);
                assert(buf@ == prefix + spec_usize_digits(mid as nat / 100));
            }
            append_decimal_tail(buf, mid);
        } else if val >= 100usize {
            append_decimal_head(buf, val / 100usize);
        } else {
            append_decimal_head(buf, val);
            return;
        }
        proof { assert(buf@ == prefix + spec_usize_digits(val as nat / 100)); }
        append_decimal_tail(buf, val);
        return;
    }

    let mut tmp: [u8; 20] = [0u8; 20];
    let mut n: usize = val;
    let mut pos: usize = 20;

    proof {
        lemma_usize_digits_len_bound(val as nat);
    }

    while n >= 100usize
        invariant
            0 <= pos <= 20,
            spec_usize_digits(val as nat) =~= spec_usize_digits(n as nat) + tmp@.subrange(
                pos as int,
                20,
            ),
            spec_usize_digits(val as nat).len() <= 20,
            spec_usize_digits(n as nat).len() >= 1,
        decreases n,
    {
        let rem: usize = n % 100usize;
        let q: usize = n / 100usize;
        proof {
            lemma_digits_base100(n as nat);
            assert(spec_usize_digits(n as nat).len() >= 3);
            assert(pos >= 3);
        }
        let (d_hi, d_lo) = digits_200_pair(rem);
        pos = proved_sub(pos, 2);
        array_set_unchecked(&mut tmp, pos, d_hi);
        array_set_unchecked(&mut tmp, proved_add(pos, 1), d_lo);
        n = q;
        proof {
            assert(tmp@.subrange(pos as int, 20) =~= seq![d_hi, d_lo] + tmp@.subrange(
                (pos + 2) as int,
                20,
            ));
        }
    }

    if n >= 10usize {
        proof {
            lemma_digits_two(n as nat);
            assert(pos >= 2);
        }
        let (d_hi, d_lo) = digits_200_pair(n);
        pos = proved_sub(pos, 2);
        array_set_unchecked(&mut tmp, pos, d_hi);
        array_set_unchecked(&mut tmp, proved_add(pos, 1), d_lo);
        proof {
            assert(tmp@.subrange(pos as int, 20) =~= seq![d_hi, d_lo] + tmp@.subrange(
                (pos + 2) as int,
                20,
            ));
        }
    } else {
        proof {
            assert(pos >= 1);
            assert(spec_usize_digits(n as nat) =~= seq![(48 + (n as int)) as u8]);
        }
        let ch: u8 = proved_usize_to_u8(proved_add(48usize, n));
        pos = proved_sub(pos, 1);
        array_set_unchecked(&mut tmp, pos, ch);
        proof {
            assert(tmp@.subrange(pos as int, 20) =~= seq![ch] + tmp@.subrange(
                (pos + 1) as int,
                20,
            ));
        }
    }

    let len: usize = proved_sub(20usize, pos);
    buf.extend_from_subslice_unchecked(&tmp, pos, len);
}

/// Appends an OBJ triangle face line `"f <a> <b> <c>\n"` directly into `ProvedBuf<u8>`
/// with zero bounds checks and zero capacity checks.
#[inline(always)]
pub(crate) fn append_tri_face_zero_check(
    buf: &mut ProvedBuf<u8>,
    a: usize,
    b: usize,
    c: usize,
)
    requires
        a <= u64::MAX,
        b <= u64::MAX,
        c <= u64::MAX,
        old(buf)@.len() + MAX_TRI_LINE_BYTES <= old(buf).spec_cap(),
    ensures
        final(buf)@ =~= old(buf)@ + spec_tri_line(a as nat, b as nat, c as nat),
        final(buf)@.len() <= old(buf)@.len() + MAX_TRI_LINE_BYTES,
        final(buf).spec_cap() == old(buf).spec_cap(),
{
    proof {
        lemma_usize_digits_len_bound(a as nat);
        lemma_usize_digits_len_bound(b as nat);
        lemma_usize_digits_len_bound(c as nat);
    }
    buf.push2_unchecked(b'f', b' ');
    append_usize_zero_check(buf, a);
    buf.push_unchecked(b' ');
    append_usize_zero_check(buf, b);
    buf.push_unchecked(b' ');
    append_usize_zero_check(buf, c);
    buf.push_unchecked(b'\n');
}

/// Appends an OBJ quad face line `"f <a> <b> <c> <d>\n"` directly into `ProvedBuf<u8>`
/// with zero bounds checks and zero capacity checks.
#[inline(always)]
pub(crate) fn append_quad_face_zero_check(
    buf: &mut ProvedBuf<u8>,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
)
    requires
        a <= u64::MAX,
        b <= u64::MAX,
        c <= u64::MAX,
        d <= u64::MAX,
        old(buf)@.len() + MAX_QUAD_LINE_BYTES <= old(buf).spec_cap(),
    ensures
        final(buf)@ =~= old(buf)@ + spec_quad_line(a as nat, b as nat, c as nat, d as nat),
        final(buf)@.len() <= old(buf)@.len() + MAX_QUAD_LINE_BYTES,
        final(buf).spec_cap() == old(buf).spec_cap(),
{
    proof {
        lemma_usize_digits_len_bound(a as nat);
        lemma_usize_digits_len_bound(b as nat);
        lemma_usize_digits_len_bound(c as nat);
        lemma_usize_digits_len_bound(d as nat);
    }
    buf.push2_unchecked(b'f', b' ');
    append_usize_zero_check(buf, a);
    buf.push_unchecked(b' ');
    append_usize_zero_check(buf, b);
    buf.push_unchecked(b' ');
    append_usize_zero_check(buf, c);
    buf.push_unchecked(b' ');
    append_usize_zero_check(buf, d);
    buf.push_unchecked(b'\n');
}

/// Appends an OBJ group header line `"g <name>\n"` directly into `ProvedBuf<u8>`.
#[inline(always)]
pub(crate) fn append_group_zero_check(buf: &mut ProvedBuf<u8>, name: &[u8])
    requires
        old(buf)@.len() + name@.len() + 3 <= old(buf).spec_cap(),
    ensures
        final(buf)@ =~= old(buf)@ + spec_group_line(name@),
        final(buf).spec_cap() == old(buf).spec_cap(),
{
    buf.push2_unchecked(b'g', b' ');
    buf.extend_from_subslice_unchecked(name, 0, name.len());
    buf.push_unchecked(b'\n');
}

/// Precondition-free public helper formatting any `usize` to exact ASCII decimal bytes.
pub fn format_usize_obj(val: usize) -> (out: Vec<u8>)
    ensures
        out@ =~= spec_usize_digits(val as nat),
{
    let mut buf = ProvedBuf::<u8>::with_capacity(MAX_USIZE_DEC_BYTES);
    append_usize_zero_check(&mut buf, val);
    buf.into_vec()
}

} // verus!
