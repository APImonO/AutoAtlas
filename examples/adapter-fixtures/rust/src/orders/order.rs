use super::*;
use crate::billing::Invoice;
use serde_json::Value;

#[derive(Clone)]
pub struct Order {
    id: String,
}

impl Order {
    pub fn id(&self) -> &str {
        let _v: Option<Value> = None;
        &self.id
    }
}
