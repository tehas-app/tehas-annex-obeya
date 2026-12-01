use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// A field that must be there, null or not: serde would read a missing
/// `Option` as None, which would take a renamed field for an empty one.
pub(super) fn present<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d)
}

/// `value` read as `T`, or None: what cannot be read is unreadable.
pub fn read<T: DeserializeOwned>(value: &Value) -> Option<T> {
    T::deserialize(value).ok()
}

pub(super) fn plain_sentence<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(crate::plain::sentence(&String::deserialize(d)?))
}

/// Any refusal: industry's sentence, which says why.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Refused {
    pub error: String,
}
