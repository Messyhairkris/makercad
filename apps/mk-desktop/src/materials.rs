//! The starter catalogue of material kinds (doc 20 §20.4, §20.10): what a part can be made of,
//! the ones a household and a small shop use first.
//!
//! A kind maps onto a SolidCraft physical material: the ones SolidCraft already has by name
//! (`solidcraft_doc::MATERIALS`, "Oak", "PLA", "Steel", …) are used as they are; the others are
//! made in the design with `material.create`, with the density and colour given here. So a part's
//! mass, and the bill of materials' weights, come from SolidCraft unchanged.
//!
//! Densities are **typical values** for the kind as sold, not a measurement of anyone's board:
//! wood varies with the species, the grade and how dry it is, and a measured value is to win
//! (doc 20 §20.5). Each kind says so in its note.

/// What family a kind belongs to: how the swatch grid groups them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Wood,
    Sheet,
    Plastic,
    Metal,
    Other,
}

impl Family {
    /// The group's heading.
    pub fn words(self) -> &'static str {
        match self {
            Family::Wood => "Wood",
            Family::Sheet => "Sheet goods",
            Family::Plastic => "Plastic and 3D printing",
            Family::Metal => "Metal",
            Family::Other => "Other",
        }
    }
}

/// One kind of material.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kind {
    /// Its name, as the maker says it and as the design keeps it.
    pub name: &'static str,
    pub family: Family,
    /// Typical density (g/cm³).
    pub density: f64,
    /// Its colour (sRGB), for the swatch and the part's look.
    pub color: [u8; 3],
    /// Whether SolidCraft has it built in under this exact name.
    pub built_in: bool,
    /// Other words a person might search for it by.
    pub words: &'static str,
    /// Where the density comes from, and how much to trust it.
    pub note: &'static str,
}

const TYPICAL_WOOD: &str =
    "Typical for the wood as sold; it varies with the species, the grade and how dry it is.";
const TYPICAL: &str = "A typical value for it as sold.";
const SOLIDCRAFT: &str = "SolidCraft's own value for it.";

/// The starter catalogue, in the order the grid shows it.
pub const KINDS: &[Kind] = &[
    Kind {
        name: "Pine",
        family: Family::Wood,
        density: 0.50,
        color: [216, 186, 136],
        built_in: false,
        words: "softwood 2x4 lumber stud spruce fir timber board",
        note: TYPICAL_WOOD,
    },
    Kind {
        name: "Poplar",
        family: Family::Wood,
        density: 0.45,
        color: [214, 204, 160],
        built_in: false,
        words: "hardwood board paint grade",
        note: TYPICAL_WOOD,
    },
    Kind {
        name: "Oak",
        family: Family::Wood,
        density: 0.75,
        color: [190, 146, 92],
        built_in: true,
        words: "hardwood red white oak furniture",
        note: SOLIDCRAFT,
    },
    Kind {
        name: "Walnut",
        family: Family::Wood,
        density: 0.61,
        color: [112, 80, 58],
        built_in: false,
        words: "hardwood dark furniture",
        note: TYPICAL_WOOD,
    },
    Kind {
        name: "Birch plywood",
        family: Family::Sheet,
        density: 0.68,
        color: [224, 198, 152],
        built_in: false,
        words: "ply plywood baltic sheet 3/4 18mm cabinet",
        note: TYPICAL_WOOD,
    },
    Kind {
        name: "MDF",
        family: Family::Sheet,
        density: 0.75,
        color: [178, 142, 102],
        built_in: false,
        words: "fibreboard fiberboard sheet medium density",
        note: TYPICAL,
    },
    Kind {
        name: "Cardboard",
        family: Family::Sheet,
        density: 0.15,
        color: [196, 164, 122],
        built_in: false,
        words: "corrugated box card paperboard packaging",
        note: "Corrugated board counted as a solid of its whole thickness; flutes vary.",
    },
    Kind {
        name: "Acrylic",
        family: Family::Plastic,
        density: 1.18,
        color: [206, 226, 236],
        built_in: false,
        words: "perspex plexiglass pmma laser clear sheet",
        note: TYPICAL,
    },
    Kind {
        name: "PLA",
        family: Family::Plastic,
        density: 1.24,
        color: [110, 160, 222],
        built_in: true,
        words: "3d print filament printing",
        note: SOLIDCRAFT,
    },
    Kind {
        name: "PETG",
        family: Family::Plastic,
        density: 1.27,
        color: [150, 200, 190],
        built_in: false,
        words: "3d print filament printing tough",
        note: TYPICAL,
    },
    Kind {
        name: "ABS Plastic",
        family: Family::Plastic,
        density: 1.06,
        color: [222, 222, 216],
        built_in: true,
        words: "abs 3d print filament lego",
        note: SOLIDCRAFT,
    },
    Kind {
        name: "Nylon",
        family: Family::Plastic,
        density: 1.14,
        color: [236, 230, 214],
        built_in: true,
        words: "polyamide 3d print",
        note: SOLIDCRAFT,
    },
    Kind {
        name: "Aluminum",
        family: Family::Metal,
        density: 2.70,
        color: [204, 208, 214],
        built_in: true,
        words: "aluminium alloy extrusion sheet bar",
        note: SOLIDCRAFT,
    },
    Kind {
        name: "Steel",
        family: Family::Metal,
        density: 7.85,
        color: [158, 164, 172],
        built_in: true,
        words: "mild steel iron sheet bar tube",
        note: SOLIDCRAFT,
    },
    Kind {
        name: "Brass",
        family: Family::Metal,
        density: 8.50,
        color: [208, 172, 88],
        built_in: true,
        words: "metal gold yellow",
        note: SOLIDCRAFT,
    },
    Kind {
        name: "Glass",
        family: Family::Other,
        density: 2.50,
        color: [170, 208, 218],
        built_in: true,
        words: "window pane",
        note: SOLIDCRAFT,
    },
];

/// The kind called `name` (case does not matter).
pub fn kind(name: &str) -> Option<&'static Kind> {
    KINDS
        .iter()
        .find(|k| k.name.eq_ignore_ascii_case(name.trim()))
}

/// The kind a part starts on when nothing was chosen (doc 19 S10.4): birch plywood, the sheet
/// most small projects are cut from.
pub fn default_kind() -> &'static Kind {
    kind("Birch plywood").unwrap_or(&KINDS[0])
}

/// The kinds a search finds: every word typed must start a word of the kind's name or its other
/// words. Nothing typed finds them all.
pub fn search(text: &str) -> Vec<&'static Kind> {
    let wanted: Vec<String> = text.split_whitespace().map(str::to_lowercase).collect();
    KINDS
        .iter()
        .filter(|k| {
            let hay = format!("{} {}", k.name, k.words).to_lowercase();
            wanted
                .iter()
                .all(|w| hay.split_whitespace().any(|h| h.starts_with(w.as_str())))
        })
        .collect()
}

/// The kind a quick-add line's material word most likely is ("pine", "ply"): the first kind a
/// search for it finds, or None when nothing was said or nothing matches. A guess the maker can
/// change, never a fact.
pub fn guess(material: &str) -> Option<&'static Kind> {
    if material.trim().is_empty() {
        return None;
    }
    search(material).into_iter().next()
}

/// A part's weight in kilograms, from its volume (mm³) and a density (g/cm³).
pub fn weight_kg(volume_mm3: f64, density: f64) -> f64 {
    volume_mm3 / 1000.0 * density / 1000.0
}

/// A weight as a person reads it: grams under a kilogram, else kilograms to one place.
pub fn say_weight(kg: f64) -> String {
    if kg < 1.0 {
        format!("{:.0} g", kg * 1000.0)
    } else {
        format!("{kg:.1} kg")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every kind SolidCraft has built in is used under SolidCraft's own name and density, so a
    /// part's mass is the same here as in SolidCraft.
    #[test]
    fn built_in_kinds_are_solidcrafts_own() {
        for k in KINDS.iter().filter(|k| k.built_in) {
            let d = solidcraft_doc::material_density(k.name)
                .unwrap_or_else(|| panic!("{} is not built into SolidCraft", k.name));
            assert!(
                (d - k.density).abs() < 1e-9,
                "{}: {d} vs {}",
                k.name,
                k.density
            );
        }
        for k in KINDS.iter().filter(|k| !k.built_in) {
            assert!(
                solidcraft_doc::material_density(k.name).is_none(),
                "{} clashes with a built-in name",
                k.name
            );
            assert!(solidcraft_doc::valid_density(k.density), "{}", k.name);
        }
    }

    #[test]
    fn a_search_finds_a_kind_by_the_words_people_use() {
        let names = |t: &str| search(t).iter().map(|k| k.name).collect::<Vec<_>>();
        assert_eq!(names("ply"), ["Birch plywood"]);
        assert_eq!(names("2x4"), ["Pine"]);
        assert!(names("filament").contains(&"PETG"));
        assert_eq!(search("").len(), KINDS.len());
        assert!(names("unobtainium").is_empty());
    }

    #[test]
    fn a_quick_add_word_is_guessed_as_a_kind_only_when_it_names_one() {
        let named = |w: &str| guess(w).map(|k| k.name);
        assert_eq!(named("pine"), Some("Pine"));
        assert_eq!(named("ply"), Some("Birch plywood"));
        assert_eq!(named("mdf"), Some("MDF"));
        assert_eq!(named(""), None);
        assert_eq!(named("cordura"), None);
    }

    /// A 300 x 200 x 18 mm board of birch ply weighs about 0.73 kg.
    #[test]
    fn weight_is_volume_times_density() {
        let kg = weight_kg(300.0 * 200.0 * 18.0, 0.68);
        assert!((kg - 0.734_4).abs() < 1e-9, "{kg}");
        assert_eq!(say_weight(kg), "734 g");
        assert_eq!(say_weight(14.04), "14.0 kg");
    }
}
