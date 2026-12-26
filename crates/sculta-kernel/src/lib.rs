//! **Assurance Level L3+ (`sculta-kernel`)**: Unbounded Verus-proved zero-bounds-check
//! 3D mesh topology, Dragonbox float/integer OBJ formatting, and streaming geometry
//! emission kernel.
//!
//! - Verified under `cargo reins verus` (`cargo verus verify -- --no-cheating`) with
//!   `unsafe_code = "forbid"`, zero `assume`, zero `admit`, zero `external_body`,
//!   and zero `#[verus::trusted]` holes in governed source.
//! - Lowers Z3-proved bounds, capacity, and lookup-table invariants exclusively
//!   through the locked TCB crate `reins-proved-ops` (`P3-G`).

pub mod dragonbox_kernel;
mod dragonbox_tables;
pub mod fmt_kernel;
pub mod spec_mesh;
pub mod topology_kernel;

pub use dragonbox_kernel::format_f64_bits_obj;
pub use fmt_kernel::format_usize_obj;
pub use spec_mesh::{
    MAX_F64_DISPLAY_BYTES, MAX_QUAD_LINE_BYTES, MAX_TRI_LINE_BYTES, MAX_USIZE_DEC_BYTES,
    MAX_VERTEX_BUDGET, MAX_VERTEX_LINE_BYTES,
};
pub use topology_kernel::{
    VerifiedObjEmitter, VerifiedSpinPlan, emit_box_batch_zero_check, emit_solid_obj_zero_check,
};
