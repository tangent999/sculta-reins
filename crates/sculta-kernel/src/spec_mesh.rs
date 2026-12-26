//! **PROTECTED VERUS SPECIFICATION (`spec_mesh.rs`)**
//!
//! Pure mathematical specifications for the L3+ Verus-proved 3D mesh topology,
//! manifold half-edge pairing, Euler characteristic theorems, and byte-exact
//! OBJ ASCII emission kernel (`sculta-kernel`).
//!
//! Protected by `reins.lock` (v3) and `.github/CODEOWNERS`.

use vstd::prelude::*;

verus! {

/// Maximum vertex budget (`8_388_608 = 2^23`) matching `sculta-rattle`.
pub const MAX_VERTEX_BUDGET: usize = 8_388_608;

/// Maximum ASCII decimal digits of any 64-bit `usize` (`18446744073709551615`).
pub const MAX_USIZE_DEC_BYTES: usize = 20;

/// Maximum bytes in a triangle face line `"f <a> <b> <c>\n"` (`2 + 20 + 1 + 20 + 1 + 20 + 1 = 65 <= 68`).
pub const MAX_TRI_LINE_BYTES: usize = 68;

/// Maximum bytes in a quad face line `"f <a> <b> <c> <d>\n"` (`2 + 20 + 1 + 20 + 1 + 20 + 1 + 20 + 1 = 86 <= 88`).
pub const MAX_QUAD_LINE_BYTES: usize = 88;

/// Maximum bytes in any finite Rust-Display `f64` string (`-0.` + up to 324 zeros + up to 20 digits <= 360).
pub const MAX_F64_DISPLAY_BYTES: usize = 360;

/// Maximum bytes in a vertex line `"v <x> <y> <z>\n"` (`2 + 360 + 1 + 360 + 1 + 360 + 1 = 1085 <= 1088`).
pub const MAX_VERTEX_LINE_BYTES: usize = 1088;

/// Exact ASCII decimal representation of any natural number `v`.
pub open spec fn spec_usize_digits(v: nat) -> Seq<u8>
    decreases v,
{
    if v < 10 {
        seq![(48 + (v as int)) as u8]
    } else {
        spec_usize_digits(v / 10).push((48 + ((v % 10) as int)) as u8)
    }
}

/// Exact OBJ triangle face line `"f <a> <b> <c>\n"`.
pub open spec fn spec_tri_line(a: nat, b: nat, c: nat) -> Seq<u8> {
    seq![b'f', b' '] + spec_usize_digits(a) + seq![b' '] + spec_usize_digits(b) + seq![b' ']
        + spec_usize_digits(c) + seq![b'\n']
}

/// Exact OBJ quad face line `"f <a> <b> <c> <d>\n"`.
pub open spec fn spec_quad_line(a: nat, b: nat, c: nat, d: nat) -> Seq<u8> {
    seq![b'f', b' '] + spec_usize_digits(a) + seq![b' '] + spec_usize_digits(b) + seq![b' ']
        + spec_usize_digits(c) + seq![b' '] + spec_usize_digits(d) + seq![b'\n']
}

/// Exact OBJ group header line `"g <name>\n"`.
pub open spec fn spec_group_line(name: Seq<u8>) -> Seq<u8> {
    seq![b'g', b' '] + name + seq![b'\n']
}

/// Exact single face emitted by `bridge(a, b, n, lower_pole, upper_pole)` at step `i`.
pub open spec fn spec_bridge_face_bytes(
    a: nat,
    b: nat,
    n: nat,
    lower_pole: bool,
    upper_pole: bool,
    i: nat,
) -> Seq<u8>
    recommends
        n >= 3,
        i < n,
{
    let q: nat = (i + 1) % n;
    if lower_pole {
        spec_tri_line(a, b + q, b + i)
    } else if upper_pole {
        spec_tri_line(a + i, a + q, b)
    } else {
        spec_quad_line(a + i, a + q, b + q, b + i)
    }
}

/// Exact concatenated OBJ face bytes emitted by `bridge` for indices `0..count`.
pub open spec fn spec_bridge_bytes(
    a: nat,
    b: nat,
    n: nat,
    lower_pole: bool,
    upper_pole: bool,
    count: nat,
) -> Seq<u8>
    recommends
        n >= 3,
        count <= n,
    decreases count,
{
    if count == 0 {
        Seq::<u8>::empty()
    } else {
        spec_bridge_bytes(a, b, n, lower_pole, upper_pole, (count - 1) as nat)
            + spec_bridge_face_bytes(a, b, n, lower_pole, upper_pole, (count - 1) as nat)
    }
}

/// Exact bottom cap fan emitted by `extrude`/`sweep`: `f 1 (i+2) (i+1)` for `i in 1..1+count`.
pub open spec fn spec_sweep_bottom_fan(count: nat) -> Seq<u8>
    decreases count,
{
    if count == 0 {
        Seq::<u8>::empty()
    } else {
        let i: nat = count;
        spec_sweep_bottom_fan((count - 1) as nat) + spec_tri_line(1, i + 2, i + 1)
    }
}

/// Exact top cap fan emitted by `extrude`/`sweep`: `f top (top+i) (top+i+1)` for `i in 1..1+count`.
pub open spec fn spec_sweep_top_fan(top: nat, count: nat) -> Seq<u8>
    decreases count,
{
    if count == 0 {
        Seq::<u8>::empty()
    } else {
        let i: nat = count;
        spec_sweep_top_fan(top, (count - 1) as nat) + spec_tri_line(top, top + i, top + i + 1)
    }
}

/// Exact 6 grouped faces of `box` and `frustum`.
pub open spec fn spec_solid_faces_bytes() -> Seq<u8> {
    spec_group_line(seq![b't', b'o', b'p']) + spec_quad_line(5, 6, 7, 8)
        + spec_group_line(seq![b'b', b'o', b't', b't', b'o', b'm']) + spec_quad_line(1, 4, 3, 2)
        + spec_group_line(seq![b'f', b'r', b'o', b'n', b't']) + spec_quad_line(1, 2, 6, 5)
        + spec_group_line(seq![b'b', b'a', b'c', b'k']) + spec_quad_line(3, 4, 8, 7)
        + spec_group_line(seq![b'l', b'e', b'f', b't']) + spec_quad_line(4, 1, 5, 8)
        + spec_group_line(seq![b'r', b'i', b'g', b'h', b't']) + spec_quad_line(2, 3, 7, 6)
}

/// Vertex count of a radial spin profile where pole rings contribute 1 vertex
/// and non-pole rings contribute `n` vertices.
pub open spec fn spec_spin_vertex_count(is_pole: Seq<bool>, n: nat) -> nat
    decreases is_pole.len(),
{
    if is_pole.len() == 0 {
        0
    } else {
        let last_cost: nat = if is_pole[is_pole.len() - 1] { 1 } else { n };
        spec_spin_vertex_count(is_pole.drop_last(), n) + last_cost
    }
}

/// Directed vertex tuple of face `i` in `bridge(a, b, n, lower_pole, upper_pole)`.
pub open spec fn spec_bridge_face_vertices(
    a: nat,
    b: nat,
    n: nat,
    lower_pole: bool,
    upper_pole: bool,
    i: nat,
) -> Seq<nat>
    recommends
        n >= 3,
        i < n,
{
    let q: nat = (i + 1) % n;
    if lower_pole {
        seq![a, b + q, b + i]
    } else if upper_pole {
        seq![a + i, a + q, b]
    } else {
        seq![a + i, a + q, b + q, b + i]
    }
}

/// Manifold validity predicate for a single face: every 1-based vertex index
/// lies strictly within `1..=max_v` and all vertices in the face are distinct.
pub open spec fn spec_face_valid(face: Seq<nat>, max_v: nat) -> bool {
    &&& (forall|k: int| 0 <= k < face.len() ==> 1 <= face[k] && face[k] <= max_v)
    &&& (forall|p: int, q: int| 0 <= p < q < face.len() ==> face[p] != face[q])
}

/// Half-edge twin law on an interior non-pole ring `b`:
/// the lower bridge `(a -> b)` emits directed edge `(b + q, b + i)` on ring `b`,
/// while the upper bridge `(b -> c)` emits its exact opposite directed twin `(b + i, b + q)`.
pub open spec fn spec_ring_half_edge_twin_matched(
    a: nat,
    b: nat,
    c: nat,
    n: nat,
    lower_is_pole: bool,
    upper_is_pole: bool,
    i: nat,
) -> bool
    recommends
        n >= 3,
        i < n,
{
    let f_below = spec_bridge_face_vertices(a, b, n, lower_is_pole, false, i);
    let f_above = spec_bridge_face_vertices(b, c, n, false, upper_is_pole, i);
    let q: nat = (i + 1) % n;
    // Below face traverses `(b+q) -> (b+i)`; above face traverses `(b+i) -> (b+q)`.
    let below_edge = if lower_is_pole {
        (f_below[1], f_below[2])
    } else {
        (f_below[2], f_below[3])
    };
    let above_edge = (f_above[0], f_above[1]);
    below_edge == (b + q, b + i) && above_edge == (b + i, b + q)
}

/// Euler characteristic for a closed pole-free rotational grid (`pipe`, `torus`,
/// `turn`, `rose`, `gear`, `ring`): `V = rows * n`, `E = 2 * rows * n`, `F = rows * n`,
/// yielding `V - E + F == 0` (genus-1 closed manifold).
pub open spec fn spec_closed_grid_euler_chi(rows: nat, n: nat) -> int {
    let v: int = (rows * n) as int;
    let e: int = (2 * rows * n) as int;
    let f: int = (rows * n) as int;
    v - e + f
}

/// Euler characteristic for an open pole-capped rotational solid (`cyl`, `cone`,
/// `sphere`, `revolve`) with `m >= 1` non-pole interior rings and 2 poles:
/// `V = 2 + m*n`, `E = (m + 1)*n + m*n`, `F = 2*n + (m - 1)*n`,
/// yielding `V - E + F == 2` (genus-0 closed sphere-topology manifold).
pub open spec fn spec_open_polar_euler_chi(m: nat, n: nat) -> int
    recommends
        m >= 1,
{
    let v: int = (2 + m * n) as int;
    let e: int = ((m + 1) * n + m * n) as int;
    let f: int = (2 * n + (m - 1) * n) as int;
    v - e + f
}

/// Euler characteristic for a swept/extruded strictly convex `n`-gon through
/// `stations >= 2` stations with fan caps:
/// `V = stations * n`, `E = stations * n + (stations - 1) * n + 2 * (n - 3)`,
/// `F = (stations - 1) * n + 2 * (n - 2)`, yielding `V - E + F == 2`.
pub open spec fn spec_sweep_euler_chi(stations: nat, n: nat) -> int
    recommends
        stations >= 2,
        n >= 3,
{
    let v: int = (stations * n) as int;
    let e: int = (stations * n + (stations - 1) * n + 2 * (n - 3)) as int;
    let f: int = ((stations - 1) * n + 2 * (n - 2)) as int;
    v - e + f
}

} // verus!
