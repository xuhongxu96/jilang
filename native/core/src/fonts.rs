//! The fonts of a video: which file draws which character. A family may be
//! split into many files by Unicode range, as Google Fonts serves them.

use std::{cell::RefCell, collections::HashMap};

use anyhow::{Context, Result};
use skia_safe::{
    Data, FontArguments, FontMgr, FontStyle, FourByteTag, Typeface,
    font_arguments::{VariationPosition, variation_position::Coordinate},
    font_style::{Slant, Weight, Width},
    textlayout::{FontCollection, TypefaceFontProvider},
};

struct Face {
    /// Name under which the paragraph shaper finds exactly this file.
    alias: String,
    typeface: Typeface,
    weight: i32,
    italic: bool,
    /// Empty covers everything.
    ranges: Vec<(u32, u32)>,
}

pub struct FontBook {
    families: HashMap<String, Vec<Face>>,
    provider: TypefaceFontProvider,
    system: FontMgr,
    collection: RefCell<Option<FontCollection>>,
    /// Fonts of the system in use, by family, weight and slant.
    installed: RefCell<HashMap<(String, i32, bool), Option<Installed>>>,
}

#[derive(Clone)]
struct Installed {
    alias: String,
    typeface: Typeface,
    weight: i32,
}

/// The families to shape a text with, plus what the files cannot provide.
#[derive(Debug, Clone, PartialEq)]
pub struct Selection {
    pub names: Vec<String>,
    pub fake_bold: bool,
    pub fake_italic: bool,
}

/// One font file, ready to be registered.
#[derive(Clone, PartialEq)]
pub struct FontFile {
    pub family: String,
    pub data: Vec<u8>,
    pub weight: i32,
    pub italic: bool,
    pub ranges: Vec<(u32, u32)>,
}

impl FontBook {
    pub fn new(files: Vec<FontFile>) -> Result<Self> {
        let system = FontMgr::new();
        let mut provider = TypefaceFontProvider::new();
        let mut families: HashMap<String, Vec<Face>> = HashMap::new();
        for file in files {
            let typeface = system
                .new_from_data(Data::new_copy(&file.data), None)
                .with_context(|| format!("cannot read a font file of \"{}\"", file.family))?;
            let faces = families.entry(file.family.clone()).or_default();
            let alias = format!("{}#{}", file.family, faces.len());
            let typeface = at_weight(typeface, file.weight);
            provider.register_typeface(typeface.clone(), Some(alias.as_str()));
            faces.push(Face {
                alias,
                typeface,
                weight: file.weight,
                italic: file.italic,
                ranges: file.ranges,
            });
        }
        Ok(Self { families, provider, system, collection: RefCell::new(None), installed: RefCell::default() })
    }

    /// The font of the system that CSS would pick. Skia takes the one with the
    /// nearest weight instead.
    fn installed(&self, family: &str, weight: i32, italic: bool) -> Option<Installed> {
        let key = (family.to_owned(), weight, italic);
        self.installed
            .borrow_mut()
            .entry(key)
            .or_insert_with(|| {
                let mut styles = self.system.match_family(family);
                let best = (0..styles.count())
                    .map(|i| (i, styles.style(i).0))
                    .filter(|(_, style)| style.width() == Width::NORMAL)
                    .min_by_key(|(_, style)| {
                        let slanted = style.slant() != Slant::Upright;
                        (slanted != italic, weight_distance(weight, *style.weight()))
                    });
                let typeface = match best {
                    Some((i, _)) => styles.new_typeface(i),
                    None => self.system.match_family_style(family, font_style(weight, italic)),
                }?;
                let alias = format!("{family}#{weight}{italic}");
                self.provider.clone().register_typeface(typeface.clone(), Some(alias.as_str()));
                Some(Installed { alias, weight: *typeface.font_style().weight(), typeface })
            })
            .clone()
    }

    pub fn collection(&self) -> FontCollection {
        self.collection
            .borrow_mut()
            .get_or_insert_with(|| {
                let mut collection = FontCollection::new();
                collection.set_asset_font_manager(Some(self.provider.clone().into()));
                collection.set_default_font_manager(self.system.clone(), None);
                collection
            })
            .clone()
    }

    /// The font whose metrics set the line height, whatever the text contains.
    pub fn primary(&self, families: &[String], weight: i32, italic: bool) -> Typeface {
        let covers_space =
            |f: &&Face| f.ranges.is_empty() || f.ranges.iter().any(|(a, b)| (*a..=*b).contains(&0x20));
        for family in families {
            let found = match self.families.get(family) {
                Some(faces) => faces
                    .iter()
                    .filter(covers_space)
                    .min_by_key(|f| (f.italic != italic, weight_distance(weight, f.weight)))
                    .map(|f| f.typeface.clone()),
                None => self.installed(system_name(family), weight, italic).map(|f| f.typeface),
            };
            if let Some(typeface) = found {
                return typeface;
            }
        }
        self.system.match_family_style("Times", font_style(weight, italic)).expect("macOS always has Times")
    }

    pub fn select(&self, families: &[String], weight: i32, italic: bool, text: &str) -> Selection {
        let mut selection = Selection { names: Vec::new(), fake_bold: false, fake_italic: false };
        for (i, family) in families.iter().enumerate() {
            let Some(faces) = self.families.get(family) else {
                if let Some(font) = self.installed(system_name(family), weight, italic) {
                    selection.fake_bold |= i == 0 && weight >= 600 && font.weight < 600;
                    selection.names.push(font.alias);
                }
                continue;
            };
            let slanted = faces.iter().any(|f| f.italic == italic);
            let candidates = || faces.iter().filter(|f| !slanted || f.italic == italic);
            let best =
                candidates().map(|f| f.weight).min_by_key(|w| weight_distance(weight, *w)).unwrap_or(400);
            if i == 0 {
                selection.fake_bold = weight >= 600 && best < 600;
                selection.fake_italic = italic && !slanted;
            }
            let covers = |face: &Face| {
                face.ranges.is_empty()
                    || text.chars().any(|c| face.ranges.iter().any(|(a, b)| (*a..=*b).contains(&(c as u32))))
            };
            // Later files of the same family win, as in a style sheet.
            let mut used: Vec<_> = candidates().filter(|f| f.weight == best && covers(f)).rev().collect();
            // The shaper asks the first file for a whole word. One with plain
            // letters and loose accents would build an "ā" out of two glyphs,
            // although a more special file has it ready-made.
            used.sort_by_key(|f| f.ranges.iter().any(|(a, b)| (*a..=*b).contains(&('a' as u32))));
            selection.names.extend(used.into_iter().map(|f| f.alias.clone()));
        }
        selection
    }
}

fn system_name(family: &str) -> &str {
    match family {
        "sans-serif" => "Helvetica",
        "serif" => "Times",
        "monospace" => "Menlo",
        "system-ui" | "ui-sans-serif" => ".AppleSystemUIFont",
        name => name,
    }
}

/// CSS font matching: 400 and 500 stand in for each other, lighter requests
/// look down first and bolder ones look up first.
fn weight_distance(wanted: i32, available: i32) -> (i32, i32) {
    let distance = (available - wanted).abs();
    let tier = match available.cmp(&wanted) {
        std::cmp::Ordering::Equal => 0,
        _ if (400..=500).contains(&wanted) && available > wanted && available <= 500 => 1,
        std::cmp::Ordering::Less => {
            if wanted <= 500 {
                2
            } else {
                3
            }
        }
        std::cmp::Ordering::Greater => {
            if wanted <= 500 {
                3
            } else {
                2
            }
        }
    };
    (tier, distance)
}

fn at_weight(typeface: Typeface, weight: i32) -> Typeface {
    let axis = FourByteTag::from_chars('w', 'g', 'h', 't');
    let variable =
        typeface.variation_design_parameters().is_some_and(|axes| axes.iter().any(|a| a.tag == axis));
    if !variable {
        return typeface;
    }
    let coordinates = [Coordinate { axis, value: weight as f32 }];
    let arguments =
        FontArguments::new().set_variation_design_position(VariationPosition { coordinates: &coordinates });
    typeface.clone_with_arguments(&arguments).unwrap_or(typeface)
}

pub fn font_style(weight: i32, italic: bool) -> FontStyle {
    FontStyle::new(Weight::from(weight), Width::NORMAL, if italic { Slant::Italic } else { Slant::Upright })
}

/// "U+4e00-4eff, U+0131" as inclusive ranges.
pub fn unicode_ranges(s: &str) -> Vec<(u32, u32)> {
    s.split(',')
        .filter_map(|part| {
            let part = part.trim().trim_start_matches(['U', 'u']).trim_start_matches('+');
            let (a, b) = part.split_once('-').unwrap_or((part, part));
            Some((u32::from_str_radix(a, 16).ok()?, u32::from_str_radix(b, 16).ok()?))
        })
        .collect()
}
