// SPDX-License-Identifier: AGPL-3.0-or-later

use base::text::utf16_len;
use std::rc::Rc;
use view::prelude::*;

/// One field of a form's values, written `field!(name)`.
pub struct Field<T, V> {
    pub name: &'static str,
    pub get: fn(&T) -> &V,
    pub get_mut: fn(&mut T) -> &mut V,
}
impl<T, V> Clone for Field<T, V> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T, V> Copy for Field<T, V> {}

/// `field!(name)`, `field!(notes.text)`: a [`Field`](crate::components::form::Field) of the form it is given to.
#[macro_export]
macro_rules! field {
    ($first:ident $(. $more:ident)*) => {
        $crate::components::form::Field {
            name: concat!(stringify!($first) $(, ".", stringify!($more))*),
            get: |values| &values.$first$(.$more)*,
            get_mut: |values| &mut values.$first$(.$more)*,
        }
    };
}

/// Errors are kept by name; the server names fields too, and `"root"` is the form itself.
pub trait FieldName {
    fn field_name(&self) -> Str;
}
impl FieldName for &'static str {
    fn field_name(&self) -> Str {
        Str::Static(self)
    }
}
impl FieldName for Str {
    fn field_name(&self) -> Str {
        self.clone()
    }
}
impl<T, V> FieldName for Field<T, V> {
    fn field_name(&self) -> Str {
        Str::Static(self.name)
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct FieldError {
    pub message: Str,
    /// `type: 'server'`
    pub is_server: bool,
}
impl FieldError {
    pub fn server(message: impl Into<Str>) -> Self {
        Self { message: message.into(), is_server: true }
    }
}
impl<S: Into<Str>> From<S> for FieldError {
    fn from(message: S) -> Self {
        Self { message: message.into(), is_server: false }
    }
}

/// What `required` finds missing.
pub trait CanBeEmpty {
    fn is_empty(&self) -> bool;
}
impl CanBeEmpty for String {
    fn is_empty(&self) -> bool {
        self.is_empty()
    }
}
impl CanBeEmpty for Str {
    fn is_empty(&self) -> bool {
        self.as_str().is_empty()
    }
}
impl CanBeEmpty for bool {
    fn is_empty(&self) -> bool {
        !self
    }
}
impl<V> CanBeEmpty for Option<V> {
    fn is_empty(&self) -> bool {
        self.is_none()
    }
}
impl<V> CanBeEmpty for Vec<V> {
    fn is_empty(&self) -> bool {
        self.is_empty()
    }
}

type Check<T, V> = Rc<dyn Fn(&V, &T) -> Option<Str>>;

/// The second argument of `register`. The first rule that is broken gives the message,
/// so write them as react-hook-form asks them: required, lengths, pattern, validate.
/// An empty message (`required: true` in the source) stops the form without a text.
pub struct Rules<T, V>(Vec<Check<T, V>>);

impl<T, V> Clone for Rules<T, V> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}
impl<T, V> Default for Rules<T, V> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T: 'static, V: 'static> Rules<T, V> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sees all values of the form too.
    pub fn validate(mut self, check: impl Fn(&V, &T) -> Option<Str> + 'static) -> Self {
        self.0.push(Rc::new(check));
        self
    }

    pub fn required(self, message: impl Into<Str>) -> Self
    where
        V: CanBeEmpty,
    {
        let message = message.into();
        self.validate(move |value, _| value.is_empty().then(|| message.clone()))
    }

    pub(super) fn check(&self, value: &V, values: &T) -> Option<Str> {
        self.0.iter().find_map(|check| check(value, values))
    }
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Empty text breaks none of these: that is for `required` to say.
impl<T: 'static> Rules<T, String> {
    pub fn min_length(self, least: usize, message: impl Into<Str>) -> Self {
        let message = message.into();
        self.validate(move |text, _| (!text.is_empty() && utf16_len(text) < least).then(|| message.clone()))
    }
    pub fn max_length(self, most: usize, message: impl Into<Str>) -> Self {
        let message = message.into();
        self.validate(move |text, _| (utf16_len(text) > most).then(|| message.clone()))
    }
    pub fn pattern(self, fits: impl Fn(&str) -> bool + 'static, message: impl Into<Str>) -> Self {
        let message = message.into();
        self.validate(move |text, _| (!text.is_empty() && !fits(text)).then(|| message.clone()))
    }
}
