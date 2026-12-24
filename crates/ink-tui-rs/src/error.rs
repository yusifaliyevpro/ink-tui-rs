//! The error type components and apps use.

use std::cell::OnceCell;
use std::fmt;
use std::panic::Location;
use std::rc::Rc;

use crate::runtime::panics::Panic;

/// Any error raised by a component, with the place it came from.
///
/// Every type that implements [`std::error::Error`] converts into it, so components can use `?`.
#[derive(Clone)]
pub struct Error(Rc<Inner>);

struct Inner {
    payload: Payload,
    origin: Option<Origin>,
    /// Only for panics, and only with `RUST_BACKTRACE`.
    backtrace: Option<String>,
    /// The component that failed and those around it, from the inside out.
    components: OnceCell<Vec<&'static str>>,
}

enum Payload {
    Error(std::boxed::Box<dyn std::error::Error>),
    Message(String),
}

/// Where in the source an error was raised.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Origin {
    /// Path of the source file.
    pub file: String,
    /// Line in the file, starting at one.
    pub line: u32,
    /// Column in the line, starting at one.
    pub column: u32,
}

impl From<&Location<'_>> for Origin {
    fn from(location: &Location<'_>) -> Self {
        Self { file: location.file().to_owned(), line: location.line(), column: location.column() }
    }
}

/// The result of an app or component that can fail.
pub type Result<T = (), E = Error> = std::result::Result<T, E>;

impl Error {
    /// An error with just a message.
    #[track_caller]
    pub fn new(message: impl Into<String>) -> Self {
        Self(Rc::new(Inner {
            payload: Payload::Message(message.into()),
            origin: Some(Location::caller().into()),
            backtrace: None,
            components: OnceCell::new(),
        }))
    }

    /// An error for a caught panic.
    pub(crate) fn from_panic(panic: Panic) -> Self {
        let Panic { payload, origin, backtrace } = panic;
        let message = payload
            .downcast_ref::<&str>()
            .map(ToString::to_string)
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "Unknown panic".to_owned());
        Self(Rc::new(Inner {
            payload: Payload::Message(message),
            origin,
            backtrace,
            components: OnceCell::new(),
        }))
    }

    /// Where the error happened, if that is known.
    pub fn origin(&self) -> Option<&Origin> {
        self.0.origin.as_ref()
    }

    /// Names of the component that failed and the ones around it, from the inside out.
    pub fn components(&self) -> &[&'static str] {
        self.0.components.get().map_or(&[], |components| components)
    }

    pub(crate) fn set_components(&self, components: Vec<&'static str>) {
        // The first component to see the error is the one that failed.
        let _ = self.0.components.set(components);
    }

    pub(crate) fn backtrace(&self) -> Option<&str> {
        self.0.backtrace.as_deref()
    }

    /// The original error, if it has type `T`.
    pub fn downcast_ref<T: std::error::Error + 'static>(&self) -> Option<&T> {
        match &self.0.payload {
            Payload::Error(error) => error.downcast_ref(),
            Payload::Message(_) => None,
        }
    }

    /// Whether both are the same occurrence of an error.
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl<E: std::error::Error + 'static> From<E> for Error {
    #[track_caller]
    fn from(error: E) -> Self {
        Self(Rc::new(Inner {
            payload: Payload::Error(std::boxed::Box::new(error)),
            origin: Some(Location::caller().into()),
            backtrace: None,
            components: OnceCell::new(),
        }))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0.payload {
            Payload::Error(error) => error.fmt(f),
            Payload::Message(message) => message.fmt(f),
        }
    }
}

impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)?;
        if let Some(Origin { file, line, column }) = self.origin() {
            write!(f, " ({file}:{line}:{column})")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn question_mark_keeps_the_error_and_its_location() {
        fn fails() -> Result<i32> {
            Ok("nope".parse::<i32>()?)
        }
        let line = line!() - 2;
        let error = fails().unwrap_err();
        assert_eq!(error.to_string(), "invalid digit found in string");
        assert!(error.downcast_ref::<std::num::ParseIntError>().is_some());
        assert_eq!(error.origin().unwrap().line, line);
        assert!(error.origin().unwrap().file.ends_with("error.rs"));
    }
}
