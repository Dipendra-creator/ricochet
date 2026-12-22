//! Ricochet core: everything that isn't UI.
//!
//! - [`httpfile`]: read and write `.http` request files
//! - [`env`]: environments and `{{variable}}` substitution
//! - [`exec`]: send a request
//! - [`curl`]: import and export curl commands
//! - [`workspace`]: a folder of requests
//! - [`sync`]: share a workspace with your team through Git and GitHub
//! - [`checks`]: checks on responses and values saved for later requests
//! - [`runner`]: run a folder of requests in order
//! - [`import`]: bring in Postman collections and OpenAPI specs
//! - [`snippets`]: a request as code in several languages
//! - [`history`]: local history of what you sent

pub mod checks;
pub mod curl;
pub mod env;
pub mod exec;
pub mod history;
pub mod httpfile;
pub mod import;
pub mod model;
pub mod runner;
pub mod snippets;
pub mod sync;
pub mod workspace;

pub use model::{KeyValue, Request, Response};
pub use workspace::{Node, Workspace};
