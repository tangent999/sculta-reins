//! **`sculta-reins`**: L0–L3+ `rust-rattle-reins`-governed, Verus-verified,
//! zero-bounds-check Rust rewrite of `ShuaixinHuang/sculta-rattle`'s 3D modeling
//! and Meridian 01 horology core.
//!
//! Architecture across assurance tiers:
//! - **L0/L1 (`sculta-reins`)**: 30 `forbid` lints (`unsafe_code = "forbid"`,
//!   zero `.unwrap()`, zero `panic!`, zero `std::process::exit`), clean `BrokenPipe`
//!   handling, Plain Oracle differential tests, coverage & mutation gates.
//! - **L2 (`sculta-parse`)**: Kani native function contracts (`#[reins::requires]` /
//!   `#[reins::ensures]`) + `#[kani::proof_for_contract]` proofs for parameter,
//!   budget, and convexity validation.
//! - **L3+ (`sculta-kernel`)**: Verus `--no-cheating` unbounded deductive proofs +
//!   `reins-proved-ops` zero-bounds-check Dragonbox float formatting, 2-digit ASCII
//!   integer formatting, branch-hoisted zero-`divq` `bridge` emission, and manifold
//!   Euler characteristic theorems.

pub mod horology;
pub mod spec_cli;

// Six- and seven-digit OBJ indices and long coordinates often exceed
// the small-mesh estimate. Reserve room up front to avoid copying the
// entire output near the last bridge. This is a hint, never a size bound.
fn mesh_capacity(vertices: usize, small_stride: usize) -> usize {
    let stride = if vertices >= 100_000 {
        96
    } else {
        small_stride
    };
    vertices.saturating_mul(stride)
}

use std::f64::consts::{PI, TAU};
use std::ffi::OsString;
use std::io::{self, Write};
use std::process::ExitCode;

use sculta_kernel::{
    VerifiedObjEmitter, VerifiedSpinPlan, emit_box_batch_zero_check, emit_solid_obj_zero_check,
};
use sculta_parse::{
    check_vertex_budget, clamp_segment_count, validate_cone_radii, validate_convex_polygon,
    validate_pipe_dims, validate_positive_dim, validate_sweep_counts, validate_sweep_offsets,
    validate_torus_dims,
};

use crate::spec_cli::{CLI_USAGE_TEXT, CLI_VERSION_BANNER};

/// Outcome of executing a `sculta-reins` CLI command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliError {
    /// Invalid arguments or constraints (emits optional detail + usage to stderr, exit code 2).
    Usage(Option<String>),
}

#[inline]
#[must_use]
fn is_zero_f64(v: f64) -> bool {
    (v.to_bits() & 0x7FFF_FFFF_FFFF_FFFF) == 0
}

#[inline]
#[must_use]
fn f64_eq(a: f64, b: f64) -> bool {
    a.to_bits() == b.to_bits() || (is_zero_f64(a) && is_zero_f64(b))
}

#[inline]
#[must_use]
fn f64_from_usize(v: usize) -> Option<f64> {
    u32::try_from(v).ok().map(f64::from)
}

fn parse_number(s: &str) -> Result<f64, CliError> {
    match s.parse::<f64>() {
        Ok(v) if v.is_finite() => Ok(v),
        _ => Err(CliError::Usage(None)),
    }
}

fn parse_positive(s: &str) -> Result<f64, CliError> {
    let v = parse_number(s)?;
    if validate_positive_dim(v) {
        Ok(v)
    } else {
        Err(CliError::Usage(None))
    }
}

/// Lossless bounded `ceil(val)` to `usize` without lossy `as usize` casts.
#[must_use]
fn ceil_to_usize_checked(val: f64, max: usize) -> Option<usize> {
    if !val.is_finite() || val < 0.0 {
        return None;
    }
    let max_u32 = u32::try_from(max).ok()?;
    let c = val.ceil();
    if !c.is_finite() || c > f64::from(max_u32) {
        return None;
    }
    if c <= 0.0 {
        return Some(0);
    }
    let mut lo: u32 = 1;
    let mut hi: u32 = max_u32;
    while lo < hi {
        let mid = lo.saturating_add(hi.saturating_sub(lo).checked_div(2)?);
        if f64::from(mid) < c {
            lo = mid.saturating_add(1);
        } else {
            hi = mid;
        }
    }
    usize::try_from(lo).ok()
}

/// Parses an explicit segment count or `@tolerance` chord-error specification.
fn parse_segments(s: &str, min: usize, radius: f64, half: bool) -> Result<usize, CliError> {
    let max = if half { 2048usize } else { 4096usize };
    if let Some(t) = s.strip_prefix('@') {
        let tolerance = parse_number(t)?;
        if tolerance <= 0.0 {
            return Err(CliError::Usage(None));
        }
        let angle = (0.5 * (tolerance / radius)).min(1.0).sqrt().asin();
        let span = if half { PI } else { TAU };
        let req_f = span / (4.0 * angle);
        let Some(required) = ceil_to_usize_checked(req_f, max) else {
            return Err(CliError::Usage(Some(format!(
                "Chord tolerance requires more than {max} segments\n"
            ))));
        };
        return Ok(required.max(min));
    }
    let raw = s.parse::<usize>().map_err(|_| CliError::Usage(None))?;
    Ok(clamp_segment_count(raw, min, half))
}

/// Sweeps a radial profile `(r, z)` around the Z axis using the L3+ Verus-proved
/// zero-check topology and Dragonbox OBJ emitter.
fn emit_spin(profile: &[(f64, f64)], n: usize, closed: bool) -> Result<Vec<u8>, CliError> {
    if !check_vertex_budget(profile.len(), n) {
        return Err(CliError::Usage(None));
    }
    let count = profile.len();
    let mut is_pole = Vec::with_capacity(count);
    for &(r, _) in profile {
        is_pole.push(is_zero_f64(r));
    }
    let plan = VerifiedSpinPlan::new(is_pole, n, closed).ok_or(CliError::Usage(None))?;

    // Compute unit circle table ONCE.
    let n_f = f64_from_usize(n).ok_or(CliError::Usage(None))?;
    let mut circle = Vec::with_capacity(n);
    for i in 0..n {
        let a = TAU * f64_from_usize(i).ok_or(CliError::Usage(None))? / n_f;
        circle.push(a.sin_cos());
    }

    // Estimate final OBJ size to minimize buffer reallocations.
    let est_bytes = mesh_capacity(plan.total_vertices(), 84).saturating_add(256);
    let mut emitter = VerifiedObjEmitter::with_capacity(est_bytes);
    let mut xy_bits = Vec::with_capacity(n.saturating_mul(2));

    for &(r, z) in profile {
        if is_zero_f64(r) {
            emitter.append_pole_vertex(z.to_bits());
        } else {
            xy_bits.clear();
            for &(s, c) in &circle {
                xy_bits.push((r * c).to_bits());
                xy_bits.push((r * s).to_bits());
            }
            if !emitter.append_ring_vertices_cached_z(&xy_bits, z.to_bits()) {
                return Err(CliError::Usage(None));
            }
        }
    }

    // Classify bridge group tags: 0 = side, 1 = top, 2 = bottom, 3 = inner.
    let mut group_tags = Vec::with_capacity(count);
    for k in 0..count {
        let next_k = k.saturating_add(1);
        let j = if next_k == count { 0 } else { next_k };
        let &(r, z) = profile.get(k).ok_or(CliError::Usage(None))?;
        let &(t, h) = profile.get(j).ok_or(CliError::Usage(None))?;
        let tag: u8 = if f64_eq(z, h) {
            if r > t { 1 } else { 2 }
        } else if closed && count == 4 && z > h && f64_eq(r, t) {
            3
        } else {
            0
        };
        group_tags.push(tag);
    }

    if !plan.emit_all_faces(&group_tags, &mut emitter) {
        return Err(CliError::Usage(None));
    }
    Ok(emitter.into_vec())
}

/// Emits `extrude` or `sweep` of a strictly convex XY polygon along increasing Z stations.
fn emit_sweep(args: &[&str]) -> Result<Vec<u8>, CliError> {
    let cmd = *args.get(1).ok_or(CliError::Usage(None))?;
    let mut path: Vec<(f64, f64, f64)> = Vec::new();
    let section: &[&str] = if cmd == "extrude" {
        if args.len() < 9 {
            return Err(CliError::Usage(None));
        }
        let h_str = *args.get(2).ok_or(CliError::Usage(None))?;
        let h = parse_positive(h_str)?;
        path.push((0.0, 0.0, 0.0));
        path.push((0.0, 0.0, h));
        args.get(3..).ok_or(CliError::Usage(None))?
    } else {
        let Some(split) = args.iter().position(|&v| v == "--") else {
            return Err(CliError::Usage(None));
        };
        let stations = args
            .get(split.saturating_add(1)..)
            .ok_or(CliError::Usage(None))?;
        if stations.len() < 6 || stations.len().checked_rem(3) != Some(0) {
            return Err(CliError::Usage(None));
        }
        let mut last = f64::NEG_INFINITY;
        let (station_chunks, _) = stations.as_chunks::<3>();
        for &[sx, sy, sz] in station_chunks {
            let z = parse_number(sz)?;
            if z <= last {
                return Err(CliError::Usage(None));
            }
            path.push((parse_number(sx)?, parse_number(sy)?, z));
            last = z;
        }
        args.get(2..split).ok_or(CliError::Usage(None))?
    };

    let station_tokens = path.len().saturating_mul(3);
    let (n, stations) =
        validate_sweep_counts(section.len(), station_tokens).ok_or(CliError::Usage(None))?;

    let mut points = Vec::with_capacity(n);
    let (xy_chunks, _) = section.as_chunks::<2>();
    for &[sx, sy] in xy_chunks {
        points.push((parse_number(sx)?, parse_number(sy)?));
    }

    let needs_reverse = validate_convex_polygon(&points).ok_or(CliError::Usage(None))?;
    if needs_reverse {
        points.reverse();
    }
    if !validate_sweep_offsets(&points, &path) {
        return Err(CliError::Usage(None));
    }

    let est_bytes = mesh_capacity(stations.saturating_mul(n), 84).saturating_add(256);
    let mut emitter = VerifiedObjEmitter::with_capacity(est_bytes);
    let mut xy_bits = Vec::with_capacity(n.saturating_mul(2));

    for &(dx, dy, z) in &path {
        xy_bits.clear();
        for &(x, y) in &points {
            xy_bits.push((x + dx).to_bits());
            xy_bits.push((y + dy).to_bits());
        }
        if !emitter.append_ring_vertices_cached_z(&xy_bits, z.to_bits()) {
            return Err(CliError::Usage(None));
        }
    }

    if !emitter.append_sweep_faces(stations, n) {
        return Err(CliError::Usage(None));
    }
    Ok(emitter.into_vec())
}

/// Emits rotational primitives (`cyl`, `cylinder`, `cone`, `pipe`, `sphere`, `torus`, `revolve`).
fn emit_curved(args: &[&str]) -> Result<Vec<u8>, CliError> {
    let cmd = *args.get(1).ok_or(CliError::Usage(None))?;
    match cmd {
        "cyl" | "cylinder" | "cone" => {
            let is_cone = cmd == "cone";
            let k: usize = if is_cone { 4 } else { 3 };
            if args.len() != k.saturating_add(2) {
                return Err(CliError::Usage(None));
            }
            let a = parse_number(args.get(2).ok_or(CliError::Usage(None))?)?;
            let b = if is_cone {
                parse_number(args.get(3).ok_or(CliError::Usage(None))?)?
            } else {
                a
            };
            let z = parse_positive(args.get(k).ok_or(CliError::Usage(None))?)? * 0.5;
            if !validate_cone_radii(a, b) {
                return Err(CliError::Usage(None));
            }
            let mut profile = Vec::with_capacity(4);
            profile.push((0.0, -z));
            if a > 0.0 {
                profile.push((a, -z));
            }
            if b > 0.0 {
                profile.push((b, z));
            }
            profile.push((0.0, z));
            let seg_arg = args.get(k.saturating_add(1)).ok_or(CliError::Usage(None))?;
            let segs = parse_segments(seg_arg, 3, a.max(b), false)?;
            emit_spin(&profile, segs, false)
        }
        "pipe" if args.len() == 6 => {
            let a = parse_positive(args.get(2).ok_or(CliError::Usage(None))?)?;
            let b = parse_positive(args.get(3).ok_or(CliError::Usage(None))?)?;
            let z = parse_positive(args.get(4).ok_or(CliError::Usage(None))?)? * 0.5;
            if !validate_pipe_dims(a, b, z) {
                return Err(CliError::Usage(None));
            }
            let segs = parse_segments(args.get(5).ok_or(CliError::Usage(None))?, 6, a, false)?;
            emit_spin(&[(a, -z), (a, z), (b, z), (b, -z)], segs, true)
        }
        "sphere" if args.len() == 5 => {
            let r = parse_positive(args.get(2).ok_or(CliError::Usage(None))?)?;
            let m = parse_segments(args.get(4).ok_or(CliError::Usage(None))?, 3, r, true)?;
            let m_f = f64_from_usize(m).ok_or(CliError::Usage(None))?;
            let mut profile = Vec::with_capacity(m.saturating_add(1));
            profile.push((0.0, -r));
            for i in 1..m {
                let a = PI * f64_from_usize(i).ok_or(CliError::Usage(None))? / m_f;
                let (s, c) = a.sin_cos();
                profile.push((r * s, -r * c));
            }
            profile.push((0.0, r));
            let u = parse_segments(args.get(3).ok_or(CliError::Usage(None))?, 4, r, false)?;
            emit_spin(&profile, u, false)
        }
        "torus" if args.len() == 6 => {
            let a = parse_positive(args.get(2).ok_or(CliError::Usage(None))?)?;
            let b = parse_positive(args.get(3).ok_or(CliError::Usage(None))?)?;
            if !validate_torus_dims(a, b) {
                return Err(CliError::Usage(None));
            }
            let m = parse_segments(args.get(5).ok_or(CliError::Usage(None))?, 4, b, false)?;
            let m_f = f64_from_usize(m).ok_or(CliError::Usage(None))?;
            let mut profile = Vec::with_capacity(m);
            for i in 0..m {
                let angle = TAU * f64_from_usize(i).ok_or(CliError::Usage(None))? / m_f;
                let (s, c) = angle.sin_cos();
                profile.push((a + b * c, b * s));
            }
            let u = parse_segments(args.get(4).ok_or(CliError::Usage(None))?, 6, a + b, false)?;
            emit_spin(&profile, u, true)
        }
        "revolve" if args.len() >= 7 && args.len().checked_rem(2) == Some(1) => {
            let mut radius = 0.0_f64;
            let mut last = parse_number(args.get(4).ok_or(CliError::Usage(None))?)?;
            let pair_slice = args.get(3..).ok_or(CliError::Usage(None))?;
            let pair_count = pair_slice
                .len()
                .checked_div(2)
                .ok_or(CliError::Usage(None))?;
            let mut profile = Vec::with_capacity(pair_count.saturating_add(2));
            profile.push((0.0, last));
            let (pairs, _) = pair_slice.as_chunks::<2>();
            for &[sr, sz] in pairs {
                let r = parse_positive(sr)?;
                radius = radius.max(r);
                let z = parse_number(sz)?;
                if profile.len() > 1 && z <= last {
                    return Err(CliError::Usage(None));
                }
                profile.push((r, z));
                last = z;
            }
            profile.push((0.0, last));
            let segs = parse_segments(args.get(2).ok_or(CliError::Usage(None))?, 6, radius, false)?;
            emit_spin(&profile, segs, false)
        }
        _ => Err(CliError::Usage(None)),
    }
}

/// Executes any `sculta-rattle`-compatible CLI invocation and returns the exact OBJ bytes.
pub fn execute_cli(args: &[&str]) -> Result<Vec<u8>, CliError> {
    if args.len() == 2 && args.get(1) == Some(&"--version") {
        return Ok(CLI_VERSION_BANNER.as_bytes().to_vec());
    }
    let Some(&cmd) = args.get(1) else {
        return Err(CliError::Usage(None));
    };
    if cmd == "extrude" || cmd == "sweep" {
        return emit_sweep(args);
    }
    if cmd != "box" && cmd != "frustum" {
        return emit_curved(args);
    }
    let is_box = args.len() == 5 && cmd == "box";
    if !is_box && !(args.len() == 7 && cmd == "frustum") {
        return Err(CliError::Usage(None));
    }
    let mut dims = [0.0_f64; 5];
    let dim_args = args.get(2..).ok_or(CliError::Usage(None))?;
    for (slot, &arg) in dims.iter_mut().zip(dim_args.iter()) {
        *slot = parse_positive(arg)?;
    }
    if is_box {
        Ok(emit_solid_obj_zero_check(
            (dims[0] * 0.5).to_bits(),
            (dims[1] * 0.5).to_bits(),
            (dims[0] * 0.5).to_bits(),
            (dims[1] * 0.5).to_bits(),
            (dims[2] * 0.5).to_bits(),
            true,
        ))
    } else {
        Ok(emit_solid_obj_zero_check(
            (dims[0] * 0.5).to_bits(),
            (dims[1] * 0.5).to_bits(),
            (dims[2] * 0.5).to_bits(),
            (dims[3] * 0.5).to_bits(),
            (dims[4] * 0.5).to_bits(),
            false,
        ))
    }
}

/// Formats `count` independent box OBJ records via the L3+ zero-check batch kernel
/// (used by the `benchmarks/box/` 30k-record comparison harness).
#[must_use]
pub fn emit_box_batch_obj(dims: &[(f64, f64, f64)]) -> Option<Vec<u8>> {
    let n = dims.len();
    let mut bx = Vec::with_capacity(n);
    let mut by = Vec::with_capacity(n);
    let mut hz = Vec::with_capacity(n);
    for &(w, d, h) in dims {
        if !validate_positive_dim(w) || !validate_positive_dim(d) || !validate_positive_dim(h) {
            return None;
        }
        bx.push((w * 0.5).to_bits());
        by.push((d * 0.5).to_bits());
        hz.push((h * 0.5).to_bits());
    }
    emit_box_batch_zero_check(&bx, &by, &hz)
}

/// CLI entrypoint for `sculta-reins` using safe `ExitCode` and graceful `BrokenPipe` handling.
pub fn run_cli_os_args<I>(os_args: I) -> ExitCode
where
    I: IntoIterator<Item = OsString>,
{
    let mut owned = Vec::new();
    for raw in os_args {
        let Ok(s) = raw.into_string() else {
            write_stderr_best_effort(CLI_USAGE_TEXT);
            return ExitCode::from(2);
        };
        owned.push(s);
    }
    let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
    match execute_cli(&refs) {
        Ok(bytes) => {
            if write_stdout_clean(&bytes).is_ok() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        Err(CliError::Usage(detail)) => {
            if let Some(msg) = detail {
                write_stderr_best_effort(&msg);
            }
            write_stderr_best_effort(CLI_USAGE_TEXT);
            ExitCode::from(2)
        }
    }
}

fn write_stdout_clean(bytes: &[u8]) -> io::Result<()> {
    let mut out = io::stdout().lock();
    match out.write_all(bytes) {
        Ok(()) => match out.flush() {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == io::ErrorKind::BrokenPipe => Ok(()),
            Err(err) => Err(err),
        },
        Err(err) if err.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(err) => Err(err),
    }
}

fn write_stderr_best_effort(msg: &str) {
    let mut err = io::stderr().lock();
    if err.write_all(msg.as_bytes()).is_err() {
        // Ignore broken stderr pipe on exit path.
    }
}
