// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/AutocompleteMention.tsx

use super::autocomplete_item::AutocompleteItem;
use super::autocomplete_types::{AutocompleteList, AutocompleteOption};
use base::{tr, Id};
use css::AutocompleteMention as styles;
use editor::composer::special_mentions::SpecialMentionKind;
use shared::avatars::StatusAwareAvatar;
use state::guilds;
use state::theme::color_utils::int2rgb;
use state::user::nickname_utils::{format_user_tag_for_streamer_mode, get_guild_member_nickname, get_nickname};
use view::prelude::*;

/// Members, people, everyone and here, roles: a line stands between each kind and the next.
fn kind_of(option: &AutocompleteOption) -> Option<u8> {
    match option {
        AutocompleteOption::Member(_) => Some(0),
        AutocompleteOption::User(_) => Some(1),
        AutocompleteOption::SpecialMention(_) => Some(2),
        AutocompleteOption::Role(_) => Some(3),
        _ => None,
    }
}

fn row(list: &AutocompleteList, index: usize, option: &AutocompleteOption, guild_id: Option<Id>) -> Option<Node> {
    Some(match option {
        AutocompleteOption::Member(member) => jsx! {
            <AutocompleteItem key={member.user.id} list={list.clone()} index={index}
                icon={jsx! { <StatusAwareAvatar user={member.user.clone()} size={24} guildId={guild_id} /> }}
                name={get_guild_member_nickname(member).into_node()}
                description={format_user_tag_for_streamer_mode(&member.user)}
                data-flx="channel.autocomplete-mention.autocomplete-item.select" />
        },
        AutocompleteOption::User(user) => jsx! {
            <AutocompleteItem key={user.id} list={list.clone()} index={index}
                icon={jsx! { <StatusAwareAvatar user={user.clone()} size={24} /> }}
                name={get_nickname(user, guild_id.filter(|id| guilds().get_guild(*id).is_some()), None).into_node()}
                description={format_user_tag_for_streamer_mode(user)}
                data-flx="channel.autocomplete-mention.autocomplete-item.select--2" />
        },
        AutocompleteOption::SpecialMention(kind) => {
            let description = match kind {
                SpecialMentionKind::Everyone => tr!("Notify everyone who has permission to view this channel."),
                SpecialMentionKind::Here => tr!("Notify everyone online who has permission to view this channel."),
            };
            jsx! {
                <AutocompleteItem key={kind.as_str()} list={list.clone()} index={index} name={kind.as_str().into_node()}
                    description={description} data-flx="channel.autocomplete-mention.autocomplete-item.select--3" />
            }
        }
        AutocompleteOption::Role(role) => {
            let color = (role.color != 0).then(|| int2rgb(role.color));
            let name = jsx! {
                <span style={style! { "color" => color }} data-flx="channel.autocomplete-mention.render-role.span">
                    "@"{role.name.clone()}
                </span>
            };
            jsx! {
                <AutocompleteItem key={role.id} list={list.clone()} index={index} name={name}
                    description={tr!("Notify users with this role who have permission to view this channel.")}
                    data-flx="channel.autocomplete-mention.autocomplete-item.select--4" />
            }
        }
        _ => return None,
    })
}

#[component]
pub fn AutocompleteMention(list: AutocompleteList) -> Node {
    let guild_id = router::use_params().get("guildId").and_then(|id| Id::parse(id));
    let mut drawn = Vec::new();
    let mut before = None;
    for (index, option) in list.options.iter().enumerate() {
        let Some(shown) = row(&list, index, option, guild_id) else { continue };
        let kind = kind_of(option);
        if before.is_some() && before != kind {
            let key = format!("divider-{index}");
            drawn.push(jsx! {
                <div key={key} className={styles::divider} aria-hidden="true" data-flx="channel.autocomplete-mention.divider" />
            });
        }
        before = kind;
        drawn.push(shown);
    }
    drawn.into_node()
}
