use std::fmt;

const CODE_LETTERS: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CurrencyCodeProblem {
    NotThreeLetters(String),
}

impl fmt::Display for CurrencyCodeProblem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotThreeLetters(text) => write!(
                formatter,
                "{text:?} is not a three letter ISO 4217 code such as GBP"
            ),
        }
    }
}

impl std::error::Error for CurrencyCodeProblem {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CurrencyCode(String);

impl CurrencyCode {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<&str> for CurrencyCode {
    type Error = CurrencyCodeProblem;

    fn try_from(text: &str) -> Result<Self, Self::Error> {
        let is_code =
            text.len() == CODE_LETTERS && text.bytes().all(|byte| byte.is_ascii_uppercase());
        if is_code {
            Ok(Self(text.to_string()))
        } else {
            Err(CurrencyCodeProblem::NotThreeLetters(text.to_string()))
        }
    }
}

impl fmt::Display for CurrencyCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::{prop_assert, prop_assert_eq, proptest};

    use super::{CurrencyCode, CurrencyCodeProblem};

    #[test]
    fn accepts_iso_codes() {
        for code in ["GBP", "USD", "EUR", "TRY", "BGN"] {
            assert_eq!(CurrencyCode::try_from(code).unwrap().as_str(), code);
        }
    }

    #[test]
    fn refuses_symbols_lowercase_and_padding() {
        for text in ["$", "£", "gbp", " GBP", "GBP ", "GB", "GBPX", ""] {
            assert_eq!(
                CurrencyCode::try_from(text),
                Err(CurrencyCodeProblem::NotThreeLetters(text.to_string()))
            );
        }
    }

    proptest! {
        #[test]
        fn accepts_every_three_uppercase_letters(code in "[A-Z]{3}") {
            let parsed = CurrencyCode::try_from(code.as_str()).unwrap();
            prop_assert_eq!(CurrencyCode::try_from(parsed.to_string().as_str()).unwrap(), parsed);
        }

        #[test]
        fn refuses_anything_else(text in "\\PC{0,6}") {
            let is_code = text.len() == 3 && text.bytes().all(|byte| byte.is_ascii_uppercase());
            prop_assert!(CurrencyCode::try_from(text.as_str()).is_ok() == is_code);
        }
    }
}
