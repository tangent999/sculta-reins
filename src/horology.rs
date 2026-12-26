//! Meridian 01 horology parametric 3D geometry module (`turn`, `rose`, `gear`,
//! `arc`, `beam`, `ring`).
//!
//! Rewrites `benchmarks/arm64/meridian/src/horology.inc` under `rust-rattle-reins`
//! governance:
//! - Fixes `.unwrap()` crash on non-numeric arguments (`exit 101` -> clean `exit 2`).
//! - Fixes silent negative/fractional `v[6] as usize` truncation in `turning`.
//! - Fixes `BrokenPipe` panic on closed stdout.
//! - Precomputes `(sin, cos)` circle tables outside ring loops (8x-200x fewer trig calls)
//!   and eliminates `i % span` / `i / span` divisions in `gear`.
//! - Delegates OBJ formatting and face emission to the L3+ Verus-proved zero-check
//!   `sculta-kernel`.

use std::f64::consts::{PI, TAU};
use std::ffi::OsString;
use std::io::{self, Write};
use std::process::ExitCode;

use sculta_kernel::VerifiedObjEmitter;
use sculta_parse::{
    validate_horology_dents, validate_horology_grid_budget, validate_horology_size,
};

use crate::spec_cli::HOROLOGY_USAGE_TEXT;

/// Errors returned by horology command parsing or execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HorologyError {
    /// Invalid arguments or geometry constraints (maps to CLI exit code 2).
    InvalidArgs,
    /// Non-BrokenPipe I/O error.
    IoFailure,
}

#[inline]
#[must_use]
fn f64_from_usize(v: usize) -> Option<f64> {
    u32::try_from(v).ok().map(f64::from)
}

/// Rounded rectangular cross-section sampled counter-clockwise.
#[must_use]
fn corner(w: f64, h: f64, e: f64, j: usize, q: usize) -> Option<(f64, f64)> {
    let q_plus_1 = q.checked_add(1)?;
    let side = j.checked_div(q_plus_1)?;
    let rem = j.checked_rem(q_plus_1)?;
    let f = f64_from_usize(rem)? / f64_from_usize(q)?;
    let angle = (PI * 0.5) * (f64_from_usize(side)? + f);
    let (s, c) = angle.sin_cos();
    let x = if side == 0 || side == 3 {
        w * 0.5 - e
    } else {
        e - w * 0.5
    };
    let y = if side < 2 { h * 0.5 - e } else { e - h * 0.5 };
    Some((x + e * c, y + e * s))
}

/// Precomputes `[(sin, cos); n]` for `TAU * i / n` once per mesh.
#[must_use]
fn build_circle_table(n: usize) -> Option<Vec<(f64, f64)>> {
    let n_f = f64_from_usize(n)?;
    let mut table = Vec::with_capacity(n);
    for i in 0..n {
        let a = TAU * f64_from_usize(i)? / n_f;
        table.push(a.sin_cos());
    }
    Some(table)
}

/// Plain or fluted bezel, turned journal, grip, or stepped setting.
fn turning(v: &[f64]) -> Result<Vec<u8>, HorologyError> {
    if v.len() != 8 {
        return Err(HorologyError::InvalidArgs);
    }
    let &[v0, v1, od, id, h, e, v6, depth] = v else {
        return Err(HorologyError::InvalidArgs);
    };
    let n = validate_horology_size(v0, 16_384).ok_or(HorologyError::InvalidArgs)?;
    let q = validate_horology_size(v1, 64).ok_or(HorologyError::InvalidArgs)?;
    let dents = validate_horology_dents(v6, n).ok_or(HorologyError::InvalidArgs)?;
    if od - id <= e * 2.0 + depth
        || h <= e * 2.0
        || id <= 0.0
        || e <= 0.0
        || depth < 0.0
        || depth >= od - id
    {
        return Err(HorologyError::InvalidArgs);
    }
    let rows = q
        .checked_add(1)
        .and_then(|qp1| qp1.checked_mul(4))
        .ok_or(HorologyError::InvalidArgs)?;
    if !validate_horology_grid_budget(n, rows) {
        return Err(HorologyError::InvalidArgs);
    }

    let circle = build_circle_table(n).ok_or(HorologyError::InvalidArgs)?;
    let dent_mod = if dents > 0 {
        let n_f = f64_from_usize(n).ok_or(HorologyError::InvalidArgs)?;
        let dents_f = f64_from_usize(dents).ok_or(HorologyError::InvalidArgs)?;
        let mut mods = Vec::with_capacity(n);
        for i in 0..n {
            let a = TAU * f64_from_usize(i).ok_or(HorologyError::InvalidArgs)? / n_f;
            mods.push(0.5 * depth * (1.0 - (dents_f * a).cos()));
        }
        Some(mods)
    } else {
        None
    };

    let est_bytes = rows
        .saturating_mul(n)
        .saturating_mul(84)
        .saturating_add(256);
    let mut emitter = VerifiedObjEmitter::with_capacity(est_bytes);
    let mut xy_bits = Vec::with_capacity(n.saturating_mul(2));

    for j in 0..rows {
        let (dx, z) = corner(od - id, h, e, j, q).ok_or(HorologyError::InvalidArgs)?;
        let base = (od + id) * 0.5 + dx;
        xy_bits.clear();
        if dx > 0.0
            && let Some(ref mods) = dent_mod
        {
            for (&(s, c), &m) in circle.iter().zip(mods.iter()) {
                let r = base - m;
                xy_bits.push((r * c).to_bits());
                xy_bits.push((r * s).to_bits());
            }
        } else {
            for &(s, c) in &circle {
                xy_bits.push((base * c).to_bits());
                xy_bits.push((base * s).to_bits());
            }
        }
        if !emitter.append_ring_vertices_cached_z(&xy_bits, z.to_bits()) {
            return Err(HorologyError::InvalidArgs);
        }
    }
    if !emitter.append_closed_grid_faces(b"rolled", rows, n, false) {
        return Err(HorologyError::InvalidArgs);
    }
    Ok(emitter.into_vec())
}

/// Engine-turned rose dial with interlaced wave cuts on a closed annular disc.
fn rose(v: &[f64]) -> Result<Vec<u8>, HorologyError> {
    if v.len() != 8 {
        return Err(HorologyError::InvalidArgs);
    }
    let &[v0, v1, od, id, h, depth, arms, waves] = v else {
        return Err(HorologyError::InvalidArgs);
    };
    let n = validate_horology_size(v0, 16_384).ok_or(HorologyError::InvalidArgs)?;
    let q = validate_horology_size(v1, 2048).ok_or(HorologyError::InvalidArgs)?;
    if id <= 0.0 || od <= id || h <= depth || depth < 0.0 || q < 4 {
        return Err(HorologyError::InvalidArgs);
    }
    let rows = q.checked_add(3).ok_or(HorologyError::InvalidArgs)?;
    if !validate_horology_grid_budget(n, rows) {
        return Err(HorologyError::InvalidArgs);
    }

    let n_f = f64_from_usize(n).ok_or(HorologyError::InvalidArgs)?;
    let q_f = f64_from_usize(q).ok_or(HorologyError::InvalidArgs)?;
    let mut angles_sc = Vec::with_capacity(n);
    for i in 0..n {
        let a = TAU * f64_from_usize(i).ok_or(HorologyError::InvalidArgs)? / n_f;
        let (s, c) = a.sin_cos();
        angles_sc.push((a, s, c));
    }

    let est_bytes = rows
        .saturating_mul(n)
        .saturating_mul(88)
        .saturating_add(256);
    let mut emitter = VerifiedObjEmitter::with_capacity(est_bytes);
    let mut xy_bits = Vec::with_capacity(n.saturating_mul(2));
    let mut xyz_bits = Vec::with_capacity(n.saturating_mul(3));
    let bottom_z = (-0.5 * h).to_bits();

    for j in 0..rows {
        let t = if j == 0 {
            0.0
        } else if j > q {
            1.0
        } else {
            f64_from_usize(j.saturating_sub(1)).ok_or(HorologyError::InvalidArgs)? / q_f
        };
        let r = od + (id - od) * t;
        if j == 0 || j.saturating_add(1) == rows {
            xy_bits.clear();
            for &(_, s, c) in &angles_sc {
                xy_bits.push((r * c).to_bits());
                xy_bits.push((r * s).to_bits());
            }
            if !emitter.append_ring_vertices_cached_z(&xy_bits, bottom_z) {
                return Err(HorologyError::InvalidArgs);
            }
        } else {
            let amp = depth * (t * 14.0).min(1.0).min((1.0 - t) * 14.0);
            let t_shift = 2.3 * (t * TAU).sin();
            let t_wave = t * TAU * waves;
            xyz_bits.clear();
            for &(a, s, c) in &angles_sc {
                let phase = arms * a + t_shift;
                let u = (phase + t_wave).cos();
                let w = (phase - t_wave).cos();
                let z = 0.5 * h - amp * (2.0 - u - w) * 0.25;
                xyz_bits.push((r * c).to_bits());
                xyz_bits.push((r * s).to_bits());
                xyz_bits.push(z.to_bits());
            }
            if !emitter.append_xyz_vertices(&xyz_bits) {
                return Err(HorologyError::InvalidArgs);
            }
        }
    }
    if !emitter.append_closed_grid_faces(b"rolled", rows, n, false) {
        return Err(HorologyError::InvalidArgs);
    }
    Ok(emitter.into_vec())
}

/// Involute-flank gear rim with radial root relief and chamfered shoulders.
fn gear(v: &[f64]) -> Result<Vec<u8>, HorologyError> {
    if v.len() != 6 {
        return Err(HorologyError::InvalidArgs);
    }
    let &[v0, v1, module, id, h, e] = v else {
        return Err(HorologyError::InvalidArgs);
    };
    let teeth = validate_horology_size(v0, 240).ok_or(HorologyError::InvalidArgs)?;
    let q = validate_horology_size(v1, 64).ok_or(HorologyError::InvalidArgs)?;
    let teeth_f = f64_from_usize(teeth).ok_or(HorologyError::InvalidArgs)?;
    let pitch = 0.5 * module * teeth_f;
    let pressure = 20.0 * PI / 180.0;
    let base = pitch * pressure.cos();
    let tip = pitch + 0.91 * module;
    let root = pitch - 1.14 * module;
    let start = base.max(root + 0.11 * module);
    if id <= 0.0 || root - id <= 2.0 * e || e <= 0.0 || h <= 2.0 * e || teeth < 8 {
        return Err(HorologyError::InvalidArgs);
    }
    let step = TAU / teeth_f;
    let half = step * 0.235 + pressure.sin() / pressure.cos() - pressure;
    let span = q
        .checked_mul(2)
        .and_then(|s| s.checked_add(6))
        .ok_or(HorologyError::InvalidArgs)?;
    let n = teeth.checked_mul(span).ok_or(HorologyError::InvalidArgs)?;
    if !validate_horology_grid_budget(n, 8) {
        return Err(HorologyError::InvalidArgs);
    }

    let q_f = f64_from_usize(q).ok_or(HorologyError::InvalidArgs)?;
    let mut table = Vec::with_capacity(span);
    table.push((-step * 0.5, root));
    let t0 = ((start / base) * (start / base) - 1.0).max(0.0).sqrt();
    let t1 = ((tip / base) * (tip / base) - 1.0).max(0.0).sqrt();
    let edge = half - (t0 - t0.atan());
    table.push((-edge - 0.035 * step, root));
    for k in 0..=q {
        let t = t0 + (t1 - t0) * f64_from_usize(k).ok_or(HorologyError::InvalidArgs)? / q_f;
        let a = half - (t - t.atan());
        table.push((-a.max(0.013 * step), base * (1.0 + t * t).sqrt()));
    }
    table.push((0.0, tip));
    let mut rev_idx = q.saturating_add(2);
    while rev_idx > 0 {
        let &(a, r) = table.get(rev_idx).ok_or(HorologyError::InvalidArgs)?;
        table.push((-a, r));
        rev_idx = rev_idx.saturating_sub(1);
    }
    if table.len() != span {
        return Err(HorologyError::InvalidArgs);
    }

    // Precompute `(r, s, c)` ONCE across all `teeth * span` angles (8x fewer sin_cos calls
    // and ZERO `i % span` / `i / span` divisions!).
    let mut polar_table = Vec::with_capacity(n);
    for tooth in 0..teeth {
        let tooth_base = step * f64_from_usize(tooth).ok_or(HorologyError::InvalidArgs)?;
        for &(delta, r) in &table {
            let (s, c) = (tooth_base + delta).sin_cos();
            polar_table.push((r, s, c));
        }
    }

    let est_bytes = n.saturating_mul(8).saturating_mul(84).saturating_add(256);
    let mut emitter = VerifiedObjEmitter::with_capacity(est_bytes);
    let mut xy_bits = Vec::with_capacity(n.saturating_mul(2));
    let z_levels = [
        -h * 0.5,
        -h * 0.5 + e,
        h * 0.5 - e,
        h * 0.5,
        h * 0.5,
        h * 0.5 - e,
        -h * 0.5 + e,
        -h * 0.5,
    ];

    for (j, &z) in z_levels.iter().enumerate() {
        xy_bits.clear();
        for &(r, s, c) in &polar_table {
            let edge_r = if j < 4 { r } else { id };
            let x = if j == 0 || j == 3 {
                edge_r - e
            } else if j == 4 || j == 7 {
                id + e
            } else {
                edge_r
            };
            xy_bits.push((x * c).to_bits());
            xy_bits.push((x * s).to_bits());
        }
        if !emitter.append_ring_vertices_cached_z(&xy_bits, z.to_bits()) {
            return Err(HorologyError::InvalidArgs);
        }
    }
    if !emitter.append_closed_grid_faces(b"rolled", 8, n, false) {
        return Err(HorologyError::InvalidArgs);
    }
    Ok(emitter.into_vec())
}

/// Framed rail along a spiral (`arc`) or cubic Bézier centerline (`beam`) with capped ends.
fn rail(v: &[f64], spiral: bool) -> Result<Vec<u8>, HorologyError> {
    if (spiral && v.len() != 9) || (!spiral && v.len() != 21) {
        return Err(HorologyError::InvalidArgs);
    }
    let v0 = *v.first().ok_or(HorologyError::InvalidArgs)?;
    let v1 = *v.get(1).ok_or(HorologyError::InvalidArgs)?;
    let e = *v.get(2).ok_or(HorologyError::InvalidArgs)?;
    let n = validate_horology_size(v0, 32_768).ok_or(HorologyError::InvalidArgs)?;
    let q = validate_horology_size(v1, 32).ok_or(HorologyError::InvalidArgs)?;
    let section = q
        .checked_add(1)
        .and_then(|qp1| qp1.checked_mul(4))
        .ok_or(HorologyError::InvalidArgs)?;
    let rings = n.checked_add(1).ok_or(HorologyError::InvalidArgs)?;
    if !validate_horology_grid_budget(section, rings) {
        return Err(HorologyError::InvalidArgs);
    }

    let n_f = f64_from_usize(n).ok_or(HorologyError::InvalidArgs)?;
    let est_bytes = rings
        .saturating_mul(section)
        .saturating_mul(84)
        .saturating_add(512);
    let mut emitter = VerifiedObjEmitter::with_capacity(est_bytes);

    // Precompute unit corner directions `(side, s, c)` ONCE across the entire rail!
    let mut unit_sec = Vec::with_capacity(section);
    for k in 0..section {
        let q_plus_1 = q.checked_add(1).ok_or(HorologyError::InvalidArgs)?;
        let side = k.checked_div(q_plus_1).ok_or(HorologyError::InvalidArgs)?;
        let rem = k.checked_rem(q_plus_1).ok_or(HorologyError::InvalidArgs)?;
        let f = f64_from_usize(rem).ok_or(HorologyError::InvalidArgs)?
            / f64_from_usize(q).ok_or(HorologyError::InvalidArgs)?;
        let angle = (PI * 0.5) * (f64_from_usize(side).ok_or(HorologyError::InvalidArgs)? + f);
        let (s, c) = angle.sin_cos();
        unit_sec.push((side, e * c, e * s));
    }

    let mut xyz_bits = Vec::with_capacity(section.saturating_add(2).saturating_mul(3));

    for i in 0..=n {
        let t = f64_from_usize(i).ok_or(HorologyError::InvalidArgs)? / n_f;
        let a = 1.0 - t;
        let (x, y, z, dx, dy, dz, w, h) = if spiral {
            let r0 = *v.get(3).ok_or(HorologyError::InvalidArgs)?;
            let r1 = *v.get(4).ok_or(HorologyError::InvalidArgs)?;
            let a0 = *v.get(5).ok_or(HorologyError::InvalidArgs)?;
            let da = *v.get(6).ok_or(HorologyError::InvalidArgs)?;
            let wv = *v.get(7).ok_or(HorologyError::InvalidArgs)?;
            let hv = *v.get(8).ok_or(HorologyError::InvalidArgs)?;
            let ang = a0 + t * da;
            let (s, c) = ang.sin_cos();
            let r = r0 + t * (r1 - r0);
            let slope = r1 - r0;
            (
                r * c,
                r * s,
                0.0,
                slope * c - r * s * da,
                slope * s + r * c * da,
                0.0,
                wv,
                hv,
            )
        } else {
            let mut pos = [0.0; 3];
            let mut vel = [0.0; 3];
            for (k, (p_slot, v_slot)) in pos.iter_mut().zip(vel.iter_mut()).enumerate() {
                let p0 = *v
                    .get(3usize.saturating_add(k))
                    .ok_or(HorologyError::InvalidArgs)?;
                let p1 = *v
                    .get(6usize.saturating_add(k))
                    .ok_or(HorologyError::InvalidArgs)?;
                let p2 = *v
                    .get(9usize.saturating_add(k))
                    .ok_or(HorologyError::InvalidArgs)?;
                let p3 = *v
                    .get(12usize.saturating_add(k))
                    .ok_or(HorologyError::InvalidArgs)?;
                *p_slot =
                    a * a * a * p0 + 3.0 * a * a * t * p1 + 3.0 * a * t * t * p2 + t * t * t * p3;
                *v_slot = a * a * (p1 - p0) + 2.0 * a * t * (p2 - p1) + t * t * (p3 - p2);
            }
            let w0 = *v.get(15).ok_or(HorologyError::InvalidArgs)?;
            let w1 = *v.get(16).ok_or(HorologyError::InvalidArgs)?;
            let w2 = *v.get(17).ok_or(HorologyError::InvalidArgs)?;
            let h0 = *v.get(18).ok_or(HorologyError::InvalidArgs)?;
            let h1 = *v.get(19).ok_or(HorologyError::InvalidArgs)?;
            let h2 = *v.get(20).ok_or(HorologyError::InvalidArgs)?;
            let wv = a * a * w0 + 2.0 * a * t * w1 + t * t * w2;
            let hv = a * a * h0 + 2.0 * a * t * h1 + t * t * h2;
            (pos[0], pos[1], pos[2], vel[0], vel[1], vel[2], wv, hv)
        };
        let planar = (dx * dx + dy * dy).sqrt();
        let speed = (dx * dx + dy * dy + dz * dz).sqrt();
        if planar <= 1.0e-10 || e <= 0.0 || h <= 2.0 * e || w <= 2.0 * e {
            return Err(HorologyError::InvalidArgs);
        }
        let (nx, ny) = (-dy / planar, dx / planar);
        let (bx, by, bz) = (-ny * dz / speed, nx * dz / speed, planar / speed);

        xyz_bits.clear();
        if i == 0 {
            xyz_bits.push(x.to_bits());
            xyz_bits.push(y.to_bits());
            xyz_bits.push(z.to_bits());
        }
        let hw = w * 0.5 - e;
        let hh = h * 0.5 - e;
        for &(side, ec, es) in &unit_sec {
            let ux = if side == 0 || side == 3 { hw } else { -hw } + ec;
            let vy = if side < 2 { hh } else { -hh } + es;
            xyz_bits.push((x + ux * nx + vy * bx).to_bits());
            xyz_bits.push((y + ux * ny + vy * by).to_bits());
            xyz_bits.push((z + vy * bz).to_bits());
        }
        if i == n {
            xyz_bits.push(x.to_bits());
            xyz_bits.push(y.to_bits());
            xyz_bits.push(z.to_bits());
        }
        if !emitter.append_xyz_vertices(&xyz_bits) {
            return Err(HorologyError::InvalidArgs);
        }
    }

    if !emitter.append_rail_faces(n, section) {
        return Err(HorologyError::InvalidArgs);
    }
    Ok(emitter.into_vec())
}

/// Stepped circular bands with a closed custom cross-section (`ring`).
fn section_ring(v: &[f64]) -> Result<Vec<u8>, HorologyError> {
    if v.len() < 7 || v.len().checked_rem(2) == Some(0) {
        return Err(HorologyError::InvalidArgs);
    }
    let v0 = *v.first().ok_or(HorologyError::InvalidArgs)?;
    let n = validate_horology_size(v0, 16_384).ok_or(HorologyError::InvalidArgs)?;
    let rows = v
        .len()
        .saturating_sub(1)
        .checked_div(2)
        .ok_or(HorologyError::InvalidArgs)?;
    if !validate_horology_grid_budget(n, rows) {
        return Err(HorologyError::InvalidArgs);
    }

    let circle = build_circle_table(n).ok_or(HorologyError::InvalidArgs)?;
    let est_bytes = rows
        .saturating_mul(n)
        .saturating_mul(84)
        .saturating_add(256);
    let mut emitter = VerifiedObjEmitter::with_capacity(est_bytes);
    let mut xy_bits = Vec::with_capacity(n.saturating_mul(2));

    let rest = v.get(1..).ok_or(HorologyError::InvalidArgs)?;
    let (pairs, _) = rest.as_chunks::<2>();
    for &[r, z] in pairs {
        if r <= 0.0 {
            return Err(HorologyError::InvalidArgs);
        }
        xy_bits.clear();
        for &(s, c) in &circle {
            xy_bits.push((r * c).to_bits());
            xy_bits.push((r * s).to_bits());
        }
        if !emitter.append_ring_vertices_cached_z(&xy_bits, z.to_bits()) {
            return Err(HorologyError::InvalidArgs);
        }
    }
    if !emitter.append_closed_grid_faces(b"facet", rows, n, true) {
        return Err(HorologyError::InvalidArgs);
    }
    Ok(emitter.into_vec())
}

/// Executes a Meridian horology command from slice arguments `[prog, cmd, params...]`.
pub fn execute_horology(args: &[&str]) -> Result<Vec<u8>, HorologyError> {
    if args.len() < 3 {
        return Err(HorologyError::InvalidArgs);
    }
    let cmd = *args.get(1).ok_or(HorologyError::InvalidArgs)?;
    let raw_params = args.get(2..).ok_or(HorologyError::InvalidArgs)?;
    let mut v = Vec::with_capacity(raw_params.len());
    for &s in raw_params {
        let x: f64 = s.parse().map_err(|_| HorologyError::InvalidArgs)?;
        if !x.is_finite() || x.abs() > 1_000_000.0 {
            return Err(HorologyError::InvalidArgs);
        }
        v.push(x);
    }
    match cmd {
        "turn" => turning(&v),
        "rose" => rose(&v),
        "gear" => gear(&v),
        "arc" => rail(&v, true),
        "beam" => rail(&v, false),
        "ring" => section_ring(&v),
        _ => Err(HorologyError::InvalidArgs),
    }
}

/// CLI entrypoint for `sculta-horology-reins` using safe `ExitCode` and clean `BrokenPipe`.
pub fn run_horology_os_args<I>(os_args: I) -> ExitCode
where
    I: IntoIterator<Item = OsString>,
{
    let mut owned = Vec::new();
    for raw in os_args {
        let Ok(s) = raw.into_string() else {
            write_stderr_best_effort(HOROLOGY_USAGE_TEXT);
            return ExitCode::from(2);
        };
        owned.push(s);
    }
    let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
    match execute_horology(&refs) {
        Ok(bytes) => {
            if write_stdout_clean(&bytes).is_ok() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        Err(HorologyError::InvalidArgs) => {
            write_stderr_best_effort(HOROLOGY_USAGE_TEXT);
            ExitCode::from(2)
        }
        Err(HorologyError::IoFailure) => ExitCode::from(1),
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
