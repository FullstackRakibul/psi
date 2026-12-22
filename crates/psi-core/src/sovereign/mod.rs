//! Sovereign, the planner. `route` holds the routing table (`.psi/sovereign.json`):
//! which agent and Oddity model each role gets. Planning, running and checking
//! come in `plan`, `run` and `check`.

pub mod route;

pub use route::{AgentChoice, ModelInfo, RoleInfo, RoleRoute, Routing, MODELS, ROLES};
