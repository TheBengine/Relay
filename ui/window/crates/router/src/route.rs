// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/components/router/{RouterBuilder,RouterTypes,RouterErrors}.ts

use crate::pattern::{Params, Pattern};
use crate::router::{Router, To};
use std::rc::Rc;
use view::{Node, Str};
use wasm_bindgen::JsValue;
use web_sys::Url;

pub struct Redirect {
    pub to: To,
    /// A guard's redirect takes the place of the entry unless it says `false`.
    pub replace: bool,
}

/// What a guard answers.
pub enum Entered {
    Stay,
    Redirect(Redirect),
    NotFound,
}
impl Entered {
    pub fn redirect(to: impl Into<Str>) -> Self {
        Entered::Redirect(Redirect { to: To::path(to), replace: true })
    }
}

/// One route on the way from the root to the page.
#[derive(Clone)]
pub struct Match {
    pub route: Rc<Route>,
    pub params: Params,
}

pub struct RouteContext {
    pub url: Url,
    pub params: Params,
    pub state: JsValue,
    pub matches: Rc<[Match]>,
    pub router: Rc<Router>,
}

#[derive(Clone)]
pub struct RouteProps {
    pub params: Params,
    pub url: Url,
}

type Guard = Rc<dyn Fn(&RouteContext) -> Entered>;
type Leave = Rc<dyn Fn(&RouteContext)>;
type Page = Rc<dyn Fn(RouteProps) -> Node>;
type Layout = Rc<dyn Fn(RouteProps, Node) -> Node>;

/// ```ignore
/// Route::new("channels").path("/channels/:guildId").layout(|_, page| jsx!(<Channels>{page}</Channels>))
///     .children([Route::new("channel").path("/channels/:guildId/:channelId").page(|_| slots::CHANNEL_PAGE.call(()))])
/// ```
pub struct Route {
    pub id: &'static str,
    pub(crate) parent: Option<&'static str>,
    path: Option<&'static str>,
    pub(crate) enter: Option<Guard>,
    pub(crate) leave: Option<Leave>,
    pub(crate) page: Option<Page>,
    pub(crate) layout: Option<Layout>,
    children: Vec<Route>,
}

impl Route {
    pub fn new(id: &'static str) -> Self {
        Self { id, parent: None, path: None, enter: None, leave: None, page: None, layout: None, children: Vec::new() }
    }
    pub fn path(mut self, path: &'static str) -> Self {
        self.path = Some(path);
        self
    }
    pub fn on_enter(mut self, guard: impl Fn(&RouteContext) -> Entered + 'static) -> Self {
        self.enter = Some(Rc::new(guard));
        self
    }
    pub fn on_leave(mut self, leave: impl Fn(&RouteContext) + 'static) -> Self {
        self.leave = Some(Rc::new(leave));
        self
    }
    /// Runs as a component of its own: hooks may be used in it.
    pub fn page(mut self, page: impl Fn(RouteProps) -> Node + 'static) -> Self {
        self.page = Some(Rc::new(page));
        self
    }
    /// Around the page and every layout further in. Runs as a component of its own too.
    pub fn layout(mut self, layout: impl Fn(RouteProps, Node) -> Node + 'static) -> Self {
        self.layout = Some(Rc::new(layout));
        self
    }
    pub fn children(mut self, children: impl IntoIterator<Item = Route>) -> Self {
        self.children.extend(children);
        self
    }

    pub(crate) fn has_path(&self) -> bool {
        self.path.is_some()
    }
    pub(crate) fn pattern(&self) -> Pattern {
        Pattern::new(self.path)
    }
    /// This route, then everything below it.
    pub(crate) fn flatten(mut self, parent: Option<&'static str>, into: &mut Vec<Rc<Route>>) {
        self.parent = parent;
        let children = std::mem::take(&mut self.children);
        let id = self.id;
        into.push(Rc::new(self));
        for child in children {
            child.flatten(Some(id), into);
        }
    }
}
