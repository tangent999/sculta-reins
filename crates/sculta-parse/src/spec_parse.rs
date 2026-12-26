//! **PROTECTED PLAIN ORACLE (`spec_parse.rs`)**
//!
//! Human-auditable reference specifications for all parameter-validation,
//! budget, and segmentation rules in `sculta-parse`, matching `sculta-rattle`'s
//! documented geometry contract. Protected by `reins.lock` (v3) and
//! `.github/CODEOWNERS`.

/// Maximum total vertex budget per mesh (`8_388_608 = 2^23`).
pub const MAX_VERTEX_BUDGET: usize = 8_388_608;

/// Minimum strictly positive finite dimension threshold (`1e-9`).
pub const MIN_POSITIVE_DIM: f64 = 1e-9;

/// Maximum arc segments for a full `TAU` revolution.
pub const MAX_FULL_SEGMENTS: usize = 4096;

/// Maximum arc segments for a half `PI` revolution (sphere latitude).
pub const MAX_HALF_SEGMENTS: usize = 2048;

/// Reference oracle for exact-zero IEEE-754 check (treats both `+0.0` and `-0.0` as zero).
#[must_use]
pub fn spec_is_zero_f64(v: f64) -> bool {
    (v.to_bits() & 0x7FFF_FFFF_FFFF_FFFF) == 0
}

/// Reference oracle for strictly positive finite dimension (`v.is_finite() && v > 1e-9`).
#[must_use]
pub fn spec_validate_positive_dim(v: f64) -> bool {
    v.is_finite() && v > MIN_POSITIVE_DIM
}

/// Reference oracle for cone base/top radii:
/// only explicit `0.0` (or `-0.0`) denotes a pole; non-zero radii must exceed `1e-9`;
/// both radii cannot simultaneously be zero.
#[must_use]
pub fn spec_validate_cone_radii(a: f64, b: f64) -> bool {
    if !a.is_finite() || !b.is_finite() {
        return false;
    }
    let a_zero = spec_is_zero_f64(a);
    let b_zero = spec_is_zero_f64(b);
    if (!a_zero && a <= MIN_POSITIVE_DIM) || (!b_zero && b <= MIN_POSITIVE_DIM) {
        return false;
    }
    !(a_zero && b_zero)
}

/// Reference oracle for pipe radii and half-height constraints.
#[must_use]
pub fn spec_validate_pipe_dims(outer: f64, inner: f64, half_h: f64) -> bool {
    if !spec_validate_positive_dim(outer)
        || !spec_validate_positive_dim(inner)
        || !half_h.is_finite()
    {
        return false;
    }
    let wall_limit = outer - 1e-6;
    inner > 1e-6 && inner < wall_limit && half_h > 5e-7
}

/// Reference oracle for torus major/minor radii constraints.
#[must_use]
pub fn spec_validate_torus_dims(major: f64, minor: f64) -> bool {
    if !spec_validate_positive_dim(major) || !spec_validate_positive_dim(minor) {
        return false;
    }
    let sum = major + minor;
    major > minor && sum.is_finite() && sum.to_bits() != major.to_bits()
}

/// Reference oracle for vertex budget (`n >= 3` and `rings * n <= MAX_VERTEX_BUDGET`).
#[must_use]
pub fn spec_check_vertex_budget(rings: usize, n: usize) -> bool {
    if n < 3 {
        return false;
    }
    match MAX_VERTEX_BUDGET.checked_div(n) {
        Some(limit) => rings <= limit,
        None => false,
    }
}

/// Reference oracle for clamping explicit segment counts to `[min, max]`.
#[must_use]
pub fn spec_clamp_segment_count(raw: usize, min: usize, half: bool) -> usize {
    let max = if half {
        MAX_HALF_SEGMENTS
    } else {
        MAX_FULL_SEGMENTS
    };
    let clamped_min = if min > max { max } else { min };
    raw.clamp(clamped_min, max)
}

/// Reference oracle for horology closed-grid budget (`n >= 3`, `rows >= 2`, `n * rows <= 8_388_608`).
#[must_use]
pub fn spec_validate_horology_grid_budget(n: usize, rows: usize) -> bool {
    if n < 3 || rows < 2 {
        return false;
    }
    match MAX_VERTEX_BUDGET.checked_div(rows) {
        Some(limit) => n <= limit,
        None => false,
    }
}

/// Reference oracle for exact `O(N^2)` strict convexity check (rejects non-convex,
/// collinear, degenerate, and star polygons). Returns `Some(needs_reverse)` where
/// `needs_reverse == true` iff the input polygon is strictly clockwise.
#[must_use]
pub fn spec_validate_convex_polygon_oracle(points: &[(f64, f64)]) -> Option<bool> {
    let n = points.len();
    if !(3..=MAX_FULL_SEGMENTS).contains(&n) {
        return None;
    }
    let mut winding: i8 = 0;
    for (i, &(x, y)) in points.iter().enumerate() {
        let j = match i.checked_add(1) {
            Some(next) if next < n => next,
            _ => 0,
        };
        let &(u, v) = points.get(j)?;
        for (k, &(a, b)) in points.iter().enumerate() {
            if k == i || k == j {
                continue;
            }
            let cross = (u - x) * (b - y) - (v - y) * (a - x);
            if !cross.is_finite() || spec_is_zero_f64(cross) {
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
