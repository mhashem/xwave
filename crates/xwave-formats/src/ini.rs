//! Block-style INI:
//!
//! ```text
//! Unit Strider        ; a block: kind, then name
//!   Health = 120      ; a property
//!   Weapon            ; a nested block, name optional
//!     Damage = 8
//!   End
//! End
//! ```

use std::{fmt, str::FromStr};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IniError {
    pub line: usize,
    pub message: String,
}

impl IniError {
    fn new(line: usize, message: impl Into<String>) -> Self {
        Self { line, message: message.into() }
    }
}

impl fmt::Display for IniError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for IniError {}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Property {
    key: String,
    value: String,
    line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub kind: String,
    pub name: String,
    pub line: usize,
    pub children: Vec<Block>,
    properties: Vec<Property>,
}

impl Block {
    /// Reads a required property as any type that parses from text.
    pub fn get<T: FromStr>(&self, key: &str) -> Result<T, IniError> {
        let prop =
            self.properties.iter().find(|p| p.key.eq_ignore_ascii_case(key)).ok_or_else(|| {
                IniError::new(self.line, format!("{} '{}' has no '{key}'", self.kind, self.name))
            })?;
        prop.value.parse().map_err(|_| {
            IniError::new(prop.line, format!("bad value '{}' for '{key}'", prop.value))
        })
    }

    pub fn child(&self, kind: &str) -> Option<&Block> {
        self.children.iter().find(|b| b.kind.eq_ignore_ascii_case(kind))
    }
}

pub fn parse(text: &str) -> Result<Vec<Block>, IniError> {
    let mut finished = Vec::new();
    let mut open: Vec<Block> = Vec::new(); // stack: innermost block last
    for (index, raw) in text.lines().enumerate() {
        let line = index + 1;
        let content = raw.split(';').next().unwrap_or("").trim();
        if content.is_empty() {
            continue;
        }
        if content.eq_ignore_ascii_case("end") {
            let block = open.pop().ok_or_else(|| IniError::new(line, "'End' without a block"))?;
            match open.last_mut() {
                Some(parent) => parent.children.push(block),
                None => finished.push(block),
            }
        } else if let Some((key, value)) = content.split_once('=') {
            let block = open
                .last_mut()
                .ok_or_else(|| IniError::new(line, "property outside of a block"))?;
            block.properties.push(Property {
                key: key.trim().into(),
                value: value.trim().into(),
                line,
            });
        } else {
            let (kind, name) = content.split_once(char::is_whitespace).unwrap_or((content, ""));
            open.push(Block {
                kind: kind.into(),
                name: name.trim().into(),
                line,
                children: Vec::new(),
                properties: Vec::new(),
            });
        }
    }
    match open.last() {
        Some(b) => Err(IniError::new(b.line, format!("'{}' is never closed with 'End'", b.kind))),
        None => Ok(finished),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nested_blocks_and_comments() {
        let blocks =
            parse("Unit Foo ; note\n Health = 12\n Weapon\n  Damage = 3\n End\nEnd").unwrap();
        assert_eq!(blocks[0].name, "Foo");
        assert_eq!(blocks[0].get::<i32>("health"), Ok(12));
        assert_eq!(blocks[0].child("Weapon").unwrap().get::<i32>("Damage"), Ok(3));
    }

    #[test]
    fn errors_carry_the_line_number() {
        assert_eq!(parse("\nEnd").unwrap_err().line, 2);
        assert_eq!(parse("A = 1").unwrap_err().line, 1);
        assert_eq!(parse("\n\nUnit Foo").unwrap_err().line, 3);
        let blocks = parse("Unit Foo\n Health = lots\nEnd").unwrap();
        assert_eq!(blocks[0].get::<i32>("Health").unwrap_err().line, 2);
        assert_eq!(blocks[0].get::<i32>("Speed").unwrap_err().line, 1);
    }
}
