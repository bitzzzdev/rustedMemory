//! rustedMemory core library.
//!
//! Provides the shared domain types, state machine, configuration, logging,
//! and error types used by the daemon, compositor backends, and CLI.

pub mod config;
pub mod compositor;
pub mod error;
pub mod logging;
pub mod state;
pub mod types;

pub use config::{classify_application, load_config, Config};
pub use compositor::{CompositorBackend, CompositorSnapshot, Event};
pub use error::{CoreError, CoreResult};
pub use logging::init;
pub use state::{StateMachine, StateMachineConfig, TrackedEntity};
pub use types::{
    ApplicationClass, ApplicationClassification, ApplicationHints, AppliedOptimization,
    OptimizationLevel, OptimizationState, OriginalState, OptimizationTarget, Process,
    ProcessTree, ResourcePressure, Window, Workspace,
};
