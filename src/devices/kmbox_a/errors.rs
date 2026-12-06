use thiserror::Error;

use crate::errors::InputMiddlewareSendError;

#[derive(Error, Debug)]
#[error(transparent)]
pub struct KMBoxAConnectionError(#[from] pub std::io::Error);

#[derive(Error, Debug)]
#[error(transparent)]
pub struct KMBoxASendError(#[from] pub std::io::Error);

impl From<KMBoxASendError> for InputMiddlewareSendError {
    fn from(e: KMBoxASendError) -> Self {
        InputMiddlewareSendError(e.0)
    }
}

/// Keep the underlying I/O error when there is one, so callers can match on its kind
/// (e.g. `PermissionDenied` when hidraw access is missing on Linux).
pub(crate) fn hid_to_io(e: hidapi::HidError) -> std::io::Error {
    match e {
        hidapi::HidError::IoError { error } => error,
        other => std::io::Error::other(other.to_string()),
    }
}
