//! rustedMemory core library.
//!
//! Provides the shared domain types, state machine, configuration, logging,
//! and error types used by the daemon, compositor backends, and CLI.

pub mod compositor;
pub mod config;
pub mod error;
pub mod logging;
pub mod state;
pub mod types;

pub use compositor::{CompositorBackend, CompositorSnapshot, Event};
pub use config::{Config, classify_application, load_config};
pub use error::{CoreError, CoreResult};
pub use logging::init;
pub use state::{StateMachine, StateMachineConfig, TrackedEntity};
pub use types::{
    ApplicationClass, ApplicationClassification, ApplicationHints, AppliedOptimization,
    OptimizationLevel, OptimizationState, OptimizationTarget, OriginalState, Process, ProcessTree,
    ResourcePressure, Window, Workspace,
};
