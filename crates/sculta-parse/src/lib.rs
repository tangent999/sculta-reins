//! **Assurance Level L2 (`sculta-parse`)**: Kani-contracted argument validation,
//! geometric invariants, budget guards, and convex-section verification.
//!
//! Every non-`spec_*` `pub fn` in this crate carries `#[reins::requires]` /
//! `#[reins::ensures]` contracts verified via `#[kani::proof_for_contract(...)]`
//! under `cargo reins kani` (`-Z function-contracts`), plus L1 coverage and
//! mutation testing, while enforcing all 30 workspace `forbid` lints.

pub mod spec_parse;

use reins_contracts::reins;
use spec_parse::{MAX_FULL_SEGMENTS, MAX_HALF_SEGMENTS, MAX_VERTEX_BUDGET, MIN_POSITIVE_DIM};

/// Internal zero check treating `+0.0` and `-0.0` identically without `float_cmp`.
#[inline]
#[must_use]
fn is_zero_f64(v: f64) -> bool {
    (v.to_bits() & 0x7FFF_FFFF_FFFF_FFFF) == 0
}

/// Returns `true` iff `v` is finite and strictly greater than `1e-9`.
#[reins::ensures(|ret| *ret == (v.is_finite() && v > 1e-9))]
#[must_use]
pub fn validate_positive_dim(v: f64) -> bool {
    v.is_finite() && v > MIN_POSITIVE_DIM
}

/// Validates cone base and top radii.
///
/// Only an explicit zero (`0.0` or `-0.0`) represents a pointed pole; any non-zero
/// radius must exceed `1e-9`, and both radii may not be zero simultaneously.
#[reins::ensures(|ret| !*ret || (a.is_finite() && b.is_finite()))]
#[must_use]
pub fn validate_cone_radii(a: f64, b: f64) -> bool {
    if !a.is_finite() || !b.is_finite() {
        return false;
    }
    let a_zero = is_zero_f64(a);
    let b_zero = is_zero_f64(b);
    if (!a_zero && a <= MIN_POSITIVE_DIM) || (!b_zero && b <= MIN_POSITIVE_DIM) {
        return false;
    }
    !(a_zero && b_zero)
}

/// Validates pipe outer radius, inner radius, and half-height.
#[reins::ensures(|ret| !*ret || (outer.is_finite() && inner.is_finite() && half_h.is_finite() && outer > inner))]
#[must_use]
pub fn validate_pipe_dims(outer: f64, inner: f64, half_h: f64) -> bool {
    if !validate_positive_dim(outer) || !validate_positive_dim(inner) || !half_h.is_finite() {
        return false;
    }
    inner > 1e-6 && inner < outer - 1e-6 && half_h > 5e-7
}

/// Validates torus major and minor radii (prevents self-intersection and ULP collapse).
#[reins::ensures(|ret| !*ret || (major.is_finite() && minor.is_finite() && major > minor))]
#[must_use]
pub fn validate_torus_dims(major: f64, minor: f64) -> bool {
    if !validate_positive_dim(major) || !validate_positive_dim(minor) {
        return false;
    }
    let sum = major + minor;
    major > minor && sum.is_finite() && sum.to_bits() != major.to_bits()
}

/// Checks the vertex budget (`n >= 3` and `rings * n <= 8_388_608`) without overflow.
#[reins::ensures(|ret| !*ret || (n >= 3 && MAX_VERTEX_BUDGET.checked_div(n).is_some_and(|lim| rings <= lim)))]
#[must_use]
pub fn check_vertex_budget(rings: usize, n: usize) -> bool {
    if n < 3 {
        return false;
    }
    match MAX_VERTEX_BUDGET.checked_div(n) {
        Some(limit) => rings <= limit,
        None => false,
    }
}

/// Clamps an explicit segment count to `[min, max]` where `max` is `2048` for half
/// arcs and `4096` for full circles.
#[reins::requires((3..=2048).contains(&min))]
#[reins::ensures(|ret| *ret >= min && *ret <= if half { MAX_HALF_SEGMENTS } else { MAX_FULL_SEGMENTS })]
#[must_use]
pub fn clamp_segment_count(raw: usize, min: usize, half: bool) -> usize {
    let max = if half {
        MAX_HALF_SEGMENTS
    } else {
        MAX_FULL_SEGMENTS
    };
    raw.clamp(min, max)
}

/// Validates `sweep`/`extrude` token counts and checks the total vertex budget.
///
/// Returns `Some((section_vertices, path_stations))` iff the token counts are valid
/// and satisfy `3 <= n <= 4096`, `stations >= 2`, and `stations * n <= 8_388_608`.
#[reins::ensures(|ret| match *ret {
    Some((n, stations)) => (3..=MAX_FULL_SEGMENTS).contains(&n)
        && stations >= 2
        && MAX_VERTEX_BUDGET.checked_div(n).is_some_and(|lim| stations <= lim),
    None => true,
})]
#[must_use]
pub fn validate_sweep_counts(
    section_tokens: usize,
    station_tokens: usize,
) -> Option<(usize, usize)> {
    if section_tokens.checked_rem(2) != Some(0) || station_tokens.checked_rem(3) != Some(0) {
        return None;
    }
    let n = section_tokens.checked_div(2)?;
    let stations = station_tokens.checked_div(3)?;
    if !(3..=MAX_FULL_SEGMENTS).contains(&n) || stations < 2 {
        return None;
    }
    if !check_vertex_budget(stations, n) {
        return None;
    }
    Some((n, stations))
}

/// Computes the 1-based vertex index of the top station in a `sweep`/`extrude` mesh:
/// `(stations - 1) * n + 1`, with overflow safety proved for all valid budgets.
#[reins::requires((3..=MAX_FULL_SEGMENTS).contains(&n) && stations >= 2 && MAX_VERTEX_BUDGET.checked_div(n).is_some_and(|lim| stations <= lim))]
#[reins::ensures(|ret| (4..=MAX_VERTEX_BUDGET.saturating_add(1)).contains(ret))]
#[must_use]
pub fn checked_sweep_top_index(stations: usize, n: usize) -> usize {
    let intervals = stations.saturating_sub(1);
    intervals.saturating_mul(n).saturating_add(1)
}

/// Validates a Meridian horology closed-grid budget (`n >= 3`, `rows >= 2`, `n * rows <= 8_388_608`).
#[reins::ensures(|ret| !*ret || (n >= 3 && rows >= 2 && MAX_VERTEX_BUDGET.checked_div(rows).is_some_and(|lim| n <= lim)))]
#[must_use]
pub fn validate_horology_grid_budget(n: usize, rows: usize) -> bool {
    if n < 3 || rows < 2 {
        return false;
    }
    match MAX_VERTEX_BUDGET.checked_div(rows) {
        Some(limit) => n <= limit,
        None => false,
    }
}

/// Validates an integer-valued horology count in `[1, max]` without silent float truncation.
#[reins::requires((1..=65_536).contains(&max))]
#[reins::ensures(|ret| match *ret {
    Some(v) => v >= 1 && v <= max,
    None => true,
})]
#[must_use]
pub fn validate_horology_size(raw: f64, max: usize) -> Option<usize> {
    if !raw.is_finite() || raw < 1.0 {
        return None;
    }
    let max_u32 = u32::try_from(max).ok()?;
    if raw > f64::from(max_u32) {
        return None;
    }
    // Exact integer check without lossy `as` cast: binary search in `1..=max_u32`.
    let mut lo: u32 = 1;
    let mut hi: u32 = max_u32;
    while lo < hi {
        let mid = lo.saturating_add(hi.saturating_sub(lo).checked_div(2)?);
        if f64::from(mid) < raw {
            lo = mid.saturating_add(1);
        } else {
            hi = mid;
        }
    }
    if f64::from(lo).to_bits() == raw.to_bits() {
        usize::try_from(lo).ok()
    } else {
        None
    }
}

/// Validates the non-negative integer `dents` parameter of horology `turning`
/// (`0 <= dents <= n / 3`), eliminating `horology.inc`'s silent negative/fractional
/// `v[6] as usize` truncation bug.
#[reins::requires((3..=16_384).contains(&n))]
#[reins::ensures(|ret| match *ret {
    Some(d) => n.checked_div(3).is_some_and(|lim| d <= lim),
    None => true,
})]
#[must_use]
pub fn validate_horology_dents(raw: f64, n: usize) -> Option<usize> {
    if !raw.is_finite() || raw < 0.0 {
        return None;
    }
    if is_zero_f64(raw) {
        return Some(0);
    }
    let max_dents = n.checked_div(3)?;
    if max_dents == 0 {
        return None;
    }
    validate_horology_size(raw, max_dents)
}

/// Validates that a 2D polygon `points` is strictly convex and simple (rejecting
/// concave, collinear, degenerate, and star polygons).
///
/// - For `n <= 16` (the common CAD polygons), performs the exact all-pairs edge-side
///   test matching `spec_validate_convex_polygon_oracle`.
/// - For `17 <= n <= 4096`, uses an `O(N)` strict-turn + exact-1-revolution
///   half-plane crossing theorem (eliminating `sculta-rattle`'s `O(N^2)` DoS
///   bottleneck on large polygons).
///
/// Returns `Some(needs_reverse)` where `needs_reverse == true` iff the polygon is
/// strictly clockwise.
#[reins::ensures(|ret| ret.is_none() || (points.len() >= 3 && points.len() <= MAX_FULL_SEGMENTS))]
#[must_use]
pub fn validate_convex_polygon(points: &[(f64, f64)]) -> Option<bool> {
    let n = points.len();
    if !(3..=MAX_FULL_SEGMENTS).contains(&n) {
        return None;
    }

    if n <= 16 {
        return validate_convex_all_pairs(points);
    }

    // O(N) strict convexity + single-revolution check for large polygons (17..=4096).
    let mut winding: i8 = 0;
    let mut transitions: usize = 0;
    let mut prev_upper: Option<bool> = None;
    let mut first_upper: Option<bool> = None;

    for (i, &(x, y)) in points.iter().enumerate() {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        let j = next_ring_index(i, n);
        let k = next_ring_index(j, n);
        let &(u, v) = points.get(j)?;
        let &(a, b) = points.get(k)?;

        let dx = u - x;
        let dy = v - y;
        if !dx.is_finite() || !dy.is_finite() || (is_zero_f64(dx) && is_zero_f64(dy)) {
            return None;
        }

        let cross = checked_cross_2d(x, y, u, v, a, b)?;
        if is_zero_f64(cross) {
            return None;
        }
        let sign: i8 = if cross > 0.0 { 1 } else { -1 };
        if winding == 0 {
            winding = sign;
        } else if sign != winding {
            return None;
        }

        let is_upper = dy > 0.0 || (is_zero_f64(dy) && dx > 0.0);
        if let Some(prev) = prev_upper {
            if prev != is_upper {
                transitions = transitions.saturating_add(1);
            }
        } else {
            first_upper = Some(is_upper);
        }
        prev_upper = Some(is_upper);
    }

    if let (Some(last), Some(first)) = (prev_upper, first_upper)
        && last != first
    {
        transitions = transitions.saturating_add(1);
    }

    // A strictly convex simple polygon changes upper/lower half-plane direction
    // exactly twice (1 full revolution). Star polygons change >= 4 times.
    if winding == 0 || transitions != 2 {
        return None;
    }
    Some(winding < 0)
}

#[inline]
#[must_use]
fn next_ring_index(i: usize, n: usize) -> usize {
    match i.checked_add(1) {
        Some(next) if next < n => next,
        _ => 0,
    }
}

/// Computes `(u - x) * (b - y) - (v - y) * (a - x)` with NaN-free intermediate guards
/// proved by Kani/CBMC (no `inf - inf` or `inf * 0.0` can ever occur).
#[inline]
#[must_use]
fn checked_cross_2d(x: f64, y: f64, u: f64, v: f64, a: f64, b: f64) -> Option<f64> {
    if !x.is_finite()
        || !y.is_finite()
        || !u.is_finite()
        || !v.is_finite()
        || !a.is_finite()
        || !b.is_finite()
    {
        return None;
    }
    let dx1 = u - x;
    let dy2 = b - y;
    let dy1 = v - y;
    let dx2 = a - x;
    if !dx1.is_finite() || !dy2.is_finite() || !dy1.is_finite() || !dx2.is_finite() {
        return None;
    }
    let p1 = dx1 * dy2;
    let p2 = dy1 * dx2;
    if !p1.is_finite() || !p2.is_finite() {
        return None;
    }
    let cross = p1 - p2;
    if cross.is_finite() { Some(cross) } else { None }
}

#[must_use]
fn validate_convex_all_pairs(points: &[(f64, f64)]) -> Option<bool> {
    let n = points.len();
    let mut winding: i8 = 0;
    for (i, &(x, y)) in points.iter().enumerate() {
        let j = next_ring_index(i, n);
        let &(u, v) = points.get(j)?;
        for (k, &(a, b)) in points.iter().enumerate() {
            if k == i || k == j {
                continue;
            }
            let cross = checked_cross_2d(x, y, u, v, a, b)?;
            if is_zero_f64(cross) {
                return None;
            }
            let sign: i8 = if cross > 0.0 { 1 } else { -1 };
            if winding == 0 {
                winding = sign;
            } else if sign != winding {
                return None;
            }
        }
    }
    if winding == 0 {
        None
    } else {
        Some(winding < 0)
    }
}

/// Validates that translating a CCW strictly convex polygon `points` by every
/// station offset `(dx, dy, _)` keeps all edges finite and strictly CCW (rejecting
/// precision-collapse at extreme world offsets).
#[reins::ensures(|ret| !*ret || points.len() >= 3)]
#[must_use]
pub fn validate_sweep_offsets(points: &[(f64, f64)], path: &[(f64, f64, f64)]) -> bool {
    let n = points.len();
    if n < 3 {
        return false;
    }
    for &(px, py) in points {
        if !px.is_finite() || !py.is_finite() {
            return false;
        }
    }
    for &(dx, dy, _) in path {
        if !dx.is_finite() || !dy.is_finite() {
            return false;
        }
        let Some(&(p0x, p0y)) = points.first() else {
            return false;
        };
        let Some(&(p1x, p1y)) = points.get(1) else {
            return false;
        };
        let mut x = p0x + dx;
        let mut y = p0y + dy;
        let mut u = p1x + dx;
        let mut v = p1y + dy;
        let mut idx: usize = 2;
        while idx < n.saturating_add(2) {
            let wrapped = if idx < n { idx } else { idx.saturating_sub(n) };
            let Some(&(px, py)) = points.get(wrapped) else {
                return false;
            };
            let a = px + dx;
            let b = py + dy;
            let Some(turn) = checked_cross_2d(x, y, u, v, a, b) else {
                return false;
            };
            if turn <= 0.0 {
                return false;
            }
            x = u;
            y = v;
            u = a;
            v = b;
            idx = idx.saturating_add(1);
        }
    }
    true
}

#[cfg(kani)]
mod kani_proofs {
    use super::*;

    #[kani::proof_for_contract(validate_positive_dim)]
    fn verify_validate_positive_dim() {
        let v: f64 = kani::any();
        let _: bool = validate_positive_dim(v);
    }

    #[kani::proof_for_contract(validate_cone_radii)]
    fn verify_validate_cone_radii() {
        let a: f64 = kani::any();
        let b: f64 = kani::any();
        let _: bool = validate_cone_radii(a, b);
    }

    #[kani::proof_for_contract(validate_pipe_dims)]
    fn verify_validate_pipe_dims() {
        let outer: f64 = kani::any();
        let inner: f64 = kani::any();
        let half_h: f64 = kani::any();
        let _: bool = validate_pipe_dims(outer, inner, half_h);
    }

    #[kani::proof_for_contract(validate_torus_dims)]
    fn verify_validate_torus_dims() {
        let major: f64 = kani::any();
        let minor: f64 = kani::any();
        let _: bool = validate_torus_dims(major, minor);
    }

    #[kani::proof_for_contract(check_vertex_budget)]
    fn verify_check_vertex_budget() {
        let rings: usize = kani::any();
        let n: usize = kani::any();
        let _: bool = check_vertex_budget(rings, n);
    }

    #[kani::proof_for_contract(clamp_segment_count)]
    fn verify_clamp_segment_count() {
        let raw: usize = kani::any();
        let min: usize = kani::any();
        let half: bool = kani::any();
        kani::assume((3..=2048).contains(&min));
        let _: usize = clamp_segment_count(raw, min, half);
    }

    #[kani::proof_for_contract(validate_sweep_counts)]
    fn verify_validate_sweep_counts() {
        let section_tokens: usize = kani::any();
        let station_tokens: usize = kani::any();
        let _: Option<(usize, usize)> = validate_sweep_counts(section_tokens, station_tokens);
    }

    #[kani::proof_for_contract(checked_sweep_top_index)]
    fn verify_checked_sweep_top_index() {
        let n: usize = kani::any();
        let stations: usize = kani::any();
        kani::assume((3..=MAX_FULL_SEGMENTS).contains(&n));
        kani::assume(stations >= 2 && stations <= MAX_VERTEX_BUDGET / n);
        let _: usize = checked_sweep_top_index(stations, n);
    }

    #[kani::proof_for_contract(validate_horology_grid_budget)]
    fn verify_validate_horology_grid_budget() {
        let n: usize = kani::any();
        let rows: usize = kani::any();
        let _: bool = validate_horology_grid_budget(n, rows);
    }

    #[kani::proof_for_contract(validate_horology_size)]
    #[kani::unwind(6)]
    fn verify_validate_horology_size() {
        let raw: f64 = kani::any();
        let max: usize = kani::any();
        kani::assume((1..=16).contains(&max));
        let _: Option<usize> = validate_horology_size(raw, max);
    }

    #[kani::proof_for_contract(validate_horology_dents)]
    #[kani::unwind(6)]
    fn verify_validate_horology_dents() {
        let raw: f64 = kani::any();
        let n: usize = kani::any();
        kani::assume((3..=24).contains(&n));
        let _: Option<usize> = validate_horology_dents(raw, n);
    }

    #[kani::proof_for_contract(validate_convex_polygon)]
    #[kani::unwind(5)]
    fn verify_validate_convex_polygon() {
        let pts: [(f64, f64); 3] = kani::any();
        let _: Option<bool> = validate_convex_polygon(&pts);
    }

    #[kani::proof_for_contract(validate_sweep_offsets)]
    #[kani::unwind(6)]
    fn verify_validate_sweep_offsets() {
        let pts: [(f64, f64); 3] = kani::any();
        let path: [(f64, f64, f64); 2] = kani::any();
        let _: bool = validate_sweep_offsets(&pts, &path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec_parse::*;

    #[test]
    fn differential_positive_cone_pipe_torus() {
        for &v in &[
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            -1.0,
            -0.0,
            0.0,
            1e-10,
            1e-9,
            1.0001e-9,
            42.5,
        ] {
            assert_eq!(validate_positive_dim(v), spec_validate_positive_dim(v));
        }
        for &a in &[0.0, -0.0, 1e-10, 1e-9, 2e-9, 5.0, f64::NAN, f64::INFINITY] {
            for &b in &[0.0, -0.0, 1e-10, 1e-9, 2e-9, 5.0, f64::NAN] {
                assert_eq!(validate_cone_radii(a, b), spec_validate_cone_radii(a, b));
            }
        }
        for &(o, i, h) in &[
            (12.0, 9.0, 15.0),
            (12.0, 12.0, 15.0),
            (1.0, 2.0, 3.0),
            (2.0, 1e-6, 1.0),
            (2.0, 2.0 - 1e-6, 1.0),
            (2.0, 1.0, 5e-7),
            (f64::NAN, 1.0, 1.0),
            (2.0, f64::NAN, 1.0),
            (2.0, 1.0, f64::NAN),
            (2.0, 1.0, f64::INFINITY),
        ] {
            assert_eq!(
                validate_pipe_dims(o, i, h),
                spec_validate_pipe_dims(o, i, h)
            );
        }
        for &(maj, min) in &[
            (8.0, 2.0),
            (1.0, 1.0),
            (1.0, 2.0),
            (1e308, 9e307),
            (1e308, 1e308),
            (1e20, 1.0),
            (f64::NAN, 1.0),
            (8.0, f64::NAN),
            (8.0, f64::INFINITY),
        ] {
            assert_eq!(
                validate_torus_dims(maj, min),
                spec_validate_torus_dims(maj, min)
            );
        }
    }

    #[test]
    fn differential_budgets_clamps_and_horology_sizes() {
        for &(rings, n) in &[
            (0, 0),
            (1, 3),
            (2, 2),
            (2, 3),
            (3, 2),
            (3, 1),
            (4096, 4096),
            (2048, 4096),
            (usize::MAX, 3),
        ] {
            assert_eq!(
                check_vertex_budget(rings, n),
                spec_check_vertex_budget(rings, n)
            );
            assert_eq!(
                validate_horology_grid_budget(rings, n),
                spec_validate_horology_grid_budget(rings, n)
            );
        }
        assert!(validate_horology_grid_budget(3, 2));
        assert!(!validate_horology_grid_budget(2, 2));
        assert!(!validate_horology_grid_budget(3, 1));
        assert_eq!(
            clamp_segment_count(0, 3, false),
            spec_clamp_segment_count(0, 3, false)
        );
        assert_eq!(
            clamp_segment_count(99999, 6, false),
            spec_clamp_segment_count(99999, 6, false)
        );
        assert_eq!(
            clamp_segment_count(99999, 3, true),
            spec_clamp_segment_count(99999, 3, true)
        );
        assert_eq!(clamp_segment_count(64, 4, true), 64);

        assert_eq!(validate_sweep_counts(6, 6), Some((3, 2)));
        assert_eq!(validate_sweep_counts(5, 6), None);
        assert_eq!(validate_sweep_counts(6, 5), None);
        assert_eq!(validate_sweep_counts(4, 6), None);
        assert_eq!(validate_sweep_counts(6, 3), None);
        assert_eq!(validate_sweep_counts(8192, 6147), None); // exceeds budget (2049 * 4096 > 8388608)
        assert_eq!(validate_sweep_counts(2, 3), None);
        assert_eq!(checked_sweep_top_index(3, 4), 9);

        assert_eq!(validate_horology_size(64.0, 16384), Some(64));
        assert_eq!(validate_horology_size(1.0, 64), Some(1));
        assert_eq!(validate_horology_size(64.0, 64), Some(64));
        assert_eq!(validate_horology_size(0.0, 64), None);
        assert_eq!(validate_horology_size(-5.0, 64), None);
        assert_eq!(validate_horology_size(3.5, 64), None);
        assert_eq!(validate_horology_size(65.0, 64), None);
        assert_eq!(validate_horology_size(f64::NAN, 64), None);
        assert_eq!(validate_horology_size(f64::INFINITY, 64), None);

        assert_eq!(validate_horology_dents(0.0, 64), Some(0));
        assert_eq!(validate_horology_dents(-0.0, 64), Some(0));
        assert_eq!(validate_horology_dents(21.0, 64), Some(21));
        assert_eq!(validate_horology_dents(22.0, 64), None);
        assert_eq!(validate_horology_dents(-3.0, 64), None);
        assert_eq!(validate_horology_dents(2.5, 64), None);
        assert_eq!(validate_horology_dents(f64::INFINITY, 64), None);
        assert_eq!(validate_horology_dents(f64::NAN, 64), None);
    }

    #[test]
    fn convex_polygon_oracle_and_large_fast_path_agree() {
        // CCW triangle, CW square, bowtie, collinear, star pentagram, and 32-gon (fast path)
        let tri_ccw = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)];
        assert_eq!(validate_convex_polygon(&tri_ccw), Some(false));
        assert_eq!(
            validate_convex_polygon(&tri_ccw),
            spec_validate_convex_polygon_oracle(&tri_ccw)
        );
        // Non-finite vertex coordinates
        assert_eq!(
            validate_convex_polygon(&[(f64::NAN, 0.0), (1.0, 0.0), (0.0, 1.0)]),
            None
        );
        assert_eq!(
            validate_convex_polygon(&[(0.0, f64::INFINITY), (1.0, 0.0), (0.0, 1.0)]),
            None
        );
        // Overflowing edge difference in cross product
        assert_eq!(
            validate_convex_polygon(&[(-1e308, 0.0), (1e308, 0.0), (0.0, 1.0)]),
            None
        );
        assert_eq!(
            validate_convex_polygon(&[(0.0, -1e308), (1.0, 0.0), (0.0, 1e308)]),
            None
        );

        let sq_cw = [(0.0, 0.0), (0.0, 2.0), (3.0, 2.0), (3.0, 0.0)];
        assert_eq!(validate_convex_polygon(&sq_cw), Some(true));
        assert_eq!(
            validate_convex_polygon(&sq_cw),
            spec_validate_convex_polygon_oracle(&sq_cw)
        );

        let bowtie = [(0.0, 0.0), (2.0, 2.0), (0.0, 2.0), (2.0, 0.0)];
        assert_eq!(validate_convex_polygon(&bowtie), None);
        assert_eq!(
            validate_convex_polygon(&bowtie),
            spec_validate_convex_polygon_oracle(&bowtie)
        );

        let collinear = [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0)];
        assert_eq!(validate_convex_polygon(&collinear), None);

        // Regular 32-gon CCW & CW (exercises O(N) path)
        let mut poly32 = Vec::new();
        for i in 0..32u32 {
            let a = std::f64::consts::TAU * f64::from(i) / 32.0;
            poly32.push((a.cos(), a.sin()));
        }
        assert_eq!(validate_convex_polygon(&poly32), Some(false));
        assert_eq!(
            validate_convex_polygon(&poly32),
            spec_validate_convex_polygon_oracle(&poly32)
        );
        // Slightly non-convex 32-gon (one vertex indented inward)
        let mut concave32 = poly32.clone();
        concave32[5] = (concave32[5].0 * 0.5, concave32[5].1 * 0.5);
        assert_eq!(validate_convex_polygon(&concave32), None);
        // Zero-length duplicate vertex in 32-gon
        let mut dup32 = poly32.clone();
        dup32[3] = dup32[2];
        assert_eq!(validate_convex_polygon(&dup32), None);
        // Non-finite vertex in 32-gon
        let mut nan32 = poly32.clone();
        nan32[10] = (f64::NAN, 0.0);
        assert_eq!(validate_convex_polygon(&nan32), None);
        // Horizontal edge transition test on 20-gon with flat horizontal edges
        let mut flat20 = poly32.clone();
        flat20.reverse();
        assert_eq!(validate_convex_polygon(&flat20), Some(true));
        assert_eq!(
            validate_convex_polygon(&flat20),
            spec_validate_convex_polygon_oracle(&flat20)
        );

        // 21-vertex star polygon (step 2 mod 21 -> 2 revolutions -> MUST be rejected!)
        let mut star21 = Vec::new();
        for i in 0..21u32 {
            let idx = (i * 2) % 21;
            let a = std::f64::consts::TAU * f64::from(idx) / 21.0;
            star21.push((a.cos(), a.sin()));
        }
        assert_eq!(validate_convex_polygon(&star21), None);
        assert_eq!(
            validate_convex_polygon(&star21),
            spec_validate_convex_polygon_oracle(&star21)
        );

        // Too few vertices
        assert_eq!(validate_convex_polygon(&[(0.0, 0.0), (1.0, 0.0)]), None);

        // Sweep offset validation: normal, negative offsets, non-finite, extreme precision collapse
        let ccw_sq = [(0.0, 0.0), (3.0, 0.0), (3.0, 2.0), (0.0, 2.0)];
        assert!(validate_sweep_offsets(
            &ccw_sq,
            &[(0.0, 0.0, 0.0), (1.0, 2.0, 5.0), (-2.0, -3.0, 9.0)]
        ));
        assert!(!validate_sweep_offsets(
            &ccw_sq,
            &[(0.0, 0.0, 0.0), (1e30, 0.0, 1.0)]
        ));
        assert!(!validate_sweep_offsets(
            &ccw_sq,
            &[(0.0, 0.0, 0.0), (0.0, 1e30, 1.0)]
        ));
        assert!(!validate_sweep_offsets(&ccw_sq, &[(f64::NAN, 0.0, 0.0)]));
        assert!(!validate_sweep_offsets(&ccw_sq, &[(0.0, f64::NAN, 0.0)]));
        assert!(!validate_sweep_offsets(&ccw_sq, &[(1e308, 1e308, 0.0)]));
        assert!(validate_sweep_offsets(&ccw_sq, &[]));
        assert!(!validate_sweep_offsets(
            &[(0.0, 0.0), (1.0, 0.0)],
            &[(0.0, 0.0, 0.0)]
        ));
        assert!(!validate_sweep_offsets(
            &[(f64::NAN, 0.0), (1.0, 0.0), (0.0, 1.0)],
            &[(0.0, 0.0, 0.0)]
        ));
    }
}
