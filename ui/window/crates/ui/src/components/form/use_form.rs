// SPDX-License-Identifier: AGPL-3.0-or-later
// After react-hook-form's useForm and Controller, with their usual settings.

//! Errors are looked for when the form is sent, and from then on at every change of a field.

use super::field::{Field, FieldError, FieldName, Rules};
use crate::utils::{work, Work};
use rx::untracked;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use view::prelude::*;

/// A field that is on the page, without its type.
struct Registered<T> {
    name: &'static str,
    element: Option<web::Element>,
    has_rules: bool,
    check: Rc<dyn Fn(&T) -> Option<Str>>,
    is_dirty: Rc<dyn Fn(&T, &T) -> bool>,
    /// The text of an uncontrolled field; `None` for a controlled one.
    text: Option<fn(&T) -> &String>,
}

/// The form: `Copy`, so closures use it directly. What is read of it while rendering is followed.
pub struct FormHandle<T> {
    values: State<T>,
    defaults: State<T>,
    errors: State<BTreeMap<Str, FieldError>>,
    dirty_fields: State<BTreeSet<&'static str>>,
    is_dirty: State<bool>,
    is_submitting: State<bool>,
    is_submitted: Ref<bool>,
    /// A reset while the form is being sent makes the rest of the sending void.
    resets: Ref<u32>,
    /// In the order they were registered, in which the first error is looked for.
    fields: Ref<Vec<Registered<T>>>,
}
impl<T> Clone for FormHandle<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for FormHandle<T> {}
impl<T> PartialEq for FormHandle<T> {
    fn eq(&self, other: &Self) -> bool {
        self.values == other.values
    }
}

/// The third argument of `setValue`.
#[derive(Clone, Copy, Default)]
pub struct SetValue {
    pub should_dirty: bool,
    pub should_validate: bool,
}
impl SetValue {
    pub const DIRTY: Self = Self { should_dirty: true, should_validate: false };
}

/// `<Controller>`: what its `render` is given as `field`.
#[derive(Clone)]
pub struct Controlled<V: 'static> {
    pub value: V,
    pub on_change: Callback<V>,
    /// For the element that takes the focus when this field is wrong.
    pub target: Callback<Option<web::Element>>,
}

/// `useForm({defaultValues})`
pub fn use_form<T: Clone + PartialEq + 'static>(default_values: impl FnOnce() -> T) -> FormHandle<T> {
    let values = use_state(default_values);
    FormHandle {
        values,
        defaults: use_state(|| untracked(|| values.get())),
        errors: use_state(BTreeMap::new),
        dirty_fields: use_state(BTreeSet::new),
        is_dirty: use_state(|| false),
        is_submitting: use_state(|| false),
        is_submitted: use_ref(|| false),
        resets: use_ref(|| 0),
        fields: use_ref(Vec::new),
    }
}

impl<T: Clone + PartialEq + 'static> FormHandle<T> {
    // ---- reading ----

    /// `watch(name)`
    pub fn watch<V: Clone>(self, field: Field<T, V>) -> V {
        self.values.with(|values| (field.get)(values).clone())
    }
    /// `watch()`
    pub fn watch_all(self) -> T {
        self.values.get()
    }
    /// `getValues()`: as they are now, not followed.
    pub fn values(self) -> T {
        untracked(|| self.values.get())
    }
    /// `formState.defaultValues`
    pub fn default_values(self) -> T {
        self.defaults.get()
    }
    /// `formState.errors.name?.message`
    pub fn error(self, name: impl FieldName) -> Option<Str> {
        self.errors.with(|errors| errors.get(&name.field_name()).map(|error| error.message.clone()))
    }
    /// `formState.errors`
    pub fn errors(self) -> BTreeMap<Str, FieldError> {
        self.errors.get()
    }
    /// `formState.isDirty`
    pub fn is_dirty(self) -> bool {
        self.is_dirty.get()
    }
    /// `!!formState.dirtyFields.name`
    pub fn is_field_dirty<V>(self, field: Field<T, V>) -> bool {
        self.dirty_fields.with(|fields| fields.contains(field.name))
    }
    /// `formState.isSubmitting`
    pub fn is_submitting(self) -> bool {
        self.is_submitting.get()
    }

    // ---- fields ----

    /// `{...form.register('name', rules)}`: `<Input {..form.register(field!(name), Rules::new())} />`.
    /// The field keeps its own text; the form follows it and writes to it when a value is set.
    pub fn register(self, field: Field<T, String>, rules: Rules<T, String>) -> Attrs {
        self.know(field, rules, Some(field.get));
        let refer = Callback::new(move |element| self.set_element(field.name, element));
        Attrs::new()
            .set("name", field.name)
            .on("change", move |e: AnyEvent| self.changed(field, e.value()))
            .refer(refer)
    }

    /// `<Controller name rules control>`
    pub fn control<V: Clone + PartialEq + 'static>(self, field: Field<T, V>, rules: Rules<T, V>) -> Controlled<V> {
        self.know(field, rules, None);
        Controlled {
            value: self.watch(field),
            on_change: Callback::new(move |value| self.changed(field, value)),
            target: Callback::new(move |element| self.set_element(field.name, element)),
        }
    }

    fn know<V: PartialEq + 'static>(self, field: Field<T, V>, rules: Rules<T, V>, text: Option<fn(&T) -> &String>) {
        let has_rules = !rules.is_empty();
        let check: Rc<dyn Fn(&T) -> Option<Str>> = Rc::new(move |values| rules.check((field.get)(values), values));
        self.fields.update(|fields| {
            if let Some(known) = fields.iter_mut().find(|known| known.name == field.name) {
                (known.check, known.has_rules, known.text) = (check, has_rules, text);
                return;
            }
            fields.push(Registered {
                name: field.name,
                element: None,
                has_rules,
                check,
                is_dirty: Rc::new(move |values, defaults| (field.get)(values) != (field.get)(defaults)),
                text,
            });
        });
    }

    fn set_element(self, name: &str, element: Option<web::Element>) {
        let element = element.map(|element| match element.has_attribute("name") || element.has_attribute("value") {
            true => element,
            false => element.query_selector("input,select,textarea").ok().flatten().unwrap_or(element),
        });
        let text = self.fields.update(|fields| {
            let known = fields.iter_mut().find(|known| known.name == name)?;
            known.element = element.clone();
            known.text
        });
        if let (Some(element), Some(text)) = (element, text) {
            write(&element, untracked(|| self.values.with(|values| text(values).clone())));
        }
    }

    /// The user changed the field.
    fn changed<V: PartialEq + 'static>(self, field: Field<T, V>, value: V) {
        self.values.update(|values| *(field.get_mut)(values) = value);
        self.mark_dirty(field);
        let has_rules = self.fields.with(|fields| fields.iter().any(|known| known.name == field.name && known.has_rules));
        let has_error = untracked(|| self.errors.with(|errors| errors.contains_key(field.name)));
        if self.is_submitted.get() && (has_rules || has_error) {
            self.validate_field(field.name);
        }
    }

    fn mark_dirty<V: PartialEq>(self, field: Field<T, V>) {
        let (values, defaults) = untracked(|| (self.values.get(), self.defaults.get()));
        let is_dirty = values != defaults;
        let mut dirty = untracked(|| self.dirty_fields.get());
        if (field.get)(&values) != (field.get)(&defaults) {
            dirty.insert(field.name);
        } else if is_dirty {
            // Others may differ since they were set without a word about it.
            self.fields.with(|fields| {
                dirty = fields.iter().filter(|known| (known.is_dirty)(&values, &defaults)).map(|known| known.name).collect();
            });
        } else {
            dirty.clear();
        }
        self.dirty_fields.set(dirty);
        self.is_dirty.set(is_dirty);
    }

    /// `setValue(name, value, options)`
    pub fn set_value<V: PartialEq + 'static>(self, field: Field<T, V>, value: V, how: SetValue) {
        self.values.update(|values| *(field.get_mut)(values) = value);
        self.write_texts(Some(field.name));
        if how.should_dirty {
            self.mark_dirty(field);
        }
        if how.should_validate {
            self.validate_field(field.name);
        }
    }

    /// Shows the values in the uncontrolled fields: in the named one, or in all.
    fn write_texts(self, name: Option<&str>) {
        let values = self.values();
        let texts = self.fields.with(|fields| {
            let wanted = fields.iter().filter(|known| name.is_none_or(|name| known.name == name));
            wanted.filter_map(|known| Some((known.element.clone()?, known.text?(&values).clone()))).collect::<Vec<_>>()
        });
        texts.into_iter().for_each(|(element, text)| write(&element, text));
    }

    // ---- errors ----

    pub fn set_error(self, name: impl FieldName, error: impl Into<FieldError>) {
        self.errors.update(|errors| {
            errors.insert(name.field_name(), error.into());
        });
    }
    /// `clearErrors(name)`
    pub fn clear_error(self, name: impl FieldName) {
        let name = name.field_name();
        if untracked(|| self.errors.with(|errors| errors.contains_key(&name))) {
            self.errors.update(|errors| {
                errors.remove(&name);
            });
        }
    }
    /// `clearErrors()`
    pub fn clear_errors(self) {
        self.errors.set(BTreeMap::new());
    }

    fn validate_field(self, name: &'static str) {
        let check = self.fields.with(|fields| fields.iter().find(|known| known.name == name).map(|known| known.check.clone()));
        match check.and_then(|check| check(&self.values())) {
            Some(message) => self.set_error(name, message),
            None => self.clear_error(name),
        }
    }

    fn focus_first_error(self) {
        let wrong = self.errors_now();
        let element = self.fields.with(|fields| {
            let mut wrong = fields.iter().filter(|known| wrong.contains_key(known.name));
            wrong.find_map(|known| known.element.clone())
        });
        if let Some(element) = element.and_then(|element| element.dyn_into::<HtmlElement>().ok()) {
            let _ = element.focus();
        }
    }
    fn errors_now(self) -> BTreeMap<Str, FieldError> {
        untracked(|| self.errors.get())
    }

    // ---- sending ----

    /// `form.handleSubmit(on_valid)()`: calls `on_valid` when no rule is broken and waits for it.
    pub fn handle_submit(self, on_valid: Callback<T, Work>) -> Work {
        let values = self.values();
        self.is_submitting.set(true);
        let resets = self.resets.get();
        work(async move {
            let known = self.fields.with(|fields| {
                fields.iter().filter(|known| known.element.is_some() || known.text.is_none()).map(|known| known.name).collect::<Vec<_>>()
            });
            batch(|| {
                known.into_iter().for_each(|name| self.validate_field(name));
                self.clear_error("root");
            });
            if self.errors_now().is_empty() {
                on_valid.call(values).await;
            } else {
                self.focus_first_error();
                view::set_timeout(0, move || self.focus_first_error());
            }
            if resets == self.resets.get() {
                self.is_submitted.set(true);
                self.is_submitting.set(false);
            }
        })
    }

    /// What `<Form form={form} onSubmit={on_valid}>` does when it is sent: `<Form onSubmit={form.submit(...)}>`.
    pub fn submit(self, on_valid: impl Fn(T) -> Work + 'static) -> Callback {
        let on_valid = Callback::new(on_valid);
        Callback::new(move |()| {
            self.clear_errors();
            view::spawn(self.handle_submit(on_valid.clone()));
        })
    }

    // ---- resetting ----

    /// `reset(values)`
    pub fn reset(self, values: T) {
        self.resets.update(|resets| *resets += 1);
        self.defaults.set(values.clone());
        self.values.set(values);
        self.errors.set(BTreeMap::new());
        self.dirty_fields.set(BTreeSet::new());
        self.is_dirty.set(false);
        self.is_submitted.set(false);
        self.is_submitting.set(false);
        self.write_texts(None);
    }

    /// `reset()`: also resets the `<form>` that the fields stand in, as its switches and boxes expect.
    pub fn reset_to_defaults(self) {
        let forms = self.fields.with(|fields| {
            let forms = fields.iter().filter_map(|known| known.element.as_ref()?.closest("form").ok()?);
            forms.map(|form| form.unchecked_into::<web::HtmlFormElement>()).next()
        });
        if let Some(form) = forms {
            form.reset();
        }
        self.reset(untracked(|| self.defaults.get()));
    }

    /// `resetField(name, {keepError})`
    pub fn reset_field<V: Clone + PartialEq + 'static>(self, field: Field<T, V>, keep_error: bool) {
        let value = untracked(|| self.defaults.with(|defaults| (field.get)(defaults).clone()));
        self.set_value(field, value, SetValue::DIRTY);
        if !keep_error {
            self.clear_error(field);
        }
    }
}

fn write(element: &web::Element, text: String) {
    if dom::value(element) != text {
        let _ = js_sys::Reflect::set(element, &"value".into(), &text.into());
    }
}
