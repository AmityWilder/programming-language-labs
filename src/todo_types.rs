#![expect(clippy::disallowed_types, reason = "definition")]

/// Indicates unfinished code.
///
/// This can be useful if you are prototyping and just
/// want a placeholder to let your code pass type analysis.
pub type Todo = !;

/// Indicates unfinished code.
///
/// This can be useful if you are prototyping and just
/// want a placeholder to let your code pass type analysis.
///
/// Similar to [`Todo`], but without panicking.
#[derive(Debug, Clone, Hash)]
#[derive_const(PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Dummy;
