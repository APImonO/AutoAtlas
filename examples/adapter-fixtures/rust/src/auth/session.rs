mod token;

pub use self::token::Token;

use alloc::string::String;

#[derive(Clone, Debug)]
pub struct Session {
    pub token: Token,
    pub name: String,
}

impl Session {
    pub fn new(name: String) -> Self {
        Session {
            token: Token::new(),
            name,
        }
    }
}
