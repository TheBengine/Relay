// SPDX-License-Identifier: AGPL-3.0-or-later
use super::visual::Moving;

#[derive(Default)]
pub(crate) struct Projection;
impl Projection {
    pub(crate) fn is_projecting(&self) -> bool {
        false
    }
    pub(crate) fn write(&self, _: &Moving) {}
    pub(crate) fn end(&self) {}
}
impl Moving {
    pub(crate) fn before_render(&self, _: &super::element::Motion) {}
    pub(crate) fn after_render(&self) {}
}
