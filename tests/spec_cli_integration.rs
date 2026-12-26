//! Protected specification & differential integration tests (`spec_cli_integration.rs`)
//! covering all 11 Sculta core modeling commands, all 6 Meridian horology commands,
//! L3+ Dragonbox exactness against `std::fmt::Display`, and invalid-argument handling.

use std::ffi::OsString;
use std::process::ExitCode;

use sculta_kernel::{
    VerifiedObjEmitter, VerifiedSpinPlan, emit_box_batch_zero_check, emit_solid_obj_zero_check,
    format_f64_bits_obj, format_usize_obj,
};
use sculta_reins::horology::{HorologyError, execute_horology, run_horology_os_args};
use sculta_reins::spec_cli::{CLI_VERSION_BANNER, spec_solid_corners, spec_tolerance_segments_ok};
use sculta_reins::{CliError, emit_box_batch_obj, execute_cli, run_cli_os_args};

#[test]
fn dragonbox_kernel_matches_rust_display_across_edge_and_trig_values() {
    let specials: &[f64] = &[
        0.0,
        -0.0,
        1.0,
        -1.0,
        0.5,
        0.1,
        0.2,
        0.3,
        1e-8,
        1e-9,
        1e20,
        1e-308,
        1e308,
        f64::MIN_POSITIVE,
        f64::MAX,
        f64::from_bits(1),
        f64::from_bits(2),
        std::f64::consts::PI,
        std::f64::consts::TAU,
        f64::from_bits(0x4310_0000_0000_0001),
    ];
    for &x in specials {
        for &v in &[x, -x] {
            let expected = format!("{v}");
            let got = String::from_utf8(format_f64_bits_obj(v.to_bits())).expect("valid utf8");
            assert_eq!(got, expected, "mismatch for bits={:#018x}", v.to_bits());
        }
    }
    // Non-finite inputs return empty safely without panicking.
    assert!(format_f64_bits_obj(f64::NAN.to_bits()).is_empty());
    assert!(format_f64_bits_obj(f64::INFINITY.to_bits()).is_empty());

    // Integer formatter exactness across boundaries.
    for &n in &[
        0usize,
        1,
        9,
        10,
        99,
        100,
        999,
        1000,
        65535,
        8_388_608,
        usize::MAX,
    ] {
        assert_eq!(
            String::from_utf8(format_usize_obj(n)).expect("utf8"),
            n.to_string()
        );
    }
}

#[test]
fn box_and_frustum_match_spec_corners_and_exact_obj_examples() {
    let box_obj =
        String::from_utf8(execute_cli(&["sculta", "box", "40", "24", "12"]).expect("valid box"))
            .expect("utf8");
    let expected_box = "\
v -20 -12 -6
v 20 -12 -6
v 20 12 -6
v -20 12 -6
v -20 -12 6
v 20 -12 6
v 20 12 6
v -20 12 6
g top
f 5 6 7 8
g bottom
f 1 4 3 2
g front
f 1 2 6 5
g back
f 3 4 8 7
g left
f 4 1 5 8
g right
f 2 3 7 6
";
    assert_eq!(box_obj, expected_box);

    let corners = spec_solid_corners(40.0, 24.0, 40.0, 24.0, 12.0);
    assert_eq!(corners[0], (-20.0, -12.0, -6.0));
    assert_eq!(corners[7], (-20.0, 12.0, 6.0));

    let frustum_obj = String::from_utf8(
        execute_cli(&["sculta", "frustum", "40", "30", "16", "10", "20"]).expect("valid frustum"),
    )
    .expect("utf8");
    let expected_frustum = "\
v -20 -15 -10
v 20 -15 -10
v 20 15 -10
v -20 15 -10
v -8 -5 10
v 8 -5 10
v 8 5 10
v -8 5 10
g top
f 5 6 7 8
g bottom
f 1 4 3 2
g front
f 1 2 6 5
g back
f 3 4 8 7
g left
f 4 1 5 8
g right
f 2 3 7 6
";
    assert_eq!(frustum_obj, expected_frustum);

    // Direct kernel emit_solid_obj_zero_check and batch check
    let batch = emit_box_batch_obj(&[(40.0, 24.0, 12.0), (40.0, 24.0, 12.0)]).expect("batch");
    assert_eq!(batch, format!("{expected_box}{expected_box}").into_bytes());
    assert!(emit_box_batch_obj(&[(0.0, 1.0, 1.0)]).is_none());
    assert!(emit_box_batch_zero_check(&[0], &[0, 0], &[0]).is_none());
    let direct = emit_solid_obj_zero_check(
        20.0_f64.to_bits(),
        12.0_f64.to_bits(),
        20.0_f64.to_bits(),
        12.0_f64.to_bits(),
        6.0_f64.to_bits(),
        true,
    );
    assert_eq!(direct, expected_box.as_bytes());
}

#[test]
fn all_eleven_core_commands_and_error_paths_work() {
    assert_eq!(
        execute_cli(&["sculta", "--version"]).expect("version"),
        CLI_VERSION_BANNER.as_bytes()
    );

    let cases: &[&[&str]] = &[
        &["sculta", "cyl", "5", "10", "16"],
        &["sculta", "cylinder", "5", "10", "@0.01"],
        &["sculta", "cone", "5", "0", "10", "16"],
        &["sculta", "cone", "-0.0", "5.5", "10", "@0.015"],
        &["sculta", "cone", "5", "2", "10", "16"],
        &["sculta", "pipe", "12", "9", "30", "16"],
        &["sculta", "sphere", "5", "16", "8"],
        &["sculta", "sphere", "5", "@0.05", "@0.05"],
        &["sculta", "torus", "8", "2", "16", "12"],
        &["sculta", "revolve", "16", "8", "-12", "10", "0", "6", "12"],
        &[
            "sculta", "extrude", "4", "0", "0", "3", "0", "3", "2", "0", "2",
        ],
        &[
            "sculta", "extrude", "4", "0", "0", "0", "2", "3", "2", "3", "0",
        ],
        &[
            "sculta", "sweep", "-1", "-1", "1", "-1", "1", "1", "-1", "1", "--", "0", "0", "0",
            "1", "0", "2", "0", "0", "5",
        ],
    ];
    for args in cases {
        let out = execute_cli(args).expect("valid command");
        let text = String::from_utf8(out).expect("utf8");
        assert!(text.contains("v "), "missing vertices for {args:?}");
        assert!(text.contains("f "), "missing faces for {args:?}");
    }

    // Verify tolerance oracle agreement
    let cyl_tol =
        String::from_utf8(execute_cli(&["sculta", "cyl", "10", "2", "@0.001"]).expect("cyl tol"))
            .expect("utf8");
    let v_count = cyl_tol.matches("v ").count();
    let n = (v_count - 2) / 2;
    assert!(spec_tolerance_segments_ok(10.0, 0.001, n, false));

    // Invalid inputs MUST return Usage error (never panic)
    let bad_cases: &[&[&str]] = &[
        &["sculta"],
        &["sculta", "box", "1", "2"],
        &["sculta", "box", "1", "0", "2"],
        &["sculta", "box", "1", "nan", "2"],
        &["sculta", "frustum", "1", "1", "0", "1", "1"],
        &["sculta", "cyl", "0", "10", "8"],
        &["sculta", "cyl", "1", "1", "@0"],
        &["sculta", "cyl", "1", "1", "@1e-120"],
        &["sculta", "cyl", "1", "1", "bad"],
        &["sculta", "cone", "0", "0", "5", "8"],
        &["sculta", "cone", "1e-10", "5", "5", "8"],
        &["sculta", "pipe", "3", "5", "2", "16"],
        &["sculta", "torus", "1", "1", "8", "8"],
        &["sculta", "torus", "2", "1", "4096", "4096"],
        &["sculta", "revolve", "8", "1", "0", "2", "-1"],
        &["sculta", "revolve", "8", "1", "0"],
        &["sculta", "extrude", "1", "0", "0", "1", "0"],
        &[
            "sculta", "extrude", "1", "0", "0", "2", "2", "0", "2", "2", "0",
        ],
        &["sculta", "sweep", "0", "0", "1", "0", "0", "1"],
        &[
            "sculta", "sweep", "0", "0", "1", "0", "0", "1", "--", "0", "0", "5", "0", "0", "1",
        ],
        &[
            "sculta", "sweep", "0", "0", "1", "0", "0", "1", "--", "0", "0", "0", "1e30", "0", "1",
        ],
        &["sculta", "unknown", "1", "2"],
    ];
    for args in bad_cases {
        assert!(
            matches!(execute_cli(args), Err(CliError::Usage(_))),
            "expected error for {args:?}"
        );
    }

    // CLI OsString entrypoint (invalid args -> ExitCode 2)
    let code = run_cli_os_args([OsString::from("sculta"), OsString::from("bad")]);
    assert_eq!(code, ExitCode::from(2));
}

#[test]
fn all_six_meridian_horology_commands_and_bug_fixes_work() {
    let cases: &[&[&str]] = &[
        &["horo", "turn", "48", "2", "20", "14", "4", "0.3", "0", "0"],
        &[
            "horo", "turn", "48", "2", "20", "14", "4", "0.3", "12", "0.4",
        ],
        &[
            "horo", "rose", "48", "8", "15", "6", "1.2", "0.2", "12", "4",
        ],
        &["horo", "gear", "16", "3", "0.8", "3.0", "1.5", "0.1"],
        &[
            "horo", "arc", "24", "2", "0.08", "4.0", "6.0", "0.0", "3.14", "0.6", "0.5",
        ],
        &[
            "horo", "beam", "16", "2", "0.08", "0", "0", "0", "3", "1", "0.2", "6", "2", "0.5",
            "9", "1", "1.0", "1.0", "0.8", "0.6", "0.8", "0.7", "0.6",
        ],
        &[
            "horo", "ring", "32", "10", "0", "12", "0", "12", "2", "10", "2",
        ],
    ];
    for args in cases {
        let out = execute_horology(args).expect("valid horology command");
        let text = String::from_utf8(out).expect("utf8");
        assert!(text.contains("v "), "missing vertices for {args:?}");
        assert!(text.contains("f "), "missing faces for {args:?}");
    }

    // Fixed bugs from upstream horology.inc:
    // 1. Non-numeric argument MUST return InvalidArgs (exit 2), NOT panic!
    assert_eq!(
        execute_horology(&["horo", "turn", "abc", "2", "20", "14", "4", "0.3", "0", "0"]),
        Err(HorologyError::InvalidArgs)
    );
    // 2. Negative/fractional dents MUST return InvalidArgs, NOT silently truncate `as usize`!
    assert_eq!(
        execute_horology(&[
            "horo", "turn", "48", "2", "20", "14", "4", "0.3", "-5", "0.4"
        ]),
        Err(HorologyError::InvalidArgs)
    );
    assert_eq!(
        execute_horology(&[
            "horo", "turn", "48", "2", "20", "14", "4", "0.3", "3.5", "0.4"
        ]),
        Err(HorologyError::InvalidArgs)
    );
    assert_eq!(
        execute_horology(&[
            "horo", "rose", "48", "8", "15", "6", "1.2", "-0.2", "12", "4"
        ]),
        Err(HorologyError::InvalidArgs)
    );
    assert_eq!(
        execute_horology(&["horo", "unknown", "1"]),
        Err(HorologyError::InvalidArgs)
    );
    assert_eq!(execute_horology(&["horo"]), Err(HorologyError::InvalidArgs));

    let code = run_horology_os_args([
        OsString::from("horo"),
        OsString::from("turn"),
        OsString::from("bad"),
    ]);
    assert_eq!(code, ExitCode::from(2));
}

#[test]
fn kernel_verified_plan_and_emitter_reject_invalid_inputs_cleanly() {
    assert!(VerifiedSpinPlan::new(vec![false, false], 2, true).is_none());
    assert!(VerifiedSpinPlan::new(vec![false], 8, true).is_none());
    let plan = VerifiedSpinPlan::new(vec![true, false, true], 6, false).expect("valid plan");
    assert_eq!(plan.ring_count(), 3);
    assert_eq!(plan.total_vertices(), 8);

    let mut emitter = VerifiedObjEmitter::with_capacity(64);
    assert!(emitter.is_empty());
    assert!(emitter.append_group(b"test"));
    assert!(!emitter.is_empty());
    assert_eq!(emitter.len(), 7);
    assert!(!emitter.as_slice().is_empty());
    assert!(!emitter.append_ring_vertices_cached_z(&[0u64], 0u64)); // odd length
    assert!(!emitter.append_xyz_vertices(&[0u64, 0u64])); // not multiple of 3
    assert!(!emitter.append_sweep_faces(1, 4));
    assert!(!emitter.append_closed_grid_faces(b"x", 1, 4, false));
    assert!(!emitter.append_rail_faces(0, 4));
    assert!(!plan.emit_all_faces(&[0u8], &mut emitter)); // mismatched group_tags len
}
