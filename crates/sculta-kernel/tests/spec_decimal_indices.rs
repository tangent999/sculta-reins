//! Verify transitions between decimal widths and the full-width fallback.
use sculta_kernel::format_usize_obj;

#[test]
fn obj_indices_match_decimal_on_boundaries_and_interior_zeroes() {
    for value in (0usize..=10_001).chain([
        10_100,
        20_003,
        99_999,
        100_000,
        100_001,
        110_010,
        999_999,
        1_000_000,
        1_000_001,
        8_388_608,
        9_999_999,
        10_000_000,
        10_000_001,
        99_999_999,
        100_000_000,
        usize::MAX,
    ]) {
        assert_eq!(
            format_usize_obj(value),
            value.to_string().as_bytes(),
            "index {value}"
        );
    }
}
