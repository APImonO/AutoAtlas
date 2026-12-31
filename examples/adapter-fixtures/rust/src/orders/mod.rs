mod order;

pub use self::order::Order;

use crate::billing::invoice::Invoice;
use crate::util::*;
use alloc::vec::Vec;

pub fn total(invoice: &Invoice) -> i64 {
    invoice.cents
}

pub fn history() -> Vec<i64> {
    Vec::new()
}
