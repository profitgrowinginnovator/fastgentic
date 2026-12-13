//! Bounded reflection filter. Withhold a suffix long enough to recognize a
//! credential even when its literal/JSON-escaped spelling crosses SSE frames.
use fastgentic_provider_contracts::model::ModelError;
use zeroize::Zeroizing;
pub(crate) struct Filter {
    secret: Zeroizing<String>,
    pending: Zeroizing<String>,
    retain: usize,
}
impl Filter {
    pub fn new(secret: &str) -> Self {
        Self {
            secret: Zeroizing::new(secret.into()),
            pending: Zeroizing::new(String::new()),
            retain: secret.len().saturating_mul(6) + 16,
        }
    }
    pub fn push(&mut self, text: &str) -> Result<String, ModelError> {
        if self.secret.is_empty() {
            return Ok(text.into());
        }
        self.pending.push_str(text);
        self.check()?;
        let mut end = self.pending.len().saturating_sub(self.retain);
        while !self.pending.is_char_boundary(end) {
            end -= 1;
        }
        let output = self.pending[..end].to_owned();
        self.pending.drain(..end);
        Ok(output)
    }
    pub fn finish(&mut self) -> Result<String, ModelError> {
        self.check()?;
        Ok(std::mem::take(&mut *self.pending))
    }
    fn check(&self) -> Result<(), ModelError> {
        if self.secret.is_empty() {
            return Ok(());
        }
        let decoded = Zeroizing::new(decode_escapes(&self.pending));
        if self.pending.contains(self.secret.as_str()) || decoded.contains(self.secret.as_str()) {
            Err(ModelError::Unavailable)
        } else {
            Ok(())
        }
    }
}
fn decode_escapes(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(character) = chars.next() {
        if character != '\\' {
            output.push(character);
            continue;
        }
        let Some(next) = chars.next() else {
            output.push('\\');
            break;
        };
        match next {
            '"' | '\\' | '/' => output.push(next),
            'b' => output.push('\u{8}'),
            'f' => output.push('\u{c}'),
            'n' => output.push('\n'),
            'r' => output.push('\r'),
            't' => output.push('\t'),
            'u' => {
                let digits: String = chars.by_ref().take(4).collect();
                let code = u16::from_str_radix(&digits, 16)
                    .ok()
                    .filter(|_| digits.len() == 4);
                let scalar = match code {
                    Some(high @ 0xd800..=0xdbff) => {
                        let low: String = chars.by_ref().take(6).collect();
                        low.strip_prefix("\\u")
                            .and_then(|digits| u16::from_str_radix(digits, 16).ok())
                            .filter(|value| (0xdc00..=0xdfff).contains(value))
                            .map(|low| {
                                0x10000
                                    + ((u32::from(high) - 0xd800) << 10)
                                    + (u32::from(low) - 0xdc00)
                            })
                    }
                    Some(value) => Some(u32::from(value)),
                    None => None,
                };
                match scalar.and_then(char::from_u32) {
                    Some(value) => output.push(value),
                    None => output.push('\u{fffd}'),
                }
            }
            other => {
                output.push('\\');
                output.push(other);
            }
        }
    }
    output
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn secrets_split_at_every_literal_and_unicode_escape_boundary_are_withheld() {
        for encoded in [
            "fixture-credential".to_owned(),
            "fixture-credential"
                .chars()
                .map(|c| format!("\\u{:04x}", u32::from(c)))
                .collect(),
        ] {
            for split in 0..=encoded.len() {
                let mut filter = Filter::new("fixture-credential");
                assert!(
                    filter.push(&encoded[..split]).is_err()
                        || filter.push(&encoded[split..]).is_err()
                );
            }
        }
        for encoded in ["🔑token".to_owned(), "\\ud83d\\udd11token".into()] {
            for split in (0..=encoded.len()).filter(|split| encoded.is_char_boundary(*split)) {
                let mut filter = Filter::new("🔑token");
                assert!(
                    filter.push(&encoded[..split]).is_err()
                        || filter.push(&encoded[split..]).is_err()
                );
            }
        }
    }
    #[test]
    fn bounded_suffix_keeps_safe_text_incremental_and_flushes_on_completion() {
        let mut filter = Filter::new("fixture-credential");
        let text = "safe text ".repeat(1000);
        let first = filter.push(&text).unwrap();
        assert!(!first.is_empty());
        assert!(filter.pending.len() <= filter.retain + 3);
        assert_eq!(first + &filter.finish().unwrap(), text);
        let mut anonymous = Filter::new("");
        assert_eq!(anonymous.push("immediate").unwrap(), "immediate");
    }
}
