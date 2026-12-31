use super::super::util::Cents;
use crate::orders::order::Order;
use chrono::Utc;
use std::fmt;

pub struct Invoice {
    pub cents: Cents,
}

impl Invoice {
    pub fn new() -> Self {
        let _ = Utc::now();
        let _ = fmt::Debug;
        Invoice { cents: 0 }
    }

    pub fn order_copy(&self) -> Option<Order> {
        None
    }
}
