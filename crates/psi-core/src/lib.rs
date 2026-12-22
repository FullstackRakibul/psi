//! psi-core: everything psi pencil does that is not drawing pixels.
//! The Tauri crate is a thin layer of commands over these modules, so the same
//! core can later sit under a different UI (GPUI, Slint) without changes.

pub mod acp;
pub mod agents;
pub mod git;
pub mod install;
pub mod oddity;
pub mod registry;
pub mod shell_env;
pub mod skills;
pub mod snapshot;
pub mod sovereign;
pub mod staging;
pub mod store;
pub mod term;
pub mod workspace;

pub use acp::{AcpClient, AcpEvent, AgentCommand, Decision, PermissionHub, Policy};
pub use snapshot::{OutsideFile, Outside};
pub use staging::{StagedFile, Staging};
pub use store::{Session, Store};
pub use workspace::{Entry, Folder, MultiRoot, Resolved, RootInfo, RootPatch, SharedRoots};
