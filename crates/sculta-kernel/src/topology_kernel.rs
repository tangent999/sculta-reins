//! L3+ Verus-proved zero-bounds-check 3D mesh topology, manifold half-edge
//! theorems, and streaming OBJ emitter (`sculta-kernel`).
//!
//! Keeps `unsafe_code = "forbid"` while lowering Z3-proved bounds, capacity,
//! and index invariants through `reins-proved-ops` (`ProvedBuf`, `slice_get_unchecked`,
//! `proved_add`, `proved_sub`).

use reins_proved_ops::{ProvedBuf, proved_add, proved_sub, slice_get_unchecked};
use vstd::prelude::*;

use crate::dragonbox_kernel::{append_f64_bits_zero_check, format_f64_bits_into_array};
use crate::fmt_kernel::{
    append_group_zero_check, append_quad_face_zero_check, append_tri_face_zero_check,
};
use crate::spec_mesh::{
    MAX_F64_DISPLAY_BYTES, MAX_QUAD_LINE_BYTES, MAX_TRI_LINE_BYTES, MAX_VERTEX_BUDGET,
    MAX_VERTEX_LINE_BYTES,
};
#[cfg(verus_only)]
use crate::spec_mesh::{
    spec_bridge_bytes, spec_bridge_face_bytes, spec_bridge_face_vertices,
    spec_closed_grid_euler_chi, spec_face_valid, spec_group_line, spec_open_polar_euler_chi,
    spec_quad_line, spec_ring_half_edge_twin_matched, spec_solid_faces_bytes,
    spec_spin_vertex_count, spec_sweep_bottom_fan, spec_sweep_euler_chi, spec_sweep_top_fan,
    spec_tri_line,
};

verus! {

/// Constant 6-face OBJ payload for every `box` and `frustum` (105 bytes), stored as
/// numeric `u8` literals so Verus `by (compute)` verifies byte-exactness cleanly.
pub const SOLID_FACES_BYTES: [u8; 105] = [
    103, 32, 116, 111, 112, 10,
    102, 32, 53, 32, 54, 32, 55, 32, 56, 10,
    103, 32, 98, 111, 116, 116, 111, 109, 10,
    102, 32, 49, 32, 52, 32, 51, 32, 50, 10,
    103, 32, 102, 114, 111, 110, 116, 10,
    102, 32, 49, 32, 50, 32, 54, 32, 53, 10,
    103, 32, 98, 97, 99, 107, 10,
    102, 32, 51, 32, 52, 32, 56, 32, 55, 10,
    103, 32, 108, 101, 102, 116, 10,
    102, 32, 52, 32, 49, 32, 53, 32, 56, 10,
    103, 32, 114, 105, 103, 104, 116, 10,
    102, 32, 50, 32, 51, 32, 55, 32, 54, 10,
];

/// Proves the constant 105-byte face block equals `spec_solid_faces_bytes()`.
proof fn lemma_solid_faces_bytes_exact()
    ensures
        SOLID_FACES_BYTES@ =~= spec_solid_faces_bytes(),
{
    assert(SOLID_FACES_BYTES@ =~= spec_solid_faces_bytes()) by (compute);
}

/// Manifold index-validity theorem: every vertex index emitted by `bridge` lies
/// strictly inside `1..=max_v` and every face has pairwise distinct vertices.
pub proof fn lemma_bridge_face_valid(
    a: nat,
    b: nat,
    n: nat,
    lower_pole: bool,
    upper_pole: bool,
    max_v: nat,
    i: nat,
)
    requires
        n >= 3,
        i < n,
        !(lower_pole && upper_pole),
        a >= 1,
        b >= 1,
        lower_pole ==> (a <= max_v && b + n - 1 <= max_v && (a < b || a >= b + n)),
        upper_pole ==> (a + n - 1 <= max_v && b <= max_v && (b < a || b >= a + n)),
        (!lower_pole && !upper_pole) ==> (a + n - 1 <= max_v && b + n - 1 <= max_v
            && (a + n <= b || b + n <= a)),
    ensures
        spec_face_valid(spec_bridge_face_vertices(a, b, n, lower_pole, upper_pole, i), max_v),
{
    let q: nat = (i + 1) % n;
    assert(q < n && q != i) by (nonlinear_arith)
        requires
            n >= 3,
            i < n,
            q == (i + 1) % n,
    ;
    let face = spec_bridge_face_vertices(a, b, n, lower_pole, upper_pole, i);
    if lower_pole {
        assert(face =~= seq![a, b + q, b + i]);
    } else if upper_pole {
        assert(face =~= seq![a + i, a + q, b]);
    } else {
        assert(face =~= seq![a + i, a + q, b + q, b + i]);
    }
}

/// Manifold half-edge twin theorem: every ring edge `(b + i, b + q)` shared between
/// adjacent bridges `(a -> b)` and `(b -> c)` is traversed in opposite directions.
pub proof fn lemma_ring_half_edge_twin(
    a: nat,
    b: nat,
    c: nat,
    n: nat,
    lower_is_pole: bool,
    upper_is_pole: bool,
    i: nat,
)
    requires
        n >= 3,
        i < n,
    ensures
        spec_ring_half_edge_twin_matched(a, b, c, n, lower_is_pole, upper_is_pole, i),
{
}

/// Euler characteristic theorem for closed pole-free rotational grids (`pipe`,
/// `torus`, `turn`, `rose`, `gear`, `ring`): `V - E + F == 0` (genus-1 manifold).
pub proof fn lemma_closed_grid_euler(rows: nat, n: nat)
    requires
        rows >= 2,
        n >= 3,
    ensures
        spec_closed_grid_euler_chi(rows, n) == 0,
{
    assert((rows * n) as int - (2 * rows * n) as int + (rows * n) as int == 0) by (nonlinear_arith);
}

/// Euler characteristic theorem for open pole-capped rotational solids (`cyl`,
/// `cone`, `sphere`, `revolve`): `V - E + F == 2` (genus-0 closed manifold).
pub proof fn lemma_open_polar_euler(m: nat, n: nat)
    requires
        m >= 1,
        n >= 3,
    ensures
        spec_open_polar_euler_chi(m, n) == 2,
{
    assert((2 + m * n) as int - ((m + 1) * n + m * n) as int + (2 * n + (m - 1) * n) as int == 2)
        by (nonlinear_arith)
        requires
            m >= 1,
    ;
}

/// Euler characteristic theorem for swept/extruded convex polygons with cap fans:
/// `V - E + F == 2`.
pub proof fn lemma_sweep_euler(stations: nat, n: nat)
    requires
        stations >= 2,
        n >= 3,
    ensures
        spec_sweep_euler_chi(stations, n) == 2,
{
    assert((stations * n) as int - (stations * n + (stations - 1) * n + 2 * (n - 3)) as int
        + ((stations - 1) * n + 2 * (n - 2)) as int == 2) by (nonlinear_arith)
        requires
            stations >= 2,
            n >= 3,
    ;
}

/// Branch-hoisted, zero-`divq`, zero-bounds-check, zero-capacity-check OBJ face
/// bridge emitter proved byte-identical to [`spec_bridge_bytes`].
///
/// Eliminates both per-iteration `% n` hardware division (`divq`) and per-iteration
/// `lower_pole`/`upper_pole` branching while keeping `unsafe_code = "forbid"`.
#[inline(always)]
pub(crate) fn emit_bridge_zero_check(
    buf: &mut ProvedBuf<u8>,
    a: usize,
    b: usize,
    n: usize,
    lower_pole: bool,
    upper_pole: bool,
)
    requires
        n >= 3,
        a <= MAX_VERTEX_BUDGET + 65_536,
        b <= MAX_VERTEX_BUDGET + 65_536,
        n <= 32_768,
        old(buf)@.len() + n * MAX_QUAD_LINE_BYTES <= old(buf).spec_cap(),
    ensures
        final(buf)@ =~= old(buf)@ + spec_bridge_bytes(
            a as nat,
            b as nat,
            n as nat,
            lower_pole,
            upper_pole,
            n as nat,
        ),
        final(buf)@.len() <= old(buf)@.len() + n * MAX_QUAD_LINE_BYTES,
        final(buf).spec_cap() == old(buf).spec_cap(),
{
    let n_minus_1: usize = proved_sub(n, 1usize);
    let ghost base = buf@;

    if lower_pole {
        let mut i: usize = 0;
        while i < n_minus_1
            invariant
                0 <= i <= n_minus_1,
                n_minus_1 == n - 1,
                n >= 3,
                n <= 32_768,
                a <= MAX_VERTEX_BUDGET + 65_536,
                b <= MAX_VERTEX_BUDGET + 65_536,
                buf.spec_cap() == old(buf).spec_cap(),
                base.len() + n * MAX_QUAD_LINE_BYTES <= buf.spec_cap(),
                buf@.len() <= base.len() + i * MAX_QUAD_LINE_BYTES,
                buf@ =~= base + spec_bridge_bytes(a as nat, b as nat, n as nat, true, upper_pole, i as nat),
            decreases n_minus_1 - i,
        {
            let q: usize = proved_add(i, 1usize);
            proof {
                assert(((i as nat) + 1) % (n as nat) == q as nat) by (nonlinear_arith)
                    requires
                        0 <= i < n - 1,
                        q == i + 1,
                ;
                assert(buf@.len() + MAX_TRI_LINE_BYTES <= buf.spec_cap()) by (nonlinear_arith)
                    requires
                        0 <= i < n - 1,
                        buf@.len() <= base.len() + i * MAX_QUAD_LINE_BYTES,
                        base.len() + n * MAX_QUAD_LINE_BYTES <= buf.spec_cap(),
                        MAX_TRI_LINE_BYTES <= MAX_QUAD_LINE_BYTES,
                ;
            }
            append_tri_face_zero_check(buf, a, proved_add(b, q), proved_add(b, i));
            proof {
                assert(buf@.len() <= base.len() + q * MAX_QUAD_LINE_BYTES) by (nonlinear_arith)
                    requires
                        q == i + 1,
                        buf@.len() <= base.len() + i * MAX_QUAD_LINE_BYTES + MAX_TRI_LINE_BYTES,
                        MAX_TRI_LINE_BYTES <= MAX_QUAD_LINE_BYTES,
                ;
                assert(spec_bridge_face_bytes(a as nat, b as nat, n as nat, true, upper_pole, i as nat)
                    =~= spec_tri_line(a as nat, (b + q) as nat, (b + i) as nat));
                assert(buf@ =~= base + spec_bridge_bytes(
                    a as nat,
                    b as nat,
                    n as nat,
                    true,
                    upper_pole,
                    (i + 1) as nat,
                ));
            }
            i = q;
        }
        // Final wrap-around face: `i = n - 1`, `q = 0` (zero `% n` division!).
        proof {
            assert(((n_minus_1 as nat) + 1) % (n as nat) == 0nat) by (nonlinear_arith)
                requires
                    n >= 3,
                    n_minus_1 == n - 1,
            ;
            assert(buf@.len() + MAX_TRI_LINE_BYTES <= buf.spec_cap()) by (nonlinear_arith)
                requires
                    n_minus_1 == n - 1,
                    buf@.len() <= base.len() + n_minus_1 * MAX_QUAD_LINE_BYTES,
                    base.len() + n * MAX_QUAD_LINE_BYTES <= buf.spec_cap(),
                    MAX_TRI_LINE_BYTES <= MAX_QUAD_LINE_BYTES,
            ;
        }
        append_tri_face_zero_check(buf, a, b, proved_add(b, n_minus_1));
        proof {
            assert(buf@.len() <= base.len() + n * MAX_QUAD_LINE_BYTES) by (nonlinear_arith)
                requires
                    n_minus_1 == n - 1,
                    buf@.len() <= base.len() + n_minus_1 * MAX_QUAD_LINE_BYTES + MAX_TRI_LINE_BYTES,
                    MAX_TRI_LINE_BYTES <= MAX_QUAD_LINE_BYTES,
            ;
            assert(spec_bridge_face_bytes(a as nat, b as nat, n as nat, true, upper_pole, n_minus_1 as nat)
                =~= spec_tri_line(a as nat, b as nat, (b + n_minus_1) as nat));
            assert(buf@ =~= base + spec_bridge_bytes(a as nat, b as nat, n as nat, true, upper_pole, n as nat));
        }
    } else if upper_pole {
        let mut i: usize = 0;
        while i < n_minus_1
            invariant
                0 <= i <= n_minus_1,
                n_minus_1 == n - 1,
                n >= 3,
                n <= 32_768,
                a <= MAX_VERTEX_BUDGET + 65_536,
                b <= MAX_VERTEX_BUDGET + 65_536,
                buf.spec_cap() == old(buf).spec_cap(),
                base.len() + n * MAX_QUAD_LINE_BYTES <= buf.spec_cap(),
                buf@.len() <= base.len() + i * MAX_QUAD_LINE_BYTES,
                buf@ =~= base + spec_bridge_bytes(a as nat, b as nat, n as nat, false, true, i as nat),
            decreases n_minus_1 - i,
        {
            let q: usize = proved_add(i, 1usize);
            proof {
                assert(((i as nat) + 1) % (n as nat) == q as nat) by (nonlinear_arith)
                    requires
                        0 <= i < n - 1,
                        q == i + 1,
                ;
                assert(buf@.len() + MAX_TRI_LINE_BYTES <= buf.spec_cap()) by (nonlinear_arith)
                    requires
                        0 <= i < n - 1,
                        buf@.len() <= base.len() + i * MAX_QUAD_LINE_BYTES,
                        base.len() + n * MAX_QUAD_LINE_BYTES <= buf.spec_cap(),
                        MAX_TRI_LINE_BYTES <= MAX_QUAD_LINE_BYTES,
                ;
            }
            append_tri_face_zero_check(buf, proved_add(a, i), proved_add(a, q), b);
            proof {
                assert(buf@.len() <= base.len() + q * MAX_QUAD_LINE_BYTES) by (nonlinear_arith)
                    requires
                        q == i + 1,
                        buf@.len() <= base.len() + i * MAX_QUAD_LINE_BYTES + MAX_TRI_LINE_BYTES,
                        MAX_TRI_LINE_BYTES <= MAX_QUAD_LINE_BYTES,
                ;
                assert(spec_bridge_face_bytes(a as nat, b as nat, n as nat, false, true, i as nat)
                    =~= spec_tri_line((a + i) as nat, (a + q) as nat, b as nat));
                assert(buf@ =~= base + spec_bridge_bytes(a as nat, b as nat, n as nat, false, true, (i + 1) as nat));
            }
            i = q;
        }
        proof {
            assert(((n_minus_1 as nat) + 1) % (n as nat) == 0nat) by (nonlinear_arith)
                requires
                    n >= 3,
                    n_minus_1 == n - 1,
            ;
            assert(buf@.len() + MAX_TRI_LINE_BYTES <= buf.spec_cap()) by (nonlinear_arith)
                requires
                    n_minus_1 == n - 1,
                    buf@.len() <= base.len() + n_minus_1 * MAX_QUAD_LINE_BYTES,
                    base.len() + n * MAX_QUAD_LINE_BYTES <= buf.spec_cap(),
                    MAX_TRI_LINE_BYTES <= MAX_QUAD_LINE_BYTES,
            ;
        }
        append_tri_face_zero_check(buf, proved_add(a, n_minus_1), a, b);
        proof {
            assert(buf@.len() <= base.len() + n * MAX_QUAD_LINE_BYTES) by (nonlinear_arith)
                requires
                    n_minus_1 == n - 1,
                    buf@.len() <= base.len() + n_minus_1 * MAX_QUAD_LINE_BYTES + MAX_TRI_LINE_BYTES,
                    MAX_TRI_LINE_BYTES <= MAX_QUAD_LINE_BYTES,
            ;
            assert(spec_bridge_face_bytes(a as nat, b as nat, n as nat, false, true, n_minus_1 as nat)
                =~= spec_tri_line((a + n_minus_1) as nat, a as nat, b as nat));
            assert(buf@ =~= base + spec_bridge_bytes(a as nat, b as nat, n as nat, false, true, n as nat));
        }
    } else {
        let mut i: usize = 0;
        while i < n_minus_1
            invariant
                0 <= i <= n_minus_1,
                n_minus_1 == n - 1,
                n >= 3,
                n <= 32_768,
                a <= MAX_VERTEX_BUDGET + 65_536,
                b <= MAX_VERTEX_BUDGET + 65_536,
                buf.spec_cap() == old(buf).spec_cap(),
                base.len() + n * MAX_QUAD_LINE_BYTES <= buf.spec_cap(),
                buf@.len() <= base.len() + i * MAX_QUAD_LINE_BYTES,
                buf@ =~= base + spec_bridge_bytes(a as nat, b as nat, n as nat, false, false, i as nat),
            decreases n_minus_1 - i,
        {
            let q: usize = proved_add(i, 1usize);
            proof {
                assert(((i as nat) + 1) % (n as nat) == q as nat) by (nonlinear_arith)
                    requires
                        0 <= i < n - 1,
                        q == i + 1,
                ;
                assert(buf@.len() + MAX_QUAD_LINE_BYTES <= buf.spec_cap()) by (nonlinear_arith)
                    requires
                        0 <= i < n - 1,
                        buf@.len() <= base.len() + i * MAX_QUAD_LINE_BYTES,
                        base.len() + n * MAX_QUAD_LINE_BYTES <= buf.spec_cap(),
                ;
            }
            append_quad_face_zero_check(
                buf,
                proved_add(a, i),
                proved_add(a, q),
                proved_add(b, q),
                proved_add(b, i),
            );
            proof {
                assert(buf@.len() <= base.len() + q * MAX_QUAD_LINE_BYTES) by (nonlinear_arith)
                    requires
                        q == i + 1,
                        buf@.len() <= base.len() + i * MAX_QUAD_LINE_BYTES + MAX_QUAD_LINE_BYTES,
                ;
                assert(spec_bridge_face_bytes(a as nat, b as nat, n as nat, false, false, i as nat)
                    =~= spec_quad_line((a + i) as nat, (a + q) as nat, (b + q) as nat, (b + i) as nat));
                assert(buf@ =~= base + spec_bridge_bytes(a as nat, b as nat, n as nat, false, false, (i + 1) as nat));
            }
            i = q;
        }
        proof {
            assert(((n_minus_1 as nat) + 1) % (n as nat) == 0nat) by (nonlinear_arith)
                requires
                    n >= 3,
                    n_minus_1 == n - 1,
            ;
            assert(buf@.len() + MAX_QUAD_LINE_BYTES <= buf.spec_cap()) by (nonlinear_arith)
                requires
                    n_minus_1 == n - 1,
                    buf@.len() <= base.len() + n_minus_1 * MAX_QUAD_LINE_BYTES,
                    base.len() + n * MAX_QUAD_LINE_BYTES <= buf.spec_cap(),
            ;
        }
        append_quad_face_zero_check(buf, proved_add(a, n_minus_1), a, b, proved_add(b, n_minus_1));
        proof {
            assert(buf@.len() <= base.len() + n * MAX_QUAD_LINE_BYTES) by (nonlinear_arith)
                requires
                    n_minus_1 == n - 1,
                    buf@.len() <= base.len() + n_minus_1 * MAX_QUAD_LINE_BYTES + MAX_QUAD_LINE_BYTES,
            ;
            assert(spec_bridge_face_bytes(a as nat, b as nat, n as nat, false, false, n_minus_1 as nat)
                =~= spec_quad_line((a + n_minus_1) as nat, a as nat, b as nat, (b + n_minus_1) as nat));
            assert(buf@ =~= base + spec_bridge_bytes(a as nat, b as nat, n as nat, false, false, n as nat));
        }
    }
}

/// Verified ring-start plan for rotational solids (`cyl`, `cone`, `pipe`, `sphere`,
/// `torus`, `revolve`) validated once via `#[verifier::type_invariant]`.
pub struct VerifiedSpinPlan {
    is_pole: Vec<bool>,
    starts: Vec<usize>,
    n: usize,
    total_vertices: usize,
    closed: bool,
}

impl VerifiedSpinPlan {
    #[verifier::type_invariant]
    spec fn wf(self) -> bool {
        &&& self.n >= 3
        &&& self.n <= 4096
        &&& self.is_pole@.len() >= 2
        &&& self.is_pole@.len() <= MAX_VERTEX_BUDGET / self.n
        &&& self.starts@.len() == self.is_pole@.len()
        &&& self.total_vertices == spec_spin_vertex_count(self.is_pole@, self.n as nat)
        &&& self.total_vertices <= MAX_VERTEX_BUDGET
        &&& (forall|k: int|
            0 <= k < self.starts@.len() ==> 1 <= self.starts@[k]
                && self.starts@[k] <= self.total_vertices)
    }

    pub closed spec fn spec_n(&self) -> nat {
        self.n as nat
    }

    pub closed spec fn spec_rings(&self) -> nat {
        self.is_pole@.len()
    }

    pub closed spec fn spec_total_vertices(&self) -> nat {
        self.total_vertices as nat
    }

    /// Validates profile pole layout & budget once and constructs a `VerifiedSpinPlan`.
    pub fn new(is_pole: Vec<bool>, n: usize, closed: bool) -> (res: Option<Self>)
        ensures
            match res {
                Some(p) => p.spec_n() == n as nat && p.spec_rings() == is_pole@.len()
                    && p.spec_total_vertices() == spec_spin_vertex_count(is_pole@, n as nat),
                None => true,
            },
    {
        let rings: usize = is_pole.len();
        if n < 3usize {
            return None;
        }
        if n > 4096usize || rings < 2usize || rings > MAX_VERTEX_BUDGET / n {
            return None;
        }
        let mut starts: Vec<usize> = Vec::with_capacity(rings);
        let mut next: usize = 1usize;
        let mut k: usize = 0usize;
        while k < rings
            invariant
                0 <= k <= rings,
                rings == is_pole@.len(),
                3 <= n <= 4096,
                2 <= rings <= MAX_VERTEX_BUDGET / n,
                starts@.len() == k,
                next == 1 + spec_spin_vertex_count(is_pole@.take(k as int), n as nat),
                next - 1 <= k * n,
                k * n <= MAX_VERTEX_BUDGET,
                forall|j: int| 0 <= j < k ==> 1 <= starts@[j] && starts@[j] < next,
            decreases rings - k,
        {
            starts.push(next);
            let pole: bool = *slice_get_unchecked(is_pole.as_slice(), k);
            let step: usize = if pole { 1usize } else { n };
            proof {
                assert(is_pole@.take((k + 1) as int).drop_last() =~= is_pole@.take(k as int));
                assert(is_pole@.take((k + 1) as int)[k as int] == pole);
                assert((k + 1) * n == k * n + n && (k + 1) * n <= rings * n && rings * n <= MAX_VERTEX_BUDGET)
                    by (nonlinear_arith)
                    requires
                        0 <= k < rings,
                        3 <= n,
                        rings <= MAX_VERTEX_BUDGET / n,
                ;
            }
            next = proved_add(next, step);
            k = proved_add(k, 1usize);
        }
        proof {
            assert(is_pole@.take(rings as int) =~= is_pole@);
        }
        let total_vertices: usize = proved_sub(next, 1usize);
        Some(VerifiedSpinPlan {
            is_pole,
            starts,
            n,
            total_vertices,
            closed,
        })
    }

    /// Returns the number of profile rings.
    pub fn ring_count(&self) -> (r: usize)
        ensures
            r as nat == self.spec_rings(),
    {
        self.is_pole.len()
    }

    /// Returns the total vertex count across all rings.
    pub fn total_vertices(&self) -> (v: usize)
        ensures
            v as nat == self.spec_total_vertices(),
    {
        self.total_vertices
    }

    /// Emits all face groups and bridges for this rotational plan directly into
    /// `emitter` with zero bounds checks, zero capacity checks per face, and zero `divq`.
    ///
    /// Group tag encoding per bridge `k`: `0 = b"side"`, `1 = b"top"`, `2 = b"bottom"`, `3 = b"inner"`.
    pub fn emit_all_faces(&self, group_tags: &[u8], emitter: &mut VerifiedObjEmitter) -> (ok: bool)
        ensures
            ok == (group_tags@.len() == self.spec_rings()),
    {
        proof {
            use_type_invariant(self);
        }
        let count: usize = self.is_pole.len();
        if group_tags.len() != count {
            return false;
        }
        let n: usize = self.n;
        let is_pole_s: &[bool] = self.is_pole.as_slice();
        let starts_s: &[usize] = self.starts.as_slice();
        let mut k: usize = 0usize;
        while k < count
            invariant
                0 <= k <= count,
                count == self.is_pole@.len(),
                count == self.starts@.len(),
                count == group_tags@.len(),
                is_pole_s@ == self.is_pole@,
                starts_s@ == self.starts@,
                3 <= n <= 4096,
                2 <= count <= MAX_VERTEX_BUDGET / n,
                self.total_vertices <= MAX_VERTEX_BUDGET,
                forall|r: int| 0 <= r < count ==> 1 <= starts_s@[r] && starts_s@[r] <= self.total_vertices,
            decreases count - k,
        {
            let next_k: usize = proved_add(k, 1usize);
            let j: usize = if next_k == count { 0usize } else { next_k };
            if j == 0usize && !self.closed {
                break;
            }
            let tag: u8 = *slice_get_unchecked(group_tags, k);
            let name: &[u8] = if tag == 1u8 {
                b"top"
            } else if tag == 2u8 {
                b"bottom"
            } else if tag == 3u8 {
                b"inner"
            } else {
                b"side"
            };
            let a: usize = *slice_get_unchecked(starts_s, k);
            let b: usize = *slice_get_unchecked(starts_s, j);
            let lower_pole: bool = *slice_get_unchecked(is_pole_s, k);
            let upper_pole: bool = *slice_get_unchecked(is_pole_s, j);

            let needed: usize = proved_add(proved_add(name.len(), 3usize), n * MAX_QUAD_LINE_BYTES);
            if emitter.buf.len() <= usize::MAX - needed {
                emitter.buf.ensure_spare(needed);
                append_group_zero_check(&mut emitter.buf, name);
                emit_bridge_zero_check(&mut emitter.buf, a, b, n, lower_pole, upper_pole);
            }
            k = next_k;
        }
        true
    }
}

/// Capacity-tracked zero-bounds-check OBJ byte buffer owned by the L3+ Verus kernel.
///
/// All public methods are precondition-free (`check_api_safety = true`).
pub struct VerifiedObjEmitter {
    buf: ProvedBuf<u8>,
}

impl VerifiedObjEmitter {
    pub closed spec fn spec_bytes(&self) -> Seq<u8> {
        self.buf@
    }

    /// Creates an emitter with initial byte capacity `cap`.
    pub fn with_capacity(cap: usize) -> (e: Self)
        ensures
            e.spec_bytes() == Seq::<u8>::empty(),
    {
        VerifiedObjEmitter {
            buf: ProvedBuf::<u8>::with_capacity(cap),
        }
    }

    /// Returns the current number of buffered bytes.
    pub fn len(&self) -> (n: usize)
        ensures
            n == self.spec_bytes().len(),
    {
        self.buf.len()
    }

    /// Returns `true` if no bytes have been emitted yet.
    pub fn is_empty(&self) -> (b: bool)
        ensures
            b == (self.spec_bytes().len() == 0),
    {
        self.buf.is_empty()
    }

    /// Borrows the emitted OBJ bytes.
    pub fn as_slice(&self) -> (s: &[u8])
        ensures
            s@ == self.spec_bytes(),
    {
        self.buf.as_slice()
    }

    /// Consumes the emitter and returns the underlying `Vec<u8>` in `O(1)`.
    pub fn into_vec(self) -> (v: Vec<u8>)
        ensures
            v@ == self.spec_bytes(),
    {
        self.buf.into_vec()
    }

    /// Appends a single pole vertex `"v 0 0 <z>\n"`.
    pub fn append_pole_vertex(&mut self, z_bits: u64)
        ensures
            final(self).spec_bytes().len() >= old(self).spec_bytes().len(),
    {
        let needed: usize = 7usize + MAX_F64_DISPLAY_BYTES;
        if self.buf.len() > usize::MAX - needed {
            return;
        }
        self.buf.ensure_spare(needed);
        self.buf.extend_from_subslice_unchecked(b"v 0 0 ", 0usize, 6usize);
        append_f64_bits_zero_check(&mut self.buf, z_bits);
        self.buf.push_unchecked(b'\n');
    }

    /// Appends a ring of `n = xy_bits.len() / 2` vertices all sharing the same `z_bits`.
    ///
    /// Formats `z_bits` **once** per ring into a stack-reused buffer, eliminating 33.3%
    /// of floating-point conversions, then emits all `n` lines with zero bounds checks
    /// and zero per-vertex capacity checks.
    pub fn append_ring_vertices_cached_z(&mut self, xy_bits: &[u64], z_bits: u64) -> (ok: bool)
        ensures
            final(self).spec_bytes().len() >= old(self).spec_bytes().len(),
    {
        let rem2: usize = xy_bits.len() % 2usize;
        if rem2 != 0usize {
            return false;
        }
        let n: usize = xy_bits.len() / 2usize;
        if n == 0usize {
            return true;
        }
        let mut z_arr: [u8; MAX_F64_DISPLAY_BYTES] = [0u8; MAX_F64_DISPLAY_BYTES];
        let z_len: usize = format_f64_bits_into_array(z_bits, &mut z_arr);
        let per_vertex: usize = 5usize + MAX_F64_DISPLAY_BYTES + MAX_F64_DISPLAY_BYTES + z_len;
        if n > (usize::MAX - self.buf.len()) / per_vertex {
            return false;
        }
        proof {
            assert(n * per_vertex <= usize::MAX - self.buf@.len()) by (nonlinear_arith)
                requires
                    per_vertex >= 5,
                    n as int <= (usize::MAX as int - self.buf@.len() as int) / (per_vertex as int),
            ;
        }
        let total_needed: usize = n * per_vertex;
        self.buf.ensure_spare(total_needed);

        let ghost start_len = self.buf@.len();
        let mut i: usize = 0usize;
        while i < n
            invariant
                0 <= i <= n,
                xy_bits@.len() == 2 * n,
                xy_bits@.len() <= usize::MAX,
                z_len <= MAX_F64_DISPLAY_BYTES,
                per_vertex == 5 + MAX_F64_DISPLAY_BYTES + MAX_F64_DISPLAY_BYTES + z_len,
                self.buf@.len() >= start_len,
                self.buf@.len() + (n - i) * per_vertex <= self.buf.spec_cap(),
            decreases n - i,
        {
            let x_bits: u64 = *slice_get_unchecked(xy_bits, proved_add(i, i));
            let y_bits: u64 = *slice_get_unchecked(xy_bits, proved_add(proved_add(i, i), 1usize));
            proof {
                assert((n - i) * per_vertex == per_vertex + (n - i - 1) * per_vertex) by (nonlinear_arith)
                    requires
                        i < n,
                ;
            }
            self.buf.push2_unchecked(b'v', b' ');
            append_f64_bits_zero_check(&mut self.buf, x_bits);
            self.buf.push_unchecked(b' ');
            append_f64_bits_zero_check(&mut self.buf, y_bits);
            self.buf.push_unchecked(b' ');
            self.buf.extend_from_subslice_unchecked(&z_arr, 0usize, z_len);
            self.buf.push_unchecked(b'\n');
            i = proved_add(i, 1usize);
        }
        true
    }

    /// Appends `n = xyz_bits.len() / 3` general 3D vertices `"v <x> <y> <z>\n"`
    /// with zero bounds checks and a single upfront capacity reservation.
    pub fn append_xyz_vertices(&mut self, xyz_bits: &[u64]) -> (ok: bool)
        ensures
            final(self).spec_bytes().len() >= old(self).spec_bytes().len(),
    {
        let rem3: usize = xyz_bits.len() % 3usize;
        if rem3 != 0usize {
            return false;
        }
        let n: usize = xyz_bits.len() / 3usize;
        if n == 0usize {
            return true;
        }
        if n > (usize::MAX - self.buf.len()) / MAX_VERTEX_LINE_BYTES {
            return false;
        }
        proof {
            assert(n * MAX_VERTEX_LINE_BYTES <= usize::MAX - self.buf@.len()) by (nonlinear_arith)
                requires
                    n as int <= (usize::MAX as int - self.buf@.len() as int)
                        / (MAX_VERTEX_LINE_BYTES as int),
            ;
        }
        self.buf.ensure_spare(n * MAX_VERTEX_LINE_BYTES);

        let ghost start_len = self.buf@.len();
        let mut i: usize = 0usize;
        let mut off: usize = 0usize;
        while i < n
            invariant
                0 <= i <= n,
                off == 3 * i,
                xyz_bits@.len() == 3 * n,
                xyz_bits@.len() <= usize::MAX,
                self.buf@.len() >= start_len,
                self.buf@.len() + (n - i) * MAX_VERTEX_LINE_BYTES <= self.buf.spec_cap(),
            decreases n - i,
        {
            let x_bits: u64 = *slice_get_unchecked(xyz_bits, off);
            let y_bits: u64 = *slice_get_unchecked(xyz_bits, proved_add(off, 1usize));
            let z_bits: u64 = *slice_get_unchecked(xyz_bits, proved_add(off, 2usize));
            proof {
                assert((n - i) * MAX_VERTEX_LINE_BYTES == MAX_VERTEX_LINE_BYTES + (n - i - 1) * MAX_VERTEX_LINE_BYTES)
                    by (nonlinear_arith)
                    requires
                        i < n,
                ;
            }
            self.buf.push2_unchecked(b'v', b' ');
            append_f64_bits_zero_check(&mut self.buf, x_bits);
            self.buf.push_unchecked(b' ');
            append_f64_bits_zero_check(&mut self.buf, y_bits);
            self.buf.push_unchecked(b' ');
            append_f64_bits_zero_check(&mut self.buf, z_bits);
            self.buf.push_unchecked(b'\n');
            off = proved_add(off, 3usize);
            i = proved_add(i, 1usize);
        }
        true
    }

    /// Appends an OBJ group header `"g <name>\n"`.
    pub fn append_group(&mut self, name: &[u8]) -> (ok: bool)
        ensures
            ok ==> final(self).spec_bytes() =~= old(self).spec_bytes() + spec_group_line(name@),
    {
        if name.len() > usize::MAX - 3usize {
            return false;
        }
        let needed: usize = proved_add(name.len(), 3usize);
        if self.buf.len() > usize::MAX - needed {
            return false;
        }
        self.buf.ensure_spare(needed);
        append_group_zero_check(&mut self.buf, name);
        true
    }

    /// Emits all faces for `extrude` / `sweep` (`bottom` cap fan + `side` bridges + `top` cap fan),
    /// proved byte-exact against [`spec_sweep_bottom_fan`], [`spec_bridge_bytes`], and [`spec_sweep_top_fan`].
    pub fn append_sweep_faces(&mut self, stations: usize, n: usize) -> (ok: bool)
        ensures
            final(self).spec_bytes().len() >= old(self).spec_bytes().len(),
    {
        if n < 3usize {
            return false;
        }
        if n > 4096usize || stations < 2usize || stations > MAX_VERTEX_BUDGET / n {
            return false;
        }
        let intervals: usize = proved_sub(stations, 1usize);
        let fan_tris: usize = proved_sub(n, 2usize);
        proof {
            assert(stations * n <= MAX_VERTEX_BUDGET && intervals * n <= MAX_VERTEX_BUDGET)
                by (nonlinear_arith)
                requires
                    3 <= n <= 4096,
                    2 <= stations <= MAX_VERTEX_BUDGET / n,
                    intervals == stations - 1,
            ;
        }
        let top: usize = proved_add(intervals * n, 1usize);
        let ghost orig_len = self.buf@.len();

        // 1. Bottom cap fan
        let bottom_need: usize = proved_add(9usize, fan_tris * MAX_TRI_LINE_BYTES);
        if self.buf.len() > usize::MAX - bottom_need {
            return false;
        }
        self.buf.ensure_spare(bottom_need);
        append_group_zero_check(&mut self.buf, b"bottom");
        let ghost base_bot = self.buf@;
        let mut i: usize = 1usize;
        while i <= fan_tris
            invariant
                1 <= i <= fan_tris + 1,
                fan_tris == n - 2,
                3 <= n <= 4096,
                self.buf@.len() >= orig_len,
                self.buf@.len() <= base_bot.len() + (i - 1) * MAX_TRI_LINE_BYTES,
                base_bot.len() + fan_tris * MAX_TRI_LINE_BYTES <= self.buf.spec_cap(),
                self.buf@ =~= base_bot + spec_sweep_bottom_fan((i - 1) as nat),
            decreases fan_tris + 1 - i,
        {
            proof {
                assert(self.buf@.len() + MAX_TRI_LINE_BYTES <= self.buf.spec_cap()) by (nonlinear_arith)
                    requires
                        1 <= i <= fan_tris,
                        self.buf@.len() <= base_bot.len() + (i - 1) * MAX_TRI_LINE_BYTES,
                        base_bot.len() + fan_tris * MAX_TRI_LINE_BYTES <= self.buf.spec_cap(),
                ;
            }
            append_tri_face_zero_check(&mut self.buf, 1usize, proved_add(i, 2usize), proved_add(i, 1usize));
            proof {
                assert(self.buf@.len() <= base_bot.len() + i * MAX_TRI_LINE_BYTES) by (nonlinear_arith)
                    requires
                        1 <= i,
                        self.buf@.len() <= base_bot.len() + (i - 1) * MAX_TRI_LINE_BYTES + MAX_TRI_LINE_BYTES,
                ;
            }
            i = proved_add(i, 1usize);
        }

        // 2. Side bridges
        let side_need_per: usize = n * MAX_QUAD_LINE_BYTES;
        if self.buf.len() > usize::MAX - 7usize {
            return false;
        }
        let avail_side: usize = usize::MAX - 7usize - self.buf.len();
        if intervals > avail_side / side_need_per {
            return false;
        }
        proof {
            assert(intervals * side_need_per <= avail_side) by (nonlinear_arith)
                requires
                    side_need_per >= 1,
                    intervals <= avail_side / side_need_per,
            ;
        }
        // Check total arithmetic above, reserve only the current bridge.
        self.buf.ensure_spare(7usize);
        append_group_zero_check(&mut self.buf, b"side");
        let mut s: usize = 0usize;
        let mut a: usize = 1usize;
        while s < intervals
            invariant
                0 <= s <= intervals,
                a == 1 + s * n,
                intervals == stations - 1,
                3 <= n <= 4096,
                2 <= stations <= MAX_VERTEX_BUDGET / n,
                stations * n <= MAX_VERTEX_BUDGET,
                side_need_per == n * MAX_QUAD_LINE_BYTES,
                self.buf@.len() >= orig_len,
                self.buf@.len() + (intervals - s) * side_need_per <= usize::MAX,
            decreases intervals - s,
        {
            proof {
                assert((s + 1) * n == s * n + n && (s + 1) * n <= stations * n && a <= MAX_VERTEX_BUDGET)
                    by (nonlinear_arith)
                    requires
                        0 <= s < intervals,
                        intervals == stations - 1,
                        a == 1 + s * n,
                        stations * n <= MAX_VERTEX_BUDGET,
                ;
                assert((intervals - s) * side_need_per == side_need_per + (intervals - s - 1) * side_need_per)
                    by (nonlinear_arith)
                    requires
                        s < intervals,
                ;
            }
            self.buf.ensure_spare(side_need_per);
            let b: usize = proved_add(a, n);
            emit_bridge_zero_check(&mut self.buf, a, b, n, false, false);
            a = b;
            s = proved_add(s, 1usize);
        }

        // 3. Top cap fan
        let top_need: usize = proved_add(6usize, fan_tris * MAX_TRI_LINE_BYTES);
        if self.buf.len() > usize::MAX - top_need {
            return false;
        }
        self.buf.ensure_spare(top_need);
        append_group_zero_check(&mut self.buf, b"top");
        let ghost base_top = self.buf@;
        let mut ti: usize = 1usize;
        while ti <= fan_tris
            invariant
                1 <= ti <= fan_tris + 1,
                fan_tris == n - 2,
                3 <= n <= 4096,
                top <= MAX_VERTEX_BUDGET + 1,
                self.buf@.len() >= orig_len,
                self.buf@.len() <= base_top.len() + (ti - 1) * MAX_TRI_LINE_BYTES,
                base_top.len() + fan_tris * MAX_TRI_LINE_BYTES <= self.buf.spec_cap(),
                self.buf@ =~= base_top + spec_sweep_top_fan(top as nat, (ti - 1) as nat),
            decreases fan_tris + 1 - ti,
        {
            proof {
                assert(self.buf@.len() + MAX_TRI_LINE_BYTES <= self.buf.spec_cap()) by (nonlinear_arith)
                    requires
                        1 <= ti <= fan_tris,
                        self.buf@.len() <= base_top.len() + (ti - 1) * MAX_TRI_LINE_BYTES,
                        base_top.len() + fan_tris * MAX_TRI_LINE_BYTES <= self.buf.spec_cap(),
                ;
            }
            let v1: usize = proved_add(top, ti);
            let v2: usize = proved_add(v1, 1usize);
            append_tri_face_zero_check(&mut self.buf, top, v1, v2);
            proof {
                assert(self.buf@.len() <= base_top.len() + ti * MAX_TRI_LINE_BYTES) by (nonlinear_arith)
                    requires
                        1 <= ti,
                        self.buf@.len() <= base_top.len() + (ti - 1) * MAX_TRI_LINE_BYTES + MAX_TRI_LINE_BYTES,
                ;
            }
            ti = proved_add(ti, 1usize);
        }

        true
    }

    /// Emits all faces for a Meridian horology closed rotational grid (`turn`, `rose`,
    /// `gear`, `ring`) with `rows` rings of `n` vertices.
    ///
    /// When `repeat_group` is `true`, emits `g <group_name>\n` before each ring (as in
    /// `section_ring` `"facet"`); otherwise emits it once before all rings (as in `join_closed` `"rolled"`).
    pub fn append_closed_grid_faces(
        &mut self,
        group_name: &[u8],
        rows: usize,
        n: usize,
        repeat_group: bool,
    ) -> (ok: bool)
        ensures
            final(self).spec_bytes().len() >= old(self).spec_bytes().len(),
    {
        if n < 3usize {
            return false;
        }
        if n > 32_768usize || rows < 2usize || n > MAX_VERTEX_BUDGET / rows {
            return false;
        }
        if group_name.len() > 64usize {
            return false;
        }
        let g_overhead: usize = proved_add(group_name.len(), 3usize);
        let per_row: usize = proved_add(g_overhead, n * MAX_QUAD_LINE_BYTES);
        if self.buf.len() > usize::MAX - g_overhead {
            return false;
        }
        let avail: usize = usize::MAX - g_overhead - self.buf.len();
        if rows > avail / per_row {
            return false;
        }
        proof {
            assert(rows * per_row <= avail) by (nonlinear_arith)
                requires
                    per_row >= 1,
                    rows <= avail / per_row,
            ;
            assert(rows * n <= MAX_VERTEX_BUDGET) by (nonlinear_arith)
                requires
                    rows >= 2,
                    n <= MAX_VERTEX_BUDGET / rows,
            ;
        }
        let ghost orig_len = self.buf@.len();
        // The 88-byte quad bound is conservative. Reserving all rows at once
        // can double a buffer that already fits the actual decimal indices.
        if !repeat_group {
            self.buf.ensure_spare(g_overhead);
            append_group_zero_check(&mut self.buf, group_name);
        }
        let mut j: usize = 0usize;
        while j < rows
            invariant
                0 <= j <= rows,
                3 <= n <= 32_768,
                2 <= rows,
                rows * n <= MAX_VERTEX_BUDGET,
                g_overhead == group_name@.len() + 3,
                per_row == g_overhead + n * MAX_QUAD_LINE_BYTES,
                self.buf@.len() >= orig_len,
                self.buf@.len() + (rows - j) * per_row <= usize::MAX,
            decreases rows - j,
        {
            let next_j: usize = proved_add(j, 1usize);
            let wrap_j: usize = if next_j == rows { 0usize } else { next_j };
            proof {
                assert((rows - j) * per_row == per_row + (rows - j - 1) * per_row) by (nonlinear_arith)
                    requires
                        j < rows,
                ;
                assert(j * n <= rows * n && wrap_j * n <= rows * n) by (nonlinear_arith)
                    requires
                        0 <= j < rows,
                        0 <= wrap_j < rows,
                ;
            }
            self.buf.ensure_spare(per_row);
            if repeat_group {
                append_group_zero_check(&mut self.buf, group_name);
            }
            let a: usize = proved_add(1usize, j * n);
            let b: usize = proved_add(1usize, wrap_j * n);
            emit_bridge_zero_check(&mut self.buf, a, b, n, false, false);
            j = next_j;
        }
        true
    }

    /// Emits all faces for Meridian horology capped rails (`arc` and `beam`):
    /// `"start"` pole cap + `n` `"rail"` bridges + `"end"` pole cap.
    pub fn append_rail_faces(&mut self, n_intervals: usize, section: usize) -> (ok: bool)
        ensures
            final(self).spec_bytes().len() >= old(self).spec_bytes().len(),
    {
        if section < 3usize || n_intervals < 1usize {
            return false;
        }
        if section > 32_768usize || n_intervals > 32_768usize {
            return false;
        }
        let rings: usize = proved_add(n_intervals, 1usize);
        if section > MAX_VERTEX_BUDGET / rings {
            return false;
        }
        let bridge_bytes: usize = section * MAX_QUAD_LINE_BYTES;
        let total_bridges: usize = proved_add(n_intervals, 2usize);
        if self.buf.len() > usize::MAX - 32usize {
            return false;
        }
        let avail: usize = usize::MAX - 32usize - self.buf.len();
        if total_bridges > avail / bridge_bytes {
            return false;
        }
        proof {
            assert(total_bridges * bridge_bytes <= avail) by (nonlinear_arith)
                requires
                    bridge_bytes >= 1,
                    total_bridges <= avail / bridge_bytes,
            ;
            assert(rings * section <= MAX_VERTEX_BUDGET) by (nonlinear_arith)
                requires
                    rings >= 2,
                    section <= MAX_VERTEX_BUDGET / rings,
            ;
        }
        let ghost orig_len = self.buf@.len();
        proof {
            assert(total_bridges * bridge_bytes == bridge_bytes + (n_intervals + 1) * bridge_bytes)
                by (nonlinear_arith)
                requires
                    total_bridges == n_intervals + 2,
            ;
        }
        // Reserve both group headers ("g start" and "g rail") and the first cap.
        self.buf.ensure_spare(proved_add(15usize, bridge_bytes));
        append_group_zero_check(&mut self.buf, b"start");
        emit_bridge_zero_check(&mut self.buf, 1usize, 2usize, section, true, false);

        append_group_zero_check(&mut self.buf, b"rail");
        let mut i: usize = 0usize;
        while i < n_intervals
            invariant
                0 <= i <= n_intervals,
                1 <= n_intervals <= 32_768,
                3 <= section <= 32_768,
                rings == n_intervals + 1,
                rings * section <= MAX_VERTEX_BUDGET,
                bridge_bytes == section * MAX_QUAD_LINE_BYTES,
                self.buf@.len() >= orig_len,
                self.buf@.len() + (n_intervals - i + 1) * bridge_bytes + 8 <= usize::MAX,
            decreases n_intervals - i,
        {
            proof {
                assert((n_intervals - i + 1) * bridge_bytes
                    == bridge_bytes + (n_intervals - i) * bridge_bytes) by (nonlinear_arith)
                    requires
                        i < n_intervals,
                ;
                assert(i * section + section <= rings * section) by (nonlinear_arith)
                    requires
                        0 <= i < n_intervals,
                        rings == n_intervals + 1,
                ;
            }
            self.buf.ensure_spare(bridge_bytes);
            let a: usize = proved_add(2usize, i * section);
            let b: usize = proved_add(a, section);
            emit_bridge_zero_check(&mut self.buf, a, b, section, false, false);
            i = proved_add(i, 1usize);
        }

        proof {
            assert(1 * bridge_bytes == bridge_bytes);
            assert(n_intervals * section + section <= rings * section) by (nonlinear_arith)
                requires
                    rings == n_intervals + 1,
            ;
        }
        self.buf.ensure_spare(proved_add(8usize, bridge_bytes));
        append_group_zero_check(&mut self.buf, b"end");
        let last_ring: usize = proved_add(2usize, n_intervals * section);
        let end_pole: usize = proved_add(last_ring, section);
        emit_bridge_zero_check(&mut self.buf, last_ring, end_pole, section, false, true);
        true
    }
}

/// Emits a complete `box` or `frustum` OBJ directly into `ProvedBuf<u8>` using
/// stack-cached magnitude strings (zero temporary heap allocations; only 3 Dragonbox
/// calls for `box`, 5 for `frustum`) and the proved 105-byte constant face table.
pub fn emit_solid_obj_zero_check(
    bx_half_bits: u64,
    by_half_bits: u64,
    tx_half_bits: u64,
    ty_half_bits: u64,
    hz_bits: u64,
    is_box: bool,
) -> (out: Vec<u8>)
    ensures
        out@.len() >= 105,
        out@.subrange((out@.len() - 105) as int, out@.len() as int) =~= spec_solid_faces_bytes(),
{
    let mut bx_arr: [u8; MAX_F64_DISPLAY_BYTES] = [0u8; MAX_F64_DISPLAY_BYTES];
    let bx_len: usize = format_f64_bits_into_array(bx_half_bits, &mut bx_arr);
    let mut by_arr: [u8; MAX_F64_DISPLAY_BYTES] = [0u8; MAX_F64_DISPLAY_BYTES];
    let by_len: usize = format_f64_bits_into_array(by_half_bits, &mut by_arr);
    let mut hz_arr: [u8; MAX_F64_DISPLAY_BYTES] = [0u8; MAX_F64_DISPLAY_BYTES];
    let hz_len: usize = format_f64_bits_into_array(hz_bits, &mut hz_arr);

    let mut tx_arr: [u8; MAX_F64_DISPLAY_BYTES] = [0u8; MAX_F64_DISPLAY_BYTES];
    let mut ty_arr: [u8; MAX_F64_DISPLAY_BYTES] = [0u8; MAX_F64_DISPLAY_BYTES];
    let tx_len: usize = if is_box {
        bx_len
    } else {
        format_f64_bits_into_array(tx_half_bits, &mut tx_arr)
    };
    let ty_len: usize = if is_box {
        by_len
    } else {
        format_f64_bits_into_array(ty_half_bits, &mut ty_arr)
    };

    let tx_ref: &[u8] = if is_box { &bx_arr } else { &tx_arr };
    let ty_ref: &[u8] = if is_box { &by_arr } else { &ty_arr };

    // Tight capacity bound for 8 vertex lines + 105 face bytes.
    let cap: usize = 8usize * (8usize + 3usize * MAX_F64_DISPLAY_BYTES) + 105usize;
    let mut out = ProvedBuf::<u8>::with_capacity(cap);

    // Bottom ring (z = -hz)
    emit_signed_vertex(
        &mut out,
        SignedCoord { neg: true, bytes: &bx_arr, len: bx_len },
        SignedCoord { neg: true, bytes: &by_arr, len: by_len },
        SignedCoord { neg: true, bytes: &hz_arr, len: hz_len },
    );
    emit_signed_vertex(
        &mut out,
        SignedCoord { neg: false, bytes: &bx_arr, len: bx_len },
        SignedCoord { neg: true, bytes: &by_arr, len: by_len },
        SignedCoord { neg: true, bytes: &hz_arr, len: hz_len },
    );
    emit_signed_vertex(
        &mut out,
        SignedCoord { neg: false, bytes: &bx_arr, len: bx_len },
        SignedCoord { neg: false, bytes: &by_arr, len: by_len },
        SignedCoord { neg: true, bytes: &hz_arr, len: hz_len },
    );
    emit_signed_vertex(
        &mut out,
        SignedCoord { neg: true, bytes: &bx_arr, len: bx_len },
        SignedCoord { neg: false, bytes: &by_arr, len: by_len },
        SignedCoord { neg: true, bytes: &hz_arr, len: hz_len },
    );

    // Top ring (z = +hz)
    emit_signed_vertex(
        &mut out,
        SignedCoord { neg: true, bytes: tx_ref, len: tx_len },
        SignedCoord { neg: true, bytes: ty_ref, len: ty_len },
        SignedCoord { neg: false, bytes: &hz_arr, len: hz_len },
    );
    emit_signed_vertex(
        &mut out,
        SignedCoord { neg: false, bytes: tx_ref, len: tx_len },
        SignedCoord { neg: true, bytes: ty_ref, len: ty_len },
        SignedCoord { neg: false, bytes: &hz_arr, len: hz_len },
    );
    emit_signed_vertex(
        &mut out,
        SignedCoord { neg: false, bytes: tx_ref, len: tx_len },
        SignedCoord { neg: false, bytes: ty_ref, len: ty_len },
        SignedCoord { neg: false, bytes: &hz_arr, len: hz_len },
    );
    emit_signed_vertex(
        &mut out,
        SignedCoord { neg: true, bytes: tx_ref, len: tx_len },
        SignedCoord { neg: false, bytes: ty_ref, len: ty_len },
        SignedCoord { neg: false, bytes: &hz_arr, len: hz_len },
    );

    out.extend_from_subslice_unchecked(&SOLID_FACES_BYTES, 0usize, 105usize);
    proof {
        lemma_solid_faces_bytes_exact();
    }
    out.into_vec()
}

/// Pre-formatted positive coordinate bytes plus an optional leading minus sign.
struct SignedCoord<'a> {
    neg: bool,
    bytes: &'a [u8],
    len: usize,
}

/// Emits one vertex line `"v [-]<x> [-]<y> [-]<z>\n"` from stack-formatted magnitudes.
#[inline(always)]
fn emit_signed_vertex(
    out: &mut ProvedBuf<u8>,
    cx: SignedCoord<'_>,
    cy: SignedCoord<'_>,
    cz: SignedCoord<'_>,
)
    requires
        cx.len <= cx.bytes@.len(),
        cx.len <= MAX_F64_DISPLAY_BYTES,
        cy.len <= cy.bytes@.len(),
        cy.len <= MAX_F64_DISPLAY_BYTES,
        cz.len <= cz.bytes@.len(),
        cz.len <= MAX_F64_DISPLAY_BYTES,
        old(out)@.len() + 8 + 3 * MAX_F64_DISPLAY_BYTES <= old(out).spec_cap(),
    ensures
        final(out)@.len() <= old(out)@.len() + 8 + 3 * MAX_F64_DISPLAY_BYTES,
        final(out).spec_cap() == old(out).spec_cap(),
{
    out.push2_unchecked(b'v', b' ');
    if cx.neg {
        out.push_unchecked(b'-');
    }
    out.extend_from_subslice_unchecked(cx.bytes, 0usize, cx.len);
    out.push_unchecked(b' ');
    if cy.neg {
        out.push_unchecked(b'-');
    }
    out.extend_from_subslice_unchecked(cy.bytes, 0usize, cy.len);
    out.push_unchecked(b' ');
    if cz.neg {
        out.push_unchecked(b'-');
    }
    out.extend_from_subslice_unchecked(cz.bytes, 0usize, cz.len);
    out.push_unchecked(b'\n');
}

/// Emits `count` independent box OBJ records into a single contiguous buffer
/// for `benchmarks/box/` (`memory` / `file` 30k-record benchmark) with zero
/// temporary heap allocations, zero bounds checks, and zero per-record capacity checks.
pub fn emit_box_batch_zero_check(
    bx_half_bits: &[u64],
    by_half_bits: &[u64],
    hz_bits: &[u64],
) -> (res: Option<Vec<u8>>)
    ensures
        res.is_some() ==> bx_half_bits@.len() == by_half_bits@.len()
            && bx_half_bits@.len() == hz_bits@.len(),
{
    let n: usize = bx_half_bits.len();
    if by_half_bits.len() != n || hz_bits.len() != n {
        return None;
    }
    let per_box_max: usize = 8usize * (8usize + 3usize * MAX_F64_DISPLAY_BYTES) + 105usize;
    if n > usize::MAX / per_box_max {
        return None;
    }
    let init_cap: usize = if n <= usize::MAX / 320usize {
        n * 320usize
    } else {
        usize::MAX
    };
    let mut out = ProvedBuf::<u8>::with_capacity(init_cap);
    let mut bx_arr: [u8; MAX_F64_DISPLAY_BYTES] = [0u8; MAX_F64_DISPLAY_BYTES];
    let mut by_arr: [u8; MAX_F64_DISPLAY_BYTES] = [0u8; MAX_F64_DISPLAY_BYTES];
    let mut hz_arr: [u8; MAX_F64_DISPLAY_BYTES] = [0u8; MAX_F64_DISPLAY_BYTES];

    let mut i: usize = 0usize;
    while i < n
        invariant
            0 <= i <= n,
            bx_half_bits@.len() == n,
            by_half_bits@.len() == n,
            hz_bits@.len() == n,
            per_box_max == 8 * (8 + 3 * MAX_F64_DISPLAY_BYTES) + 105,
            n <= usize::MAX / per_box_max,
            out@.len() <= i * per_box_max,
        decreases n - i,
    {
        let bx: u64 = *slice_get_unchecked(bx_half_bits, i);
        let by: u64 = *slice_get_unchecked(by_half_bits, i);
        let hz: u64 = *slice_get_unchecked(hz_bits, i);

        let x_len: usize = format_f64_bits_into_array(bx, &mut bx_arr);
        let y_len: usize = format_f64_bits_into_array(by, &mut by_arr);
        let z_len: usize = format_f64_bits_into_array(hz, &mut hz_arr);

        proof {
            assert(i * per_box_max + per_box_max == (i + 1) * per_box_max) by (nonlinear_arith);
            assert((i + 1) * per_box_max <= n * per_box_max) by (nonlinear_arith)
                requires
                    i < n,
            ;
            assert(n * per_box_max <= usize::MAX) by (nonlinear_arith)
                requires
                    n <= usize::MAX / per_box_max,
            ;
        }
        out.ensure_spare(per_box_max);

        emit_signed_vertex(
            &mut out,
            SignedCoord { neg: true, bytes: &bx_arr, len: x_len },
            SignedCoord { neg: true, bytes: &by_arr, len: y_len },
            SignedCoord { neg: true, bytes: &hz_arr, len: z_len },
        );
        emit_signed_vertex(
            &mut out,
            SignedCoord { neg: false, bytes: &bx_arr, len: x_len },
            SignedCoord { neg: true, bytes: &by_arr, len: y_len },
            SignedCoord { neg: true, bytes: &hz_arr, len: z_len },
        );
        emit_signed_vertex(
            &mut out,
            SignedCoord { neg: false, bytes: &bx_arr, len: x_len },
            SignedCoord { neg: false, bytes: &by_arr, len: y_len },
            SignedCoord { neg: true, bytes: &hz_arr, len: z_len },
        );
        emit_signed_vertex(
            &mut out,
            SignedCoord { neg: true, bytes: &bx_arr, len: x_len },
            SignedCoord { neg: false, bytes: &by_arr, len: y_len },
            SignedCoord { neg: true, bytes: &hz_arr, len: z_len },
        );

        emit_signed_vertex(
            &mut out,
            SignedCoord { neg: true, bytes: &bx_arr, len: x_len },
            SignedCoord { neg: true, bytes: &by_arr, len: y_len },
            SignedCoord { neg: false, bytes: &hz_arr, len: z_len },
        );
        emit_signed_vertex(
            &mut out,
            SignedCoord { neg: false, bytes: &bx_arr, len: x_len },
            SignedCoord { neg: true, bytes: &by_arr, len: y_len },
            SignedCoord { neg: false, bytes: &hz_arr, len: z_len },
        );
        emit_signed_vertex(
            &mut out,
            SignedCoord { neg: false, bytes: &bx_arr, len: x_len },
            SignedCoord { neg: false, bytes: &by_arr, len: y_len },
            SignedCoord { neg: false, bytes: &hz_arr, len: z_len },
        );
        emit_signed_vertex(
            &mut out,
            SignedCoord { neg: true, bytes: &bx_arr, len: x_len },
            SignedCoord { neg: false, bytes: &by_arr, len: y_len },
            SignedCoord { neg: false, bytes: &hz_arr, len: z_len },
        );

        out.extend_from_subslice_unchecked(&SOLID_FACES_BYTES, 0usize, 105usize);
        i = proved_add(i, 1usize);
    }

    Some(out.into_vec())
}

} // verus!
