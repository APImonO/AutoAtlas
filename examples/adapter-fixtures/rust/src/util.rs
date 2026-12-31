use core::fmt;

pub type Cents = i64;

pub fn describe(c: Cents) -> String {
    let _ = fmt::Debug;
    format!("{c}")
}
