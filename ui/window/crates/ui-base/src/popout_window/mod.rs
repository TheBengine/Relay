// SPDX-License-Identifier: AGPL-3.0-or-later

//! Parts of the page in windows (or frames) of their own. They stay part of
//! our tree: contexts, state and events work as if they stood in the page.
//!
//! ```ignore
//! {is_open.get().then(|| jsx! {
//!     <PopoutWindow windowKey="editor" windowGeneration={1} title="Custom CSS" width={900} height={600}
//!         onClosed={move |(_, _)| is_open.set(false)}>
//!         <Editor />
//!     </PopoutWindow>
//! })}
//! ```

mod mirrored_document_portal;
mod popout_titlebar;
#[allow(clippy::module_inception)]
mod popout_window;
mod popout_window_document;
mod popout_window_manager;

pub use mirrored_document_portal::{set_layers_of_document, MirroredDocumentPortal, MirroredDocumentTarget};
pub use popout_titlebar::PopoutTitlebar;
pub use popout_window::{PopoutWindow, PopoutWindowCloseReason};
pub use popout_window_document::{mount_mirrored_document, MirroredDocument, StylesheetExclude};
pub use popout_window_manager::{PopoutDescriptor, PopoutWindowManager};
