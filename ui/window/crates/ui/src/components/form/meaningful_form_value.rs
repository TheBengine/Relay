// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/lib/forms/MeaningfulFormValue.ts

use super::{Field, FormHandle, SetValue};

/// Sets `current`, or `clean` where the difference between the two means nothing.
pub fn set_meaningful_form_value<T: Clone + PartialEq + 'static, V: PartialEq + 'static>(
    form: FormHandle<T>,
    field: Field<T, V>,
    current: V,
    clean: V,
    is_meaningfully_dirty: bool,
) {
    form.set_value(field, if is_meaningfully_dirty { current } else { clean }, SetValue::DIRTY);
}
