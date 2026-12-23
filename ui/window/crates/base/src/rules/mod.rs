// SPDX-License-Identifier: AGPL-3.0-or-later

//! What is allowed, and how much of it: rules without state that several areas ask. Words of the wire
//! (`"verified"`, `"voice"`) are the constants in [`crate::constants`].

pub mod account;
pub mod assets;
pub mod birth;
pub mod guild;
pub mod limits;
pub mod roles;
#[cfg(test)]
mod tests;
pub mod threads;
