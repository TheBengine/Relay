// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/notification/state/NotificationAutoAckStateMachine.ts

use base::Id;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AutoAckWindowConditions {
    pub channel_id: Option<Id>,
    pub is_at_bottom: bool,
    pub can_auto_ack: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AutoAckWindowCommand {
    Enable(Id),
    Disable(Id),
}

#[derive(Clone, Debug, Default)]
pub struct AutoAckWindowSnapshot {
    pub conditions: AutoAckWindowConditions,
    pub commands: Vec<AutoAckWindowCommand>,
}

fn should_enable(conditions: AutoAckWindowConditions) -> bool {
    conditions.channel_id.is_some() && conditions.is_at_bottom && conditions.can_auto_ack
}

/// `autoAck.conditionsChanged`
pub fn transition_auto_ack_window_snapshot(
    snapshot: &AutoAckWindowSnapshot,
    conditions: AutoAckWindowConditions,
) -> AutoAckWindowSnapshot {
    let mut commands = Vec::new();
    if let Some(previous) = snapshot.conditions.channel_id.filter(|_| snapshot.conditions.channel_id != conditions.channel_id) {
        commands.push(AutoAckWindowCommand::Disable(previous));
    }
    if let Some(next) = conditions.channel_id {
        commands.push(if should_enable(conditions) { AutoAckWindowCommand::Enable(next) } else { AutoAckWindowCommand::Disable(next) });
    }
    AutoAckWindowSnapshot { conditions, commands }
}

#[cfg(test)]
mod tests {
    use super::*;
    use AutoAckWindowCommand::*;

    #[test]
    fn follows_the_open_channel() {
        let go = |from: &AutoAckWindowSnapshot, channel: Option<u64>, is_at_bottom, can_auto_ack| {
            transition_auto_ack_window_snapshot(from, AutoAckWindowConditions { channel_id: channel.map(Id), is_at_bottom, can_auto_ack })
        };
        let one = go(&AutoAckWindowSnapshot::default(), Some(1), true, true);
        assert_eq!(one.commands, [Enable(Id(1))]);
        assert_eq!(go(&one, Some(1), true, false).commands, [Disable(Id(1))]);
        assert_eq!(go(&one, Some(2), true, true).commands, [Disable(Id(1)), Enable(Id(2))]);
        assert_eq!(go(&one, Some(2), false, true).commands, [Disable(Id(1)), Disable(Id(2))]);
        assert_eq!(go(&one, None, false, false).commands, [Disable(Id(1))]);
    }
}
