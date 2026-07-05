//! # alertforge-node
//!
//! The composition root: it owns configuration, telemetry initialisation, the
//! dependency wiring that turns ports into a running engine, and the axum HTTP
//! server. Business logic lives in the inner crates; this crate only assembles.

#![forbid(unsafe_code)]

pub mod config;
pub mod demo;
pub mod startup;
pub mod telemetry;
