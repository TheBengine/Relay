//! `relay:` links. On Linux the package's desktop file names Relay for them,
//! so there is nothing to register for each user, and removing the package
//! removes it.
pub enum Outcome {
    Ready,
    Removed,
    Preserved,
}

pub enum Operation {
    Register,
    Unregister,
}

pub fn register_current() -> Outcome {
    Outcome::Ready
}

pub fn unregister_current() -> Outcome {
    Outcome::Removed
}

pub fn installation_allowed(personal: bool, _: &relay_protocol::installation::InstallationState) -> bool {
    personal
}

pub fn operation(args: &[String]) -> Result<Option<Operation>, &'static str> {
    Ok(match args.get(1).map(String::as_str) {
        Some("--register-invitation-protocol") => Some(Operation::Register),
        Some("--unregister-invitation-protocol") => Some(Operation::Unregister),
        _ => None,
    })
}
