// SPDX-License-Identifier: AGPL-3.0-or-later

//! Which page the address bar asks for.
//!
//! - `state` moves with `transition_to(path)` / `replace_with(path)` and follows the router with `Router::subscribe`.
//! - `app` puts the table of pages together from `Route`s; their pages come from the areas through slots.
//! - A page reads `use_params()` and `use_location()`; a link that is not a plain `<a href>` is a `<Link to=.. />`.
//!
//! Nothing is loaded late in this window, so `preload` of the source has no counterpart.

mod bootstrap;
mod browser_navigation;
mod history;
mod navigation_adapter;
mod pattern;
mod react;
mod route;
mod router;
mod scroll_restoration;
mod utils;

pub use bootstrap::bootstrap_synthetic_history;
pub use history::{history, BrowserHistory};
pub use navigation_adapter::go_back_or;
pub use pattern::Params;
pub use react::{use_location, use_params, use_router, Link, Outlet, RouterProvider};
pub use route::{Entered, Match, Redirect, Route, RouteContext, RouteProps};
pub use router::{NavigateOptions, Router, RouterState, Scroll, To};
pub use scroll_restoration::install_scroll_restoration;
pub use utils::{document_url, get_current_path, intercept, on_intercept, replace_with, transition_to};
