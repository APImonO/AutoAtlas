//! Adapter demo crate.
//!
//! A fake comment import: use crate::commented::Out::Nope;

pub mod auth;
pub mod billing;
pub mod orders;
mod util;

use crate::billing::invoice::Invoice;
use crate::{auth::session::Session, util::Cents};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

mod inline_helpers {
    pub fn noop() {}
}

pub fn demo() -> HashMap<String, String> {
    let _fake_comment = "use crate::fake_string::Nope;";
    let _raw_fake = r#"use crate::fake_raw::Nope;"#;
    let _ = Invoice { cents: 0 };
    let _ = inline_helpers::noop;
    let _ = core::mem::size_of::<Cents>();
    let _ = core::mem::size_of::<Session>();
    let _ = core::mem::size_of::<HashMap<String, String>>();
    HashMap::new()
}
