// SPDX-License-Identifier: AGPL-3.0-or-later

//! Against what the source answers: `fixtures/thread_permissions.json` is its own ThreadPermissionCases.json,
//! `fixtures/rules.json` was written by running its functions over every combination.

use super::*;
use crate::constants::limit_config_metadata::LIMIT_KEYS;
use crate::Permissions;
use serde_json::Value;

fn read(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn named(name: &str) -> Permissions {
    Permissions::NAMED.iter().find(|(known, _)| *known == name).unwrap().1
}

#[test]
fn threads_as_in_the_source_cases() {
    use threads::*;
    let cases = read(include_str!("../../fixtures/thread_permissions.json"));
    for case in cases.as_array().unwrap() {
        let (actor, thread, args) = (&case["actor"], &case["thread"], &case["args"]);
        let is = |of: &Value, name: &str| of[name].as_bool().unwrap_or(false);
        let permissions = actor["perms"].as_array().unwrap().iter().map(|name| named(name.as_str().unwrap()));
        let actor = Actor {
            permissions: permissions.fold(Default::default(), |all, one| all | one),
            is_owner: is(actor, "isOwner"),
            timed_out: is(actor, "timedOut"),
        };
        let on = Context {
            actor,
            kind: thread["type"].as_u64().unwrap_or(11) as u32,
            archived: is(thread, "archived"),
            locked: is(thread, "locked"),
            invitable: thread["invitable"].as_bool().unwrap_or(true),
            is_thread_owner: is(&case["actor"], "isThreadOwner"),
            is_member: is(&case["actor"], "isMember"),
        };
        let answer = match case["fn"].as_str().unwrap() {
            "isThreadModerator" => {
                assert_eq!(is_moderator(&actor), case["expect"], "{}", case["name"]);
                continue;
            }
            "canViewThread" => can_view(&on),
            "threadWriteBlock" => can_write(
                match args["action"].as_str().unwrap() {
                    "send" => Write::Send,
                    "react" => Write::React,
                    "pin" => Write::Pin,
                    "edit" => Write::Edit,
                    _ => Write::Delete,
                },
                &on,
            ),
            "canUnarchive" => can_unarchive(&on),
            "threadPatchRequirement" => {
                let (patch, has) = (&args["patch"], |name: &str| args["patch"].get(name).is_some());
                let patch = Patch {
                    name: has("name"),
                    archived: patch["archived"].as_bool(),
                    auto_archive_duration: has("auto_archive_duration"),
                    locked: patch["locked"].as_bool(),
                    invitable: has("invitable"),
                    rate_limit_per_user: has("rate_limit_per_user"),
                    flags: patch["flags"].as_u64().map(|flags| flags as u32),
                    applied_tags: has("applied_tags"),
                };
                can_patch(&patch, args["currentFlags"].as_u64().unwrap_or(0) as u32, &on)
            }
            "canSetTags" => can_set_tags(&on, is(args, "touchesModeratedTag")),
            "canJoinThread" => can_join(&on),
            "canAddThreadMember" => {
                let target = &args["target"];
                can_add_member(&on, target["canViewParent"].as_bool().unwrap_or(true), is(target, "isModerator"))
            }
            "canRemoveThreadMember" => can_remove_member(&on),
            "canLeave" => can_leave(&on),
            "canDeleteThread" => can_delete(&actor),
            "canCreateThread" => can_create(
                &actor,
                match args["kind"].as_str().unwrap() {
                    "from_message" => Create::FromMessage,
                    "public" => Create::Public,
                    "private" => Create::Private,
                    _ => Create::ForumPost,
                },
            ),
            "canListArchivedThreads" => can_list_archived(&actor, is(args, "privateThreads")),
            other => panic!("{other}"),
        };
        assert_eq!(answer.err(), case["expect"].as_str(), "{}", case["name"]);
    }
}

#[test]
fn accounts_as_the_source_answers() {
    use account::*;
    let rules = read(include_str!("../../fixtures/rules.json"));
    let results = rules["gate_results"].as_array().unwrap();
    let mut asked = 0;
    for (name, answers) in rules["gates"].as_object().unwrap() {
        let (mode, action) = name.split_once(',').unwrap();
        for (at, wanted) in answers.as_array().unwrap().iter().enumerate() {
            let gate = gate(&Gate {
                tier: ["unclaimed", "unverified", "verified"][at / 16],
                mode,
                action,
                identity_mode: ["email", "username"][at / 8 % 2],
                has_email: at / 4 % 2 == 1,
                guild_join_gate_applies: at / 2 % 2 == 1,
                is_guild_owner: at % 2 == 1,
            });
            let got = gate.err().map(|denial| format!("{} {}", denial.need, denial.code)).unwrap_or_default();
            assert_eq!(got, results[wanted.as_u64().unwrap() as usize], "{name} {at}");
            asked += 1;
        }
    }
    assert_eq!(asked, 2 * 24 * 48);
    for (facts, wanted) in rules["tiers"].as_object().unwrap() {
        let facts_: Vec<&str> = facts.split(',').collect();
        let [program, sso, identity_mode, effective_basis, email, verified, local_credential] = facts_[..] else {
            panic!()
        };
        let facts_ = Facts {
            is_program: program == "1",
            signs_in_elsewhere: sso == "1",
            identity_mode,
            effective_basis,
            has_email: email == "1",
            email_verified: verified == "1",
            local_credential,
        };
        assert_eq!(tier(&facts_), wanted.as_str().unwrap(), "{facts}");
    }
}

#[test]
fn pictures_and_limits_as_in_the_source() {
    use assets::{Animated, Asset::*};
    let rules = read(include_str!("../../fixtures/rules.json"));
    let kinds = [
        ("avatar", Avatar),
        ("guild_icon", GuildIcon),
        ("banner", Banner),
        ("splash", Splash),
        ("embed_splash", EmbedSplash),
        ("sign_in_backdrop", SignInBackdrop),
        ("role_icon", RoleIcon),
        ("emoji", Emoji),
        ("sticker", Sticker),
        ("attachment", Attachment),
    ];
    assert_eq!(rules["assets"].as_object().unwrap().len(), kinds.len());
    for (name, kind) in kinds {
        let policy = kind.policy();
        let animated = match policy.animated {
            Animated::Never => "never",
            Animated::Always => "always",
            Animated::Premium => "premium",
        };
        let (least, most) = policy.sides.unwrap_or_default();
        let got = serde_json::json!([
            kind.accept(true),
            kind.accept(false),
            kind.upload_names(true),
            kind.moving_names(),
            animated,
            policy.max_bytes,
            least,
            most
        ]);
        assert_eq!(got, rules["assets"][name], "{name}");
    }
    assert!(Avatar.allows(".JPG") && Avatar.allows("webp") && !RoleIcon.allows("gif"));
    for key in LIMIT_KEYS {
        assert_eq!(Some(limits::restricted_default(key)), rules["restricted"][key].as_f64(), "{key}");
        assert_eq!(Some(limits::stock_default(key)), rules["stock"][key].as_f64(), "{key}");
    }
}
