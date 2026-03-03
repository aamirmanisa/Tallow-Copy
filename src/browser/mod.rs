//! Browser automation module for Nixe.
//!
//! Provides CDP-based browser control with process lifecycle management,
//! page navigation with lifecycle events, element querying with auto-waiting,
//! and typed error handling.

pub mod cdp;
pub mod element;
pub mod error;
pub mod page;
pub mod process;

pub use cdp::CdpClient;
pub use element::ElementHandle;
pub use error::{BrowserError, NavigationError};
pub use page::{NavigationResult, Page, WaitUntil};
pub use process::{BrowserConfig, BrowserProcess};
