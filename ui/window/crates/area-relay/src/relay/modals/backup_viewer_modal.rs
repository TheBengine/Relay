// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/modals/BackupViewerModal.tsx

use crate::relay::components::relay_controls::{FieldError, Note};
use css::RelaySettings as styles;
use host::relay::{self, RelayError};
use serde::Deserialize;
use serde_json::{json, Value};
use std::cell::Cell;
use std::rc::Rc;
use ui::commands::modal_commands;
use ui::components::form::Input;
use ui::dialogs::{modal, ModalSize};
use ui::{Button, ButtonVariant, Trans};
use view::prelude::*;

const PAGE: u32 = 50;

/// An opened history backup. It stays in the core.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct OpenedBackup {
    pub created_at: Str,
    pub server_id: Str,
    pub user_id: Str,
}

#[derive(Debug, PartialEq, Deserialize)]
struct SavedMessage {
    sequence: u64,
    content: Str,
    attachments: Vec<Str>,
    author_id: Str,
    scope: Str,
}
#[derive(Debug, PartialEq, Deserialize)]
struct BackupPage {
    total: u32,
    rows: Vec<SavedMessage>,
}

/// "Saved History": reads an opened backup, one page of matches at a time.
#[component]
pub fn BackupViewerModal(opened: OpenedBackup) -> Node {
    let query = use_state(Str::default);
    let page = use_state(|| 0u32);
    let result = use_state(|| None::<Rc<BackupPage>>);
    let error = use_state(|| None::<RelayError>);
    use_effect((query.get(), page.get()), move || {
        let live = Rc::new(Cell::new(true));
        let timer = Timer::after(150, with!((live) move || {
            let params = json!({"query": query.get(), "page": page.get()});
            view::spawn(async move {
                match relay::invoke::<BackupPage>("e2ee.backup.messages", &params).await {
                    _ if !live.get() => {}
                    Ok(found) => result.set(Some(Rc::new(found))),
                    Err(refused) => error.set(Some(refused)),
                }
            });
        }));
        move || {
            live.set(false);
            drop(timer);
        }
    });
    let close = || {
        view::spawn(async { drop(relay::invoke::<Value>("e2ee.backup.close", &()).await) });
        modal_commands::pop();
    };
    let result = result.get();
    let total = result.as_ref().map_or(0, |result| result.total);
    let start = page.get() * PAGE;
    let end = (start + PAGE).min(total);
    let first = if total == 0 { 0 } else { start + 1 };
    let OpenedBackup { created_at, server_id, user_id } = opened;
    jsx! {
        <modal::Root size={ModalSize::Large} centered data-flx="relay.backup-viewer.root">
            <modal::Header title={jsx! { <Trans>"Saved History"</Trans> }} />
            <modal::Content>
                <modal::ContentLayout>
                    <div className={styles::stack}>
                        <modal::Description>
                            <Trans>"This view comes from the backup you opened. It is separate from live chat and does not verify new messages or devices."</Trans>
                        </modal::Description>
                        <Note>{format!("Created: {created_at} · Community ID: {server_id} · Account ID: {user_id}")}</Note>
                        <Input value={query.get()} maxLength={256} placeholder="Search saved text, conversation or author"
                            onChange={move |event: AnyEvent| {
                                query.set(event.value().into());
                                page.set(0);
                            }} />
                        {result.as_ref().filter(|result| result.rows.is_empty()).map(|_| jsx! {
                            <Note><Trans>"No saved messages match this search."</Trans></Note>
                        })}
                        <div className={styles::list}>
                            {result.iter().flat_map(|result| &result.rows).map(saved_message).collect::<Vec<_>>()}
                        </div>
                        <FieldError error={error.get()} />
                    </div>
                </modal::ContentLayout>
            </modal::Content>
            <modal::Footer>
                <Button variant={ButtonVariant::Secondary} disabled={page.get() == 0} onClick={move || page.update(|page| *page -= 1)}>
                    <Trans>"Previous saved messages"</Trans>
                </Button>
                <span className={styles::listRowMeta}>{format!("{first}–{end} of {total}")}</span>
                <Button variant={ButtonVariant::Secondary} disabled={end >= total} onClick={move || page.update(|page| *page += 1)}>
                    <Trans>"Next saved messages"</Trans>
                </Button>
                <Button onClick={close}><Trans>"Close saved history"</Trans></Button>
            </modal::Footer>
        </modal::Root>
    }
}

fn saved_message(row: &SavedMessage) -> Node {
    let attachments = row.attachments.iter().map(|name| jsx! {
        <span key={name.clone()} className={styles::listRowMeta}>{format!("Attachment: {name}")}</span>
    });
    jsx! {
        <div key={row.sequence.to_string()} className={styles::card}>
            <span className={styles::listRowMeta}>{format!("Saved message {}", row.sequence)}</span>
            <span>{row.content.clone()}</span>
            {attachments.collect::<Vec<_>>()}
            <span className={styles::listRowMeta}>{format!("Author ID: {} · Conversation ID: {}", row.author_id, row.scope)}</span>
        </div>
    }
}
