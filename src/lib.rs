//! RustLead — lead-data pipeline: ingest -> clean -> validate -> dedupe ->
//! enrich -> export. Pure std Rust, zero dependencies, streaming + parallel.

pub mod eval;
pub mod gen;
pub mod lead;
pub mod normalize;
pub mod pipeline;
pub mod validate;
