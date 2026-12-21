//! psi-core: everything psi-desktop does that is not drawing pixels.
//! The Tauri crate is a thin layer of commands over these modules, so the same
//! core can later sit under a different UI (GPUI, Slint) without changes.

pub mod acp;
pub mod agents;
pub mod git;
pub mod install;
pub mod registry;
pub mod store;
pub mod workspace;

pub use acp::{AcpClient, AcpEvent, AgentCommand, Decision, PermissionHub, Policy};
pub use store::{Session, Store};
pub use workspace::{Entry, Folder, MultiRoot, Resolved, RootInfo, RootPatch, SharedRoots};
