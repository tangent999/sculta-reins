//! **PROTECTED PLAIN ORACLE (`spec_cli.rs`)**
//!
//! Reference CLI specification constants and oracle helpers for `sculta-reins`.
//! Protected by `reins.lock` (v3) and `.github/CODEOWNERS`.

/// Exact CLI version banner matching `sculta-rattle 0.1.0`.
pub const CLI_VERSION_BANNER: &str = "sculta-rattle 0.1.0\n";

/// Exact CLI usage message emitted to `stderr` on invalid arguments.
pub const CLI_USAGE_TEXT: &str = "\
Usage: sculta-rattle box WIDTH DEPTH HEIGHT
       sculta-rattle frustum BASE_X BASE_Y TOP_X TOP_Y HEIGHT
       cyl R H N | cone BASE_R TOP_R H N | pipe OUTER INNER H N
       sphere R U V | torus MAJOR MINOR U V | revolve N R0 Z0 R1 Z1 ...
       extrude H X Y ... | sweep X Y ... -- DX DY Z ...
       Use @tolerance for arc segments
Dimensions must be finite numbers greater than 1e-9.
";

/// Exact Meridian horology usage message emitted to `stderr` on invalid arguments.
pub const HOROLOGY_USAGE_TEXT: &str = "meridian: invalid profile or station count\n";

/// Reference Plain Oracle for box/frustum 8-vertex coordinates (`bottom` then `top`).
#[must_use]
pub fn spec_solid_corners(
    bottom_x: f64,
    bottom_y: f64,
    top_x: f64,
    top_y: f64,
    height: f64,
) -> [(f64, f64, f64); 8] {
    let bx = bottom_x * 0.5;
    let by = bottom_y * 0.5;
    let tx = top_x * 0.5;
    let ty = top_y * 0.5;
    let hz = height * 0.5;
    [
        (-bx, -by, -hz),
        (bx, -by, -hz),
        (bx, by, -hz),
        (-bx, by, -hz),
        (-tx, -ty, hz),
        (tx, -ty, hz),
        (tx, ty, hz),
        (-tx, ty, hz),
    ]
}

/// Reference Plain Oracle for chord-tolerance segment requirement.
#[must_use]
pub fn spec_tolerance_segments_ok(radius: f64, tolerance: f64, n: usize, half: bool) -> bool {
    if !radius.is_finite() || !tolerance.is_finite() || radius <= 0.0 || tolerance <= 0.0 || n == 0
    {
        return false;
    }
    let Ok(n_u32) = u32::try_from(n) else {
        return false;
    };
    let span = if half {
        std::f64::consts::PI
    } else {
        std::f64::consts::TAU
    };
    let sagitta = radius * (1.0 - (span / (2.0 * f64::from(n_u32))).cos());
    sagitta <= tolerance + 1e-12
}
