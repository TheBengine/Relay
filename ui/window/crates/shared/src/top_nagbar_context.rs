// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/app_layout/TopNagbarContext.ts

use view::Context;

/// How many bars are above the content.
pub static TOP_NAGBAR_CONTEXT: Context<usize> = Context::new(|| 0);
