// STUB until the real one lands from the connection thread.
use base::Str;
use serde::{de::DeserializeOwned, Serialize};

#[derive(Clone, Debug, Default)]
pub struct RelayError {
    pub code: Str,
    pub message: Str,
}
/// `relay.invoke` of the present window.
pub async fn invoke<T: DeserializeOwned>(_method: &str, _params: &(impl Serialize + ?Sized)) -> Result<T, RelayError> {
    Err(RelayError::default())
}
