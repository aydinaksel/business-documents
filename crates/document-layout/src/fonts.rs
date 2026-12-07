use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use allsorts::binary::read::ReadScope;
use allsorts::font_data::FontData;
use allsorts::subset::{CmapTarget, SubsetProfile, subset};
use printpdf::{FontId, FontMetrics, ParsedFont, PdfDocument, PdfFont, PdfFontHandle};
use ttf_parser::{Face, GlyphId};

use crate::LayoutProblem;

const REGULAR_FONT: &[u8] = include_bytes!("../fonts/LiberationMono-Regular.ttf");
const BOLD_FONT: &[u8] = include_bytes!("../fonts/LiberationMono-Bold.ttf");
const REGULAR_FONT_NAME: &str = "LiberationMono";
const BOLD_FONT_NAME: &str = "LiberationMono-Bold";
const NOTDEF_GLYPH: u16 = 0;

pub const CHARACTER_ADVANCE_FRACTION: f32 = 0.6;

static GLYPH_COVERAGE: LazyLock<Option<Face<'static>>> =
    LazyLock::new(|| Face::parse(REGULAR_FONT, 0).ok());

#[must_use]
pub fn font_draws(character: char) -> bool {
    GLYPH_COVERAGE.as_ref().is_some_and(|face| {
        face.glyph_index(character)
            .is_some_and(|glyph| glyph.0 != NOTDEF_GLYPH)
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Weight {
    Regular,
    Bold,
}

impl Weight {
    const fn font(self) -> (&'static [u8], &'static str) {
        match self {
            Self::Regular => (REGULAR_FONT, REGULAR_FONT_NAME),
            Self::Bold => (BOLD_FONT, BOLD_FONT_NAME),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Fonts {
    regular: FontId,
    bold: FontId,
}

impl Fonts {
    pub(crate) fn new() -> Self {
        Self {
            regular: FontId::new(),
            bold: FontId::new(),
        }
    }

    fn id(&self, weight: Weight) -> &FontId {
        match weight {
            Weight::Regular => &self.regular,
            Weight::Bold => &self.bold,
        }
    }

    pub(crate) fn handle(&self, weight: Weight) -> PdfFontHandle {
        PdfFontHandle::External(self.id(weight).clone())
    }

    pub(crate) fn embed_subsets(
        &self,
        document: &mut PdfDocument,
        used_characters: &BTreeMap<Weight, BTreeSet<char>>,
    ) -> Result<(), LayoutProblem> {
        for (&weight, characters) in used_characters {
            let (bytes, name) = weight.font();
            let font = subset_font(bytes, name, characters)?;
            document
                .resources
                .fonts
                .map
                .insert(self.id(weight).clone(), PdfFont::new(font));
        }
        Ok(())
    }
}

fn subset_font(
    bytes: &[u8],
    name: &'static str,
    characters: &BTreeSet<char>,
) -> Result<ParsedFont, LayoutProblem> {
    let unreadable = || LayoutProblem::FontUnreadable(name);
    let face = Face::parse(bytes, 0).map_err(|_problem| unreadable())?;
    let original_glyphs: BTreeSet<u16> = characters
        .iter()
        .filter_map(|&character| face.glyph_index(character))
        .map(|glyph| glyph.0)
        .filter(|&glyph| glyph != NOTDEF_GLYPH)
        .collect();
    let kept_glyphs: Vec<u16> = std::iter::once(NOTDEF_GLYPH)
        .chain(original_glyphs)
        .collect();

    let font_data = ReadScope::new(bytes)
        .read::<FontData<'_>>()
        .map_err(|_problem| unreadable())?;
    let provider = font_data
        .table_provider(0)
        .map_err(|_problem| unreadable())?;
    let subset_bytes = subset(
        &provider,
        &kept_glyphs,
        &SubsetProfile::Pdf,
        CmapTarget::Unicode,
    )
    .map_err(|_problem| unreadable())?;

    let subset_glyph_of: BTreeMap<u16, u16> = kept_glyphs
        .iter()
        .enumerate()
        .filter_map(|(position, &original)| Some((original, u16::try_from(position).ok()?)))
        .collect();
    let codepoint_to_glyph = characters
        .iter()
        .filter_map(|&character| {
            let original = face.glyph_index(character)?.0;
            Some((u32::from(character), *subset_glyph_of.get(&original)?))
        })
        .collect();
    let glyph_widths = subset_glyph_of
        .iter()
        .filter_map(|(&original, &subset_glyph)| {
            Some((subset_glyph, face.glyph_hor_advance(GlyphId(original))?))
        })
        .collect();

    Ok(ParsedFont::with_glyph_data(
        subset_bytes,
        0,
        Some(name.to_string()),
        codepoint_to_glyph,
        glyph_widths,
        face.units_per_em(),
        FontMetrics {
            ascent: face.ascender(),
            descent: face.descender(),
        },
    ))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{BOLD_FONT, BOLD_FONT_NAME, font_draws, subset_font};

    #[test]
    fn draws_latin_turkish_and_currency_characters() {
        for character in ['A', 'z', '0', '£', '€', '$', 'ş', 'ğ', 'ı', 'İ', 'Ç', 'ö'] {
            assert!(font_draws(character), "{character}");
        }
    }

    #[test]
    fn does_not_draw_characters_outside_the_font() {
        assert!(!font_draws('漢'));
    }

    #[test]
    fn subsets_keep_only_the_glyphs_used_in_order() {
        let characters: BTreeSet<char> = "TOTAL".chars().collect();
        let font = subset_font(BOLD_FONT, BOLD_FONT_NAME, &characters).unwrap();
        let mut glyphs: Vec<u16> = characters
            .iter()
            .map(|&character| font.lookup_glyph_index(u32::from(character)).unwrap())
            .collect();
        glyphs.sort_unstable();
        assert_eq!(glyphs, [1, 2, 3, 4]);
        assert!(font.original_bytes.len() < BOLD_FONT.len() / 10);
    }
}
