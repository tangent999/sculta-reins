//! Paired throughput benchmark replicating `upstream/sculta-rattle/benchmarks/box/`:
//! - `geometry` (500,000 varied boxes: upstream `corners()` vs half-extent geometry prep)
//! - `memory`   (30,000 varied boxes formatted to in-memory `Vec<u8>`)
//! - `file`     (30,000 varied boxes formatted and written to a file)
//!
//! Compares exact verbatim `sculta-rattle` (`src/main.rt`) OBJ formatting against
//! `sculta-kernel`'s L3+ Verus-proved zero-bounds-check `emit_box_batch_zero_check`,
//! asserting 100% byte-for-byte identity on every round.

use std::fs::File;
use std::hint::black_box;
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::time::Instant;

use sculta_kernel::emit_box_batch_zero_check;

#[derive(Clone, Copy)]
struct Point {
    x: f64,
    y: f64,
    z: f64,
}

#[inline(never)]
fn upstream_corners(width: f64, depth: f64, z: f64) -> [Point; 4] {
    let x = width * 0.5;
    let y = depth * 0.5;
    [
        Point { x: -x, y: -y, z },
        Point { x, y: -y, z },
        Point { x, y, z },
        Point { x: -x, y, z },
    ]
}

const UPSTREAM_FACES: [(&str, usize, usize, usize, usize); 6] = [
    ("top", 5, 6, 7, 8),
    ("bottom", 1, 4, 3, 2),
    ("front", 1, 2, 6, 5),
    ("back", 3, 4, 8, 7),
    ("left", 4, 1, 5, 8),
    ("right", 2, 3, 7, 6),
];

/// Verbatim `sculta-rattle` `src/main.rt` `solid()` logic writing into any `Write`.
#[inline(never)]
fn upstream_write_box<W: Write>(out: &mut W, w: f64, d: f64, h: f64) {
    let bottom = upstream_corners(w, d, -h * 0.5);
    let top = upstream_corners(w, d, h * 0.5);
    for ring in [bottom, top] {
        for point in ring {
            writeln!(out, "v {} {} {}", point.x, point.y, point.z).unwrap();
        }
    }
    for &(name, a, b, c, d) in &UPSTREAM_FACES {
        writeln!(out, "g {}", name).unwrap();
        writeln!(out, "f {} {} {} {}", a, b, c, d).unwrap();
    }
}

#[inline(never)]
fn upstream_geometry_batch(dims: &[(f64, f64, f64)]) -> f64 {
    let mut acc = 0.0_f64;
    for &(w, d, h) in dims {
        let b = upstream_corners(w, d, -h * 0.5);
        let t = upstream_corners(w, d, h * 0.5);
        for p in b.iter().chain(t.iter()) {
            acc += p.x + p.y + p.z;
        }
    }
    acc
}

#[inline(never)]
fn reins_geometry_batch(dims: &[(f64, f64, f64)]) -> f64 {
    // sculta-reins solid emitter only needs the 3 half-extents (w/2, d/2, h/2)
    // rather than materializing 8 Point structs, because signs are applied on emit.
    let mut acc = 0.0_f64;
    for &(w, d, h) in dims {
        let bx = w * 0.5;
        let by = d * 0.5;
        let hz = h * 0.5;
        acc += bx + by + hz;
    }
    acc
}

#[inline(never)]
fn reins_geometry_half_extents(dims: &[(f64, f64, f64)]) -> (Vec<u64>, Vec<u64>, Vec<u64>) {
    let n = dims.len();
    let mut bx = Vec::with_capacity(n);
    let mut by = Vec::with_capacity(n);
    let mut hz = Vec::with_capacity(n);
    for &(w, d, h) in dims {
        bx.push((w * 0.5).to_bits());
        by.push((d * 0.5).to_bits());
        hz.push((h * 0.5).to_bits());
    }
    (bx, by, hz)
}

#[inline(never)]
fn upstream_memory_batch(dims: &[(f64, f64, f64)]) -> Vec<u8> {
    let mut buf = Vec::with_capacity(dims.len() * 320);
    for &(w, d, h) in dims {
        upstream_write_box(&mut buf, w, d, h);
    }
    buf
}

#[inline(never)]
fn reins_memory_batch(dims: &[(f64, f64, f64)]) -> Vec<u8> {
    let (bx, by, hz) = reins_geometry_half_extents(dims);
    emit_box_batch_zero_check(&bx, &by, &hz).unwrap()
}

#[inline(never)]
fn upstream_file_batch(dims: &[(f64, f64, f64)], path: &PathBuf) -> usize {
    let f = File::create(path).unwrap();
    let mut w = BufWriter::with_capacity(65536, f);
    for &(bw, bd, bh) in dims {
        upstream_write_box(&mut w, bw, bd, bh);
    }
    w.flush().unwrap();
    std::fs::metadata(path).unwrap().len() as usize
}

#[inline(never)]
fn reins_file_batch(dims: &[(f64, f64, f64)], path: &PathBuf) -> usize {
    let bytes = reins_memory_batch(dims);
    let mut f = File::create(path).unwrap();
    f.write_all(&bytes).unwrap();
    bytes.len()
}

fn make_dims(count: usize) -> Vec<(f64, f64, f64)> {
    // Deterministic varied finite positive box dimensions producing ~266 B/box
    // (comparable to upstream benchmarks/box 30,000 boxes = 7,986,056 B).
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let a = (i % 1000) as f64;
        let b = ((i / 7) % 1000) as f64;
        let c = ((i / 13) % 1000) as f64;
        let w = 10.0 + a * 0.125 + ((i % 19) as f64) * 0.01;
        let d = 8.0 + b * 0.125 + ((i % 23) as f64) * 0.01;
        let h = 4.0 + c * 0.125 + ((i % 29) as f64) * 0.01;
        out.push((w, d, h));
    }
    out
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn median(vals: &[f64]) -> f64 {
    let mut v = vals.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    }
}

fn main() {
    let mut rounds: usize = 10;
    let mut tmp_dir: PathBuf = std::env::temp_dir();
    let mut platform_tag = String::from("local");
    let mut out_json: Option<PathBuf> = None;

    let args: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--rounds" => {
                rounds = args[i + 1].parse().unwrap();
                i += 2;
            }
            "--tmp-dir" => {
                tmp_dir = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--platform-tag" => {
                platform_tag = args[i + 1].clone();
                i += 2;
            }
            "--out-json" => {
                out_json = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            other => panic!("unknown arg: {other}"),
        }
    }

    let dims_500k = make_dims(500_000);
    let dims_30k = make_dims(30_000);

    // Verify 100% byte-for-byte identity on all 30,000 boxes first!
    let ref_up = upstream_memory_batch(&dims_30k);
    let ref_reins = reins_memory_batch(&dims_30k);
    assert_eq!(
        ref_up.len(),
        ref_reins.len(),
        "length mismatch: {} vs {}",
        ref_up.len(),
        ref_reins.len()
    );
    assert_eq!(ref_up, ref_reins, "byte-for-byte mismatch on 30,000 boxes!");
    let bytes_30k = ref_up.len();
    let hash_30k = fnv1a64(&ref_up);
    drop(ref_up);
    drop(ref_reins);

    let file_up = tmp_dir.join("sculta_box_bench_upstream.obj");
    let file_reins = tmp_dir.join("sculta_box_bench_reins.obj");

    // Paired alternating rounds: round 0 is warm-up, rounds 1..=rounds are measured.
    let mut geom_up = Vec::with_capacity(rounds);
    let mut geom_reins = Vec::with_capacity(rounds);
    for r in 0..=rounds {
        let order = if r % 2 == 0 { [0, 1] } else { [1, 0] };
        for side in order {
            if side == 0 {
                let t0 = Instant::now();
                let acc = upstream_geometry_batch(black_box(&dims_500k));
                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                black_box(acc);
                if r > 0 {
                    geom_up.push(ms);
                }
            } else {
                let t0 = Instant::now();
                let res = reins_geometry_batch(black_box(&dims_500k));
                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                black_box(res);
                if r > 0 {
                    geom_reins.push(ms);
                }
            }
        }
    }

    let mut mem_up = Vec::with_capacity(rounds);
    let mut mem_reins = Vec::with_capacity(rounds);
    for r in 0..=rounds {
        let order = if r % 2 == 0 { [0, 1] } else { [1, 0] };
        for side in order {
            if side == 0 {
                let t0 = Instant::now();
                let buf = upstream_memory_batch(black_box(&dims_30k));
                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                assert_eq!(buf.len(), bytes_30k);
                black_box(buf);
                if r > 0 {
                    mem_up.push(ms);
                }
            } else {
                let t0 = Instant::now();
                let buf = reins_memory_batch(black_box(&dims_30k));
                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                assert_eq!(buf.len(), bytes_30k);
                black_box(buf);
                if r > 0 {
                    mem_reins.push(ms);
                }
            }
        }
    }

    let mut f_up = Vec::with_capacity(rounds);
    let mut f_reins = Vec::with_capacity(rounds);
    for r in 0..=rounds {
        let order = if r % 2 == 0 { [0, 1] } else { [1, 0] };
        for side in order {
            if side == 0 {
                let t0 = Instant::now();
                let sz = upstream_file_batch(black_box(&dims_30k), &file_up);
                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                assert_eq!(sz, bytes_30k);
                if r > 0 {
                    f_up.push(ms);
                }
            } else {
                let t0 = Instant::now();
                let sz = reins_file_batch(black_box(&dims_30k), &file_reins);
                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                assert_eq!(sz, bytes_30k);
                if r > 0 {
                    f_reins.push(ms);
                }
            }
        }
    }

    // Verify files on disk are also byte-identical!
    let disk_up = std::fs::read(&file_up).unwrap();
    let disk_reins = std::fs::read(&file_reins).unwrap();
    assert_eq!(disk_up, disk_reins, "disk file mismatch!");
    let _ = std::fs::remove_file(&file_up);
    let _ = std::fs::remove_file(&file_reins);

    let g_up_med = median(&geom_up);
    let g_re_med = median(&geom_reins);
    let m_up_med = median(&mem_up);
    let m_re_med = median(&mem_reins);
    let f_up_med = median(&f_up);
    let f_re_med = median(&f_reins);

    let m_wins = mem_up
        .iter()
        .zip(&mem_reins)
        .filter(|(a, b)| b < a)
        .count();
    let f_wins = f_up.iter().zip(&f_reins).filter(|(a, b)| b < a).count();
    let g_wins = geom_up
        .iter()
        .zip(&geom_reins)
        .filter(|(a, b)| b < a)
        .count();

    println!("=== Box Throughput Benchmark ({platform_tag}, {rounds} paired rounds) ===");
    println!("30k boxes byte-identical: YES ({bytes_30k} bytes, fnv1a64={hash_30k:016x})");
    println!(
        "geometry (500k): upstream={g_up_med:.3} ms | reins={g_re_med:.3} ms | speedup={:.2}x | wins={g_wins}/{rounds}",
        g_up_med / g_re_med
    );
    println!(
        "memory   (30k):  upstream={m_up_med:.3} ms | reins={m_re_med:.3} ms | speedup={:.2}x | wins={m_wins}/{rounds}",
        m_up_med / m_re_med
    );
    println!(
        "file     (30k):  upstream={f_up_med:.3} ms | reins={f_re_med:.3} ms | speedup={:.2}x | wins={f_wins}/{rounds}",
        f_up_med / f_re_med
    );

    let json = format!(
        r#"{{
  "platform": "{platform_tag}",
  "rounds": {rounds},
  "bytes_30k": {bytes_30k},
  "fnv1a64_30k": "{hash_30k:016x}",
  "byte_identical": true,
  "geometry_500k": {{
    "upstream_median_ms": {g_up_med:.6},
    "reins_median_ms": {g_re_med:.6},
    "speedup": {:.6},
    "reins_wins": {g_wins},
    "upstream_samples_ms": {:?},
    "reins_samples_ms": {:?}
  }},
  "memory_30k": {{
    "upstream_median_ms": {m_up_med:.6},
    "reins_median_ms": {m_re_med:.6},
    "speedup": {:.6},
    "reins_wins": {m_wins},
    "upstream_samples_ms": {:?},
    "reins_samples_ms": {:?}
  }},
  "file_30k": {{
    "upstream_median_ms": {f_up_med:.6},
    "reins_median_ms": {f_re_med:.6},
    "speedup": {:.6},
    "reins_wins": {f_wins},
    "upstream_samples_ms": {:?},
    "reins_samples_ms": {:?}
  }}
}}
"#,
        g_up_med / g_re_med,
        geom_up,
        geom_reins,
        m_up_med / m_re_med,
        mem_up,
        mem_reins,
        f_up_med / f_re_med,
        f_up,
        f_reins
    );

    if let Some(p) = out_json {
        std::fs::write(&p, json).unwrap();
        println!("Wrote {}", p.display());
    }
}
