// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/ui/utils/DocumentPlacement.ts

use crate::floating::{Placement, Side};
use view::prelude::*;

/// Left and right change places where the page is written from right to left.
pub fn to_document_placement(placement: Placement, element: Option<&web::Element>) -> Placement {
    let document = element.and_then(|element| element.owner_document()).unwrap_or_else(dom::document);
    let rtl = document.document_element().and_then(|root| root.get_attribute("dir")).as_deref() == Some("rtl");
    let side = match placement.side {
        Side::Left if rtl => Side::Right,
        Side::Right if rtl => Side::Left,
        side => side,
    };
    Placement { side, ..placement }
}
