// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/lib/forms/RemoteFormReset.ts

use super::FormHandle;
use std::rc::Rc;
use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RemoteFormResetReason {
    Initial,
    IdentityChange,
    RemoteClean,
    Commit,
    ExplicitReset,
}

#[derive(Clone, PartialEq)]
pub struct RemoteFormReset<R: 'static> {
    pub reset_to_remote_values: Callback,
    pub commit_remote_values: Callback<R>,
}

/// The form shows what the server has: from the start, when it is about another thing (`identity`),
/// and when the server's values change while the user has changed nothing.
/// `is_dirty`: `None` asks the form. `on_apply` is told each time.
pub fn use_remote_form_reset<T, R, K>(
    form: FormHandle<T>,
    identity: K,
    remote: Option<R>,
    is_dirty: Option<bool>,
    form_values: impl Fn(&R) -> T + 'static,
    on_apply: impl Fn(&R, RemoteFormResetReason) + 'static,
) -> RemoteFormReset<R>
where
    T: Clone + PartialEq + 'static,
    R: Clone + PartialEq + 'static,
    K: Clone + PartialEq + 'static,
{
    let is_dirty = is_dirty.unwrap_or_else(|| form.is_dirty());
    let latest = use_ref(|| None::<R>);
    let latest_identity = use_ref(|| None::<K>);
    // What the form was last given.
    let applied = use_ref(|| None::<(K, R)>);
    latest.set(remote.clone());
    latest_identity.set(Some(identity.clone()));
    let apply = use_latest(move |(values, reason): (R, RemoteFormResetReason)| {
        form.reset(form_values(&values));
        if let Some(identity) = latest_identity.get() {
            applied.set(Some((identity, values.clone())));
        }
        on_apply(&values, reason);
    });
    use_layout_effect((identity.clone(), remote.clone(), is_dirty), with!((apply) move || {
        let Some(remote) = remote else { return };
        let reason = applied.with(|applied| match applied {
            None => Some(RemoteFormResetReason::Initial),
            Some((known, _)) if *known != identity => Some(RemoteFormResetReason::IdentityChange),
            Some((_, known)) if *known != remote && !is_dirty => Some(RemoteFormResetReason::RemoteClean),
            Some(_) => None,
        });
        if let Some(reason) = reason {
            apply.call((remote, reason));
        }
    }));
    use_memo((), || {
        let apply = Rc::new(apply);
        RemoteFormReset {
            reset_to_remote_values: Callback::new(with!((apply) move |()| {
                if let Some(remote) = latest.get() {
                    apply.call((remote, RemoteFormResetReason::ExplicitReset));
                }
            })),
            commit_remote_values: Callback::new(move |values| apply.call((values, RemoteFormResetReason::Commit))),
        }
    })
}
