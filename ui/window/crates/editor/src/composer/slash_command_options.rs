// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/slashCommandOptions.ts

use super::command_option::CommandOption;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PartitionedCommandOptions {
    pub required: Vec<CommandOption>,
    pub optional: Vec<CommandOption>,
}

pub fn partition_slash_command_options(options: &[CommandOption]) -> PartitionedCommandOptions {
    let (required, optional) = options.iter().cloned().partition(|option| option.required);
    PartitionedCommandOptions { required, optional }
}

pub fn compute_absent_optional_options(
    optional: &[CommandOption],
    present_names: &[impl AsRef<str>],
) -> Vec<CommandOption> {
    let is_present = |option: &CommandOption| present_names.iter().any(|name| *name.as_ref() == *option.name);
    optional.iter().filter(|option| !is_present(option)).cloned().collect()
}
