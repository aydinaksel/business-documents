use std::fmt;

use crate::fonts::font_draws;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextProblem {
    Empty,
    TooLong { characters: usize, maximum: usize },
    TooManyLines { lines: usize, maximum: usize },
    ControlCharacter(char),
    UndrawableCharacter(char),
}

impl fmt::Display for TextProblem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(formatter, "is empty"),
            Self::TooLong {
                characters,
                maximum,
            } => write!(
                formatter,
                "has {characters} characters, more than the {maximum} that fit"
            ),
            Self::TooManyLines { lines, maximum } => write!(
                formatter,
                "wraps to {lines} lines, more than the {maximum} that fit"
            ),
            Self::ControlCharacter(character) => {
                write!(formatter, "contains the control character {character:?}")
            }
            Self::UndrawableCharacter(character) => {
                write!(
                    formatter,
                    "contains {character:?}, which the font cannot draw"
                )
            }
        }
    }
}

impl std::error::Error for TextProblem {}

fn refuse_undrawable(text: &str) -> Result<(), TextProblem> {
    for character in text.chars() {
        if character.is_control() {
            return Err(TextProblem::ControlCharacter(character));
        }
        if !character.is_whitespace() && !font_draws(character) {
            return Err(TextProblem::UndrawableCharacter(character));
        }
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineText<const MAXIMUM_CHARACTERS: usize>(String);

impl<const MAXIMUM_CHARACTERS: usize> LineText<MAXIMUM_CHARACTERS> {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<const MAXIMUM_CHARACTERS: usize> TryFrom<&str> for LineText<MAXIMUM_CHARACTERS> {
    type Error = TextProblem;

    fn try_from(text: &str) -> Result<Self, Self::Error> {
        fit_line(text, MAXIMUM_CHARACTERS).map(Self)
    }
}

fn fit_line(text: &str, maximum_characters: usize) -> Result<String, TextProblem> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(TextProblem::Empty);
    }
    refuse_undrawable(trimmed)?;
    let characters = trimmed.chars().count();
    if characters > maximum_characters {
        return Err(TextProblem::TooLong {
            characters,
            maximum: maximum_characters,
        });
    }
    Ok(trimmed.to_string())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FittedLine(String);

impl FittedLine {
    pub fn fit(text: &str, maximum_characters: usize) -> Result<Self, TextProblem> {
        fit_line(text, maximum_characters).map(Self)
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FittedParagraph {
    lines: Vec<String>,
}

impl FittedParagraph {
    pub fn wrap(
        text: &str,
        line_characters: usize,
        maximum_lines: usize,
    ) -> Result<Self, TextProblem> {
        wrap_text(text, line_characters, maximum_lines).map(|lines| Self { lines })
    }

    pub fn wrap_whole_words(
        text: &str,
        line_characters: usize,
        maximum_lines: usize,
    ) -> Result<Self, TextProblem> {
        let longest_word_characters = text
            .split_whitespace()
            .map(|word| word.chars().count())
            .max()
            .unwrap_or(0);
        if longest_word_characters > line_characters {
            return Err(TextProblem::TooLong {
                characters: longest_word_characters,
                maximum: line_characters,
            });
        }
        Self::wrap(text, line_characters, maximum_lines)
    }

    #[must_use]
    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    #[must_use]
    pub fn line_count(&self) -> usize {
        self.lines.len()
    }
}

impl<const MAXIMUM_CHARACTERS: usize> TryFrom<String> for LineText<MAXIMUM_CHARACTERS> {
    type Error = TextProblem;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::try_from(text.as_str())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WrappedText<const LINE_CHARACTERS: usize, const MAXIMUM_LINES: usize> {
    lines: Vec<String>,
}

impl<const LINE_CHARACTERS: usize, const MAXIMUM_LINES: usize>
    WrappedText<LINE_CHARACTERS, MAXIMUM_LINES>
{
    #[must_use]
    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    #[must_use]
    pub fn line_count(&self) -> usize {
        self.lines.len()
    }
}

impl<const LINE_CHARACTERS: usize, const MAXIMUM_LINES: usize> TryFrom<&str>
    for WrappedText<LINE_CHARACTERS, MAXIMUM_LINES>
{
    type Error = TextProblem;

    fn try_from(text: &str) -> Result<Self, Self::Error> {
        wrap_text(text, LINE_CHARACTERS, MAXIMUM_LINES).map(|lines| Self { lines })
    }
}

fn wrap_text(
    text: &str,
    line_characters: usize,
    maximum_lines: usize,
) -> Result<Vec<String>, TextProblem> {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines = Vec::new();
    for paragraph in normalized.trim().split('\n') {
        refuse_undrawable(paragraph)?;
        lines.extend(wrap_paragraph(paragraph, line_characters));
    }
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    if lines.is_empty() {
        return Err(TextProblem::Empty);
    }
    if lines.len() > maximum_lines {
        return Err(TextProblem::TooManyLines {
            lines: lines.len(),
            maximum: maximum_lines,
        });
    }
    Ok(lines)
}

impl<const LINE_CHARACTERS: usize, const MAXIMUM_LINES: usize> TryFrom<String>
    for WrappedText<LINE_CHARACTERS, MAXIMUM_LINES>
{
    type Error = TextProblem;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::try_from(text.as_str())
    }
}

fn wrap_paragraph(paragraph: &str, line_characters: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current_line = String::new();
    let mut current_characters: usize = 0;

    let pieces = paragraph
        .split_whitespace()
        .flat_map(|word| split_long_word(word, line_characters));
    for piece in pieces {
        let piece_characters = piece.chars().count();
        let joined_characters = current_characters
            .saturating_add(1)
            .saturating_add(piece_characters);
        if current_line.is_empty() {
            current_line = piece;
            current_characters = piece_characters;
        } else if joined_characters <= line_characters {
            current_line.push(' ');
            current_line.push_str(&piece);
            current_characters = joined_characters;
        } else {
            lines.push(std::mem::replace(&mut current_line, piece));
            current_characters = piece_characters;
        }
    }
    lines.push(current_line);
    lines
}

fn split_long_word(word: &str, line_characters: usize) -> Vec<String> {
    let characters: Vec<char> = word.chars().collect();
    characters
        .chunks(line_characters.max(1))
        .map(|chunk| chunk.iter().collect())
        .collect()
}

#[cfg(test)]
mod tests {
    use proptest::prelude::{prop_assert, prop_assert_eq, proptest};

    use super::{FittedParagraph, LineText, TextProblem, WrappedText};

    #[test]
    fn line_text_trims_and_accepts_text_that_fits() {
        let text = LineText::<5>::try_from("  ABCDE ").unwrap();
        assert_eq!(text.as_str(), "ABCDE");
    }

    #[test]
    fn line_text_refuses_text_that_does_not_fit() {
        assert_eq!(
            LineText::<4>::try_from("ABCDE"),
            Err(TextProblem::TooLong {
                characters: 5,
                maximum: 4
            })
        );
    }

    #[test]
    fn line_text_counts_characters_not_bytes() {
        assert_eq!(LineText::<5>::try_from("ŞİŞLİ").unwrap().as_str(), "ŞİŞLİ");
    }

    #[test]
    fn line_text_refuses_blank_and_control_characters() {
        assert_eq!(LineText::<5>::try_from("   "), Err(TextProblem::Empty));
        assert_eq!(
            LineText::<5>::try_from("A\nB"),
            Err(TextProblem::ControlCharacter('\n'))
        );
    }

    #[test]
    fn wrapped_text_breaks_on_words_and_explicit_lines() {
        let text = WrappedText::<10, 5>::try_from("ONE TWO THREE\r\nFOUR").unwrap();
        assert_eq!(text.lines(), ["ONE TWO", "THREE", "FOUR"]);
    }

    #[test]
    fn wrapped_text_splits_words_longer_than_a_line() {
        let text = WrappedText::<4, 5>::try_from("ABCDEFGHIJ").unwrap();
        assert_eq!(text.lines(), ["ABCD", "EFGH", "IJ"]);
    }

    #[test]
    fn whole_words_wrap_at_spaces_and_are_never_split() {
        let several = FittedParagraph::wrap_whole_words("47396; 48012; 48013;", 14, 3).unwrap();
        assert_eq!(several.lines(), ["47396; 48012;", "48013;"]);
        assert_eq!(
            FittedParagraph::wrap_whole_words("NO ABB2026000000006", 14, 3),
            Err(TextProblem::TooLong {
                characters: 16,
                maximum: 14
            })
        );
    }

    #[test]
    fn wrapped_text_keeps_blank_lines_between_paragraphs() {
        let text = WrappedText::<10, 5>::try_from("ONE\n\nTWO\n\n").unwrap();
        assert_eq!(text.lines(), ["ONE", "", "TWO"]);
    }

    proptest! {
        #[test]
        fn line_text_accepts_drawable_text_that_fits(text in "[A-Z0-9][A-Z0-9 .,-]{0,18}[A-Z0-9]") {
            let parsed = LineText::<20>::try_from(text.as_str()).unwrap();
            prop_assert_eq!(parsed.as_str(), text.as_str());
        }

        #[test]
        fn line_text_refuses_text_longer_than_its_maximum(text in "[A-Z0-9]{21,40}") {
            prop_assert!(
                matches!(
                    LineText::<20>::try_from(text.as_str()),
                    Err(TextProblem::TooLong { maximum: 20, .. })
                ),
                "expected TooLong"
            );
        }

        #[test]
        fn line_text_survives_being_parsed_again(text in "[A-Za-z0-9 £€ŞşĞğİı]{1,20}") {
            if let Ok(parsed) = LineText::<20>::try_from(text.as_str()) {
                let reparsed = LineText::<20>::try_from(parsed.as_str()).unwrap();
                prop_assert_eq!(reparsed, parsed);
            }
        }

        #[test]
        fn wrapped_lines_fit_and_keep_every_character(text in "[A-Z]{1,30}( [A-Z]{1,30}){0,20}") {
            let wrapped = WrappedText::<12, 200>::try_from(text.as_str()).unwrap();
            for line in wrapped.lines() {
                prop_assert!(line.chars().count() <= 12, "{line}");
            }
            let original: String = text.split_whitespace().collect();
            let rejoined: String = wrapped.lines().concat().split_whitespace().collect();
            prop_assert_eq!(rejoined, original);
        }
    }

    #[test]
    fn wrapped_text_refuses_more_lines_than_fit() {
        assert_eq!(
            WrappedText::<3, 2>::try_from("ONE TWO SIX"),
            Err(TextProblem::TooManyLines {
                lines: 3,
                maximum: 2
            })
        );
    }
}
