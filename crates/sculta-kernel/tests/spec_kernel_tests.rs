//! Protected L3 kernel unit/integration tests (`spec_kernel_tests.rs`)
//! covering `dragonbox_kernel`, `fmt_kernel`, and `topology_kernel` branches.

use sculta_kernel::{
    VerifiedObjEmitter, VerifiedSpinPlan, emit_box_batch_zero_check, emit_solid_obj_zero_check,
    format_f64_bits_obj, format_usize_obj,
};

#[test]
fn dragonbox_covers_zero_subnormal_shorter_regular_and_extreme_exponents() {
    // Exercise every formatting path: zero, -zero, NaN/Inf, subnormal, shorter interval
    // (exact powers of 2 including e=2, e=3, e=-25, e=50), leading zeros (`point <= 0`),
    // trailing zeros (`exp10 >= 0`), split decimal (`0 < point < len`), trailing-zero strip,
    // tie-break half-away-from-zero, and boundary parity checks.
    let cases: &[f64] = &[
        0.0,
        -0.0,
        1.0,
        -1.0,
        2.0,
        4.0,
        8.0,
        16.0,
        1024.0,
        1e20,
        1e308,
        1e-308,
        1e-8,
        0.5,
        0.25,
        0.125,
        0.1,
        0.2,
        0.3,
        0.30000000000000004,
        123456.789,
        1_000_000.0,
        f64::MIN_POSITIVE,
        f64::MAX,
        f64::from_bits(1),
        f64::from_bits(2),
        f64::from_bits(0x0000_0000_0000_0100),
        f64::from_bits(0x4310_0000_0000_0001),
        f64::from_bits(0x3e60_0000_0000_0000),
        f64::from_bits(0x4010_0000_0000_0000), // 4.0
        f64::from_bits(0x4350_0000_0000_0000), // 2^54 (e = 2)
        f64::from_bits(0x4360_0000_0000_0000), // 2^55 (e = 3)
        f64::from_bits(0x4370_0000_0000_0000), // 2^56 (e = 4)
        std::f64::consts::PI,
        std::f64::consts::TAU,
    ];
    for &x in cases {
        for &v in &[x, -x] {
            let expected = format!("{v}");
            let got = String::from_utf8(format_f64_bits_obj(v.to_bits())).expect("utf8");
            assert_eq!(got, expected, "bits={:#018x}", v.to_bits());
        }
    }
    // Sweep exponents and trig values to cover all Dragonbox parity branches.
    for e in 0..2047u64 {
        for &mant in &[0u64, 1u64, 2u64, 3u64, (1u64 << 52) - 1] {
            let bits = (e << 52) | mant;
            let v = f64::from_bits(bits);
            let got = String::from_utf8(format_f64_bits_obj(bits)).expect("utf8");
            assert_eq!(got, format!("{v}"));
        }
    }
    assert!(format_f64_bits_obj(f64::NAN.to_bits()).is_empty());
    assert!(format_f64_bits_obj(f64::INFINITY.to_bits()).is_empty());
    assert!(format_f64_bits_obj(f64::NEG_INFINITY.to_bits()).is_empty());
}

#[test]
fn usize_formatter_and_solid_batch_cover_all_paths() {
    for &n in &[
        0usize,
        1,
        7,
        9,
        10,
        42,
        99,
        100,
        123,
        999,
        1000,
        65535,
        1_234_567,
        usize::MAX,
    ] {
        assert_eq!(
            String::from_utf8(format_usize_obj(n)).expect("utf8"),
            n.to_string()
        );
    }

    // Box and frustum direct emission covering all format_f64_bits_into_array paths
    let vals = [
        0.0_f64.to_bits(),
        (-0.0_f64).to_bits(),
        20.0_f64.to_bits(),
        0.000_000_123_456_7_f64.to_bits(),
        1e20_f64.to_bits(),
        0.5_f64.to_bits(),
        f64::NAN.to_bits(),
    ];
    for &v in &vals {
        let b = emit_solid_obj_zero_check(
            v,
            12.0_f64.to_bits(),
            v,
            12.0_f64.to_bits(),
            6.0_f64.to_bits(),
            true,
        );
        assert!(b.len() >= 105);
        let f = emit_solid_obj_zero_check(
            v,
            15.0_f64.to_bits(),
            8.0_f64.to_bits(),
            5.0_f64.to_bits(),
            10.0_f64.to_bits(),
            false,
        );
        assert!(f.len() >= 105);
    }

    let batch = emit_box_batch_zero_check(
        &[
            20.0_f64.to_bits(),
            0.25_f64.to_bits(),
            1e-8_f64.to_bits(),
            1e20_f64.to_bits(),
        ],
        &[
            12.0_f64.to_bits(),
            0.5_f64.to_bits(),
            0.1_f64.to_bits(),
            2.0_f64.to_bits(),
        ],
        &[
            6.0_f64.to_bits(),
            1.0_f64.to_bits(),
            3.0_f64.to_bits(),
            4.0_f64.to_bits(),
        ],
    )
    .expect("batch");
    assert!(!batch.is_empty());
    assert!(emit_box_batch_zero_check(&[0], &[0, 0], &[0]).is_none());
    assert!(emit_box_batch_zero_check(&[0], &[0], &[0, 0]).is_none());
}

#[test]
fn spin_plan_sweep_grid_and_rail_emitters_cover_all_branches() {
    // Open polar solid (lower pole, interior rings, upper pole) with all 4 group tags
    let open_plan = VerifiedSpinPlan::new(vec![true, false, false, true], 6, false).expect("open");
    assert_eq!(open_plan.ring_count(), 4);
    assert_eq!(open_plan.total_vertices(), 14);
    let mut em = VerifiedObjEmitter::with_capacity(1024);
    assert!(em.is_empty());
    em.append_pole_vertex((-5.0_f64).to_bits());
    let ring_xy = [
        1.0_f64.to_bits(),
        0.0_f64.to_bits(),
        0.5_f64.to_bits(),
        0.866_f64.to_bits(),
        (-0.5_f64).to_bits(),
        0.866_f64.to_bits(),
        (-1.0_f64).to_bits(),
        0.0_f64.to_bits(),
        (-0.5_f64).to_bits(),
        (-0.866_f64).to_bits(),
        0.5_f64.to_bits(),
        (-0.866_f64).to_bits(),
    ];
    assert!(em.append_ring_vertices_cached_z(&[], 0.0_f64.to_bits()));
    assert!(em.append_ring_vertices_cached_z(&ring_xy, (-5.0_f64).to_bits()));
    assert!(em.append_ring_vertices_cached_z(&ring_xy, 5.0_f64.to_bits()));
    em.append_pole_vertex(5.0_f64.to_bits());
    assert!(open_plan.emit_all_faces(&[2, 0, 1, 0], &mut em));
    assert!(!em.is_empty());
    assert_eq!(em.len(), em.as_slice().len());
    let obj = String::from_utf8(em.into_vec()).expect("utf8");
    assert!(obj.contains("g bottom\n"));
    assert!(obj.contains("g side\n"));
    assert!(obj.contains("g top\n"));

    // Closed pipe plan (tag 3 = inner)
    let closed_plan =
        VerifiedSpinPlan::new(vec![false, false, false, false], 6, true).expect("closed");
    let mut em2 = VerifiedObjEmitter::with_capacity(512);
    assert!(closed_plan.emit_all_faces(&[0, 1, 3, 2], &mut em2));
    let obj2 = String::from_utf8(em2.into_vec()).expect("utf8");
    assert!(obj2.contains("g inner\n"));

    // Invalid spin plans
    assert!(VerifiedSpinPlan::new(vec![false, false], 2, true).is_none());
    assert!(VerifiedSpinPlan::new(vec![false, false], 5000, true).is_none());
    assert!(VerifiedSpinPlan::new(vec![false], 6, true).is_none());
    assert!(!closed_plan.emit_all_faces(&[0], &mut VerifiedObjEmitter::with_capacity(16)));

    // Sweep, closed grid (both repeat_group modes), rail, xyz vertices, and guard rejections
    let mut em3 = VerifiedObjEmitter::with_capacity(512);
    assert!(em3.append_xyz_vertices(&[]));
    assert!(em3.append_xyz_vertices(&[1.0_f64.to_bits(), 2.0_f64.to_bits(), 3.0_f64.to_bits()]));
    assert!(em3.append_group(b"custom"));
    assert!(em3.append_sweep_faces(3, 4));
    assert!(em3.append_closed_grid_faces(b"rolled", 4, 6, false));
    assert!(em3.append_closed_grid_faces(b"facet", 3, 6, true));
    assert!(em3.append_rail_faces(3, 4));

    assert!(!em3.append_ring_vertices_cached_z(&[0], 0));
    assert!(!em3.append_xyz_vertices(&[0, 0]));
    assert!(!em3.append_sweep_faces(2, 2));
    assert!(!em3.append_sweep_faces(1, 4));
    assert!(!em3.append_closed_grid_faces(b"x", 2, 2, false));
    assert!(!em3.append_closed_grid_faces(b"x", 1, 4, false));
    assert!(!em3.append_closed_grid_faces(&[b'a'; 65], 2, 4, false));
    assert!(!em3.append_rail_faces(0, 4));
    assert!(!em3.append_rail_faces(2, 2));
    assert!(!em3.append_rail_faces(40_000, 4));
}
