//! How a field of a record's line is read, for each record that is read into a type (`hook_line`, `proxy_line`,
//! `transcript_line`; backlog 0922): a field that is not there, or is not the shape it should be, is absent, and takes
//! no other with it. Not one of these can fail, so a type whose every field is read by one of them cannot either.
//!
//! What writes these lines may be an earlier release, a later one, somebody's hand, or a tool that promises no form.
//!
//! And `of` and `is_no` and `is_zero`, which the types share.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

/// The line, or the part of one, that `value` is. Anything but an object is one that says nothing: a list would
/// otherwise fill the fields by their place.
pub(crate) fn of<T: Default + DeserializeOwned>(value: Value) -> T {
    if !value.is_object() {
        return T::default();
    }
    serde_json::from_value(value).unwrap_or_default()
}

/// A part of a line that is an object with fields of its own.
pub(crate) fn part<'de, T: Default + DeserializeOwned, D: Deserializer<'de>>(
    field: D,
) -> Result<T, D::Error> {
    Ok(of(Value::deserialize(field)?))
}

pub(crate) fn text<'de, D: Deserializer<'de>>(field: D) -> Result<Option<String>, D::Error> {
    Ok(match Value::deserialize(field)? {
        Value::String(text) => Some(text),
        _ => None,
    })
}

pub(crate) fn yes_or_no<'de, D: Deserializer<'de>>(field: D) -> Result<Option<bool>, D::Error> {
    Ok(Value::deserialize(field)?.as_bool())
}

/// Only an exact yes is one.
pub(crate) fn yes<'de, D: Deserializer<'de>>(field: D) -> Result<bool, D::Error> {
    Ok(yes_or_no(field)? == Some(true))
}

/// A whole number that is not below none.
pub(crate) fn number<'de, D: Deserializer<'de>>(field: D) -> Result<Option<u64>, D::Error> {
    Ok(Value::deserialize(field)?.as_u64())
}

/// A whole number that may be below none, as the protocol's error numbers are.
pub(crate) fn code<'de, D: Deserializer<'de>>(field: D) -> Result<Option<i64>, D::Error> {
    Ok(Value::deserialize(field)?.as_i64())
}

pub(crate) fn count<'de, D: Deserializer<'de>>(field: D) -> Result<Option<usize>, D::Error> {
    Ok(number(field)?.map(|n| usize::try_from(n).unwrap_or(usize::MAX)))
}

/// For a yes that a line leaves off when it is a no.
pub(crate) fn is_no(said: &bool) -> bool {
    !said
}

/// For a count that a line leaves off when it is none.
pub(crate) fn is_zero(count: &usize) -> bool {
    *count == 0
}
