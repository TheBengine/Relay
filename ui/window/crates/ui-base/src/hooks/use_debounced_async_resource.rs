// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/hooks/useDebouncedAsyncResource.ts

use std::future::Future;
use view::prelude::*;
use view::web::AbortController;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ResourceStatus {
    Pending,
    Failed,
    Ready,
}

/// `value` is the last one there was, also while another is on its way.
#[derive(Clone, Debug, PartialEq)]
pub struct AsyncResource<I, V> {
    pub status: ResourceStatus,
    pub input: I,
    pub value: Option<V>,
}

/// Loads what belongs to `input` once it has stayed the same for `delay_ms`; `None` loads nothing.
/// `load` gets a signal that is aborted when the answer is no longer wanted.
pub fn use_debounced_async_resource<I, V, E, F>(
    input: Option<I>,
    delay_ms: i32,
    load: impl Fn(I, web::AbortSignal) -> F + 'static,
    on_error: impl Fn(E, &I) + 'static,
) -> Option<AsyncResource<I, V>>
where
    I: Clone + PartialEq + 'static,
    V: Clone + PartialEq + 'static,
    E: 'static,
    F: Future<Output = Result<V, E>> + 'static,
{
    let resource = use_state(|| None::<AsyncResource<I, V>>);
    let load = use_latest(move |(input, signal): (I, web::AbortSignal)| load(input, signal));
    let on_error = use_latest(move |(error, input): (E, I)| on_error(error, &input));
    use_effect((delay_ms, input.clone()), move || {
        let input = input?;
        let controller = AbortController::new().ok()?;
        let signal = controller.signal();
        let known = move || rx::untracked(|| resource.with(|known| known.as_ref().and_then(|known| known.value.clone())));
        let timer = Timer::after(delay_ms, move || {
            resource.set(Some(AsyncResource { status: ResourceStatus::Pending, input: input.clone(), value: known() }));
            let answer = load.call((input.clone(), signal.clone()));
            view::spawn(async move {
                let answer = answer.await;
                if signal.aborted() {
                    return;
                }
                rx::batch(|| {
                    let (status, value) = match answer {
                        Ok(value) => (ResourceStatus::Ready, Some(value)),
                        Err(error) => {
                            on_error.call((error, input.clone()));
                            (ResourceStatus::Failed, known())
                        }
                    };
                    resource.set(Some(AsyncResource { status, input, value }));
                });
            });
        });
        Some(move || {
            drop(timer);
            controller.abort();
        })
    });
    resource.get()
}
