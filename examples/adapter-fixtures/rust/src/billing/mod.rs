mod invoice;

pub use self::invoice::Invoice;

use crate::auth::session::Session;
use crate::orders::Order;
use serde::Serialize;
use std::fmt;

pub fn audit(session: &Session, order: &Order) -> String {
    let _ = fmt::Debug;
    format!("{}:{}", session.name, order.id())
}

#[derive(Serialize)]
pub struct Receipt {
    pub total: i64,
}
