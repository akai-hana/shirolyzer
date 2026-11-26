#![recursion_limit = "256"]
#![allow(clippy::needless_range_loop, clippy::type_complexity)]

/// Version of the JSON report schema written by the CLI report commands.
pub const JSON_SCHEMA_VERSION: u64 = 1;

pub mod analysis;
pub mod commands;
pub mod config;
pub mod corpus;
pub mod model;
pub mod output;
pub mod scoring;
pub mod search;
pub mod util;
