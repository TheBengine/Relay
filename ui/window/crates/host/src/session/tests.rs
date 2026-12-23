// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;
use crate::http::{answer_with, Reply};
use std::cell::RefCell;

const ANNA: Id = Id(1_000_000_000_000_000_001);
const BO: Id = Id(1_000_000_000_000_000_002);

fn run(work: impl std::future::Future<Output = ()> + 'static) {
    let done = Rc::new(Cell::new(false));
    let set = done.clone();
    spawn(async move {
        work.await;
        set.set(true);
    });
    assert!(done.get());
}

fn sign_in(user: Id, token: &'static str) {
    run(async move { session().login(token.into(), user, None).await.unwrap() });
}

#[test]
fn accounts_come_and_go() {
    let asked = Rc::new(RefCell::new(Vec::new()));
    let note = asked.clone();
    answer_with(move |out| {
        note.borrow_mut().push(out.path.clone());
        let anna = out.headers.contains(&("Authorization".into(), "anna-2".into()));
        Reply::of(if anna { 200 } else { 401 }, json!({"id": ANNA}))
    });
    run(session().initialize());
    assert!(session().is_initialized() && !session().is_authenticated());

    sign_in(ANNA, "anna");
    session().set_token("anna-2".into());
    app().set("AccountOnly", "of anna");
    sign_in(BO, "bo");
    assert_eq!(session().user_id(), Some(BO));
    assert_eq!(session().accounts().len(), 2);
    assert_eq!(app().get("AccountOnly"), None);
    assert_eq!(raw::get(TOKEN).as_deref(), Some("bo"));
    let stored = Rc::new(RefCell::new(Vec::new()));
    let list = stored.clone();
    run(async move { *list.borrow_mut() = accounts::list().await });
    assert!(stored.borrow().iter().any(|account| account.user_id == ANNA && &*account.token == "anna-2"));

    let key = accounts::account_key(ANNA);
    run(async move { session().switch_account(&key).await.unwrap() });
    assert_eq!(session().token().as_deref(), Some("anna-2"));
    assert_eq!(app().get("AccountOnly").as_deref(), Some("of anna"));

    let key = accounts::account_key(BO);
    run(async move { assert_eq!(session().switch_account(&key).await, Err(SwitchError::Expired)) });
    assert!(session().accounts().iter().any(|account| account.user_id == BO && !account.is_valid));
    assert_eq!(session().user_id(), Some(ANNA));

    run(session().logout(true));
    assert_eq!(asked.borrow().last().map(String::as_str), Some("/auth/logout"));
    assert!(!session().is_authenticated() && raw::get(TOKEN).is_none());
    assert_eq!(session().accounts().len(), 1);
}
