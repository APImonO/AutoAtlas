use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct Token {
    raw: Arc<str>,
}

impl Token {
    pub fn new() -> Self {
        Token {
            raw: Arc::from("demo"),
        }
    }
}
