//! What a cable physically is, and whose it is (ADR-0015 §4 and §5).

/// The physical cable. The order is the order of the lists.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Category {
    Sdi,
    Hdmi,
    Dvi,
    DisplayPort,
    Fibre,
    Network,
    Audio,
    Speaker,
    Dmx,
    Usb,
    Socapex,
    Power,
    /// A name the table does not know, kept as written.
    Other(Name),
    /// Nothing says what it is.
    #[default]
    Unknown,
}

/// A name as written. Two that differ only in case, accents or dashes are one.
#[derive(Clone, Debug, Default)]
pub struct Name(String);

impl From<String> for Name {
    fn from(s: String) -> Self {
        Self(s)
    }
}

impl From<&str> for Name {
    fn from(s: &str) -> Self {
        Self(s.to_string())
    }
}

impl std::ops::Deref for Name {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}

impl PartialEq for Name {
    fn eq(&self, o: &Self) -> bool {
        fold(self) == fold(o)
    }
}

impl Eq for Name {}

impl PartialOrd for Name {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}

impl Ord for Name {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        fold(self).cmp(&fold(o))
    }
}

/// Names (folded) of each category. A name matches when it is one of these or
/// starts with one followed by a space: "cat6 blinde" is a network cable,
/// "catering" is not.
const NAMES: &[(Category, &[&str])] = &[
    (Category::Sdi, &["sdi", "bnc", "synchro"]),
    (Category::Hdmi, &["hdmi", "hdmi/dvi", "mini hdmi"]),
    (Category::Dvi, &["dvi"]),
    (Category::DisplayPort, &["displayport"]),
    (Category::Fibre, &["fibre", "fiber", "opticalcon"]),
    (
        Category::Network,
        &[
            "cat", "cat5", "cat5e", "cat6", "cat6a", "cat7", "cat 5", "cat 5e", "cat 6", "cat 6a",
            "cat 7", "ethercon", "rj45", "ethernet", "dante",
        ],
    ),
    (Category::Audio, &["xlr", "xlr3", "audio symetrique"]),
    (Category::Speaker, &["speakon", "nl2", "nl4", "nl8"]),
    (Category::Dmx, &["dmx", "dmx512"]),
    (Category::Usb, &["usb"]),
    (Category::Socapex, &["socapex", "soca"]),
    (
        Category::Power,
        &[
            "ug",
            "edison",
            "tl3",
            "tl4",
            "tl5",
            "truecon",
            "true1",
            "powercon",
            "camlock",
            "iec",
            "alimentation",
            "power",
        ],
    ),
];

/// Lower case, accents removed, `-` and `_` as spaces, single spaces.
pub(crate) fn fold(s: &str) -> String {
    let s: String = s
        .to_lowercase()
        .chars()
        // An accent written as a character of its own.
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .map(|c| match c {
            'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' | 'õ' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            '-' | '_' => ' ',
            c => c,
        })
        .collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Category {
    /// The category of a cable type name; `None` when the table has no entry
    /// for it (never a guess).
    pub fn from_name(name: &str) -> Option<Category> {
        let f = fold(name);
        let f = ["bobine ", "cable "]
            .iter()
            .find_map(|p| f.strip_prefix(p))
            .unwrap_or(&f);
        let words = || f.split(' ');
        if let Some(pins) = f.strip_prefix("xlr") {
            if words().any(|w| w.starts_with("dmx")) {
                return Some(Category::Dmx);
            }
            // Four pins and more are DMX, intercom or 12 V: the name alone
            // does not say which.
            let pins = pins.trim_start().split(' ').next().unwrap_or("");
            let mark = pins.trim_start_matches(['4', '5', '6', '7']);
            if pins.len() == mark.len() + 1
                && matches!(mark, "" | "p" | "pin" | "pins" | "pts" | "broches")
            {
                return None;
            }
        }
        NAMES
            .iter()
            .find(|(_, names)| {
                names.iter().any(|n| {
                    f.strip_prefix(n)
                        .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
                })
            })
            .map(|(c, _)| c.clone())
            // "HD-SDI", "12G SDI".
            .or_else(|| words().any(|w| w == "sdi").then_some(Category::Sdi))
    }

    /// The category of a diagram port: its connector, then its signal.
    pub fn from_port(connector: &str, signal: &str) -> Category {
        let sig = fold(signal);
        let by_signal = || Category::from_name(signal);
        match fold(connector).as_str() {
            // One connector, two cables: the signal says which.
            c if c.starts_with("xlr") && (sig == "controle" || sig.starts_with("dmx")) => {
                Category::Dmx
            }
            "usb a" | "usb c" => Category::Usb,
            // A module cage: only a fibre signal says what plugs into it.
            "sfp" if by_signal() == Some(Category::Fibre) => Category::Fibre,
            "" => match (by_signal(), sig.is_empty()) {
                (Some(c), _) => c,
                (None, true) => Category::Unknown,
                (None, false) => Category::Other(signal.trim().into()),
            },
            _ => Category::from_name(connector)
                .unwrap_or_else(|| Category::Other(connector.trim().into())),
        }
    }

    /// Stable key for files and the UI (`other:<name>` for a name kept as is).
    pub fn key(&self) -> String {
        match self {
            Category::Sdi => "sdi",
            Category::Hdmi => "hdmi",
            Category::Dvi => "dvi",
            Category::DisplayPort => "displayport",
            Category::Fibre => "fibre",
            Category::Network => "network",
            Category::Audio => "audio",
            Category::Speaker => "speaker",
            Category::Dmx => "dmx",
            Category::Usb => "usb",
            Category::Socapex => "socapex",
            Category::Power => "power",
            Category::Other(n) => return format!("other:{}", fold(n)),
            Category::Unknown => "unknown",
        }
        .to_string()
    }

    /// Display name: (French, English).
    pub fn names(&self) -> (&str, &str) {
        match self {
            Category::Sdi => ("SDI / BNC", "SDI / BNC"),
            Category::Hdmi => ("HDMI", "HDMI"),
            Category::Dvi => ("DVI", "DVI"),
            Category::DisplayPort => ("DisplayPort", "DisplayPort"),
            Category::Fibre => ("Fibre", "Fibre"),
            Category::Network => ("Réseau (Cat)", "Network (Cat)"),
            Category::Audio => ("Audio XLR", "Audio XLR"),
            Category::Speaker => ("Haut-parleur", "Speaker"),
            Category::Dmx => ("DMX", "DMX"),
            Category::Usb => ("USB", "USB"),
            Category::Socapex => ("Socapex", "Socapex"),
            Category::Power => ("Alimentation", "Power"),
            Category::Other(n) => (n, n),
            Category::Unknown => ("Type inconnu", "Unknown type"),
        }
    }

    /// The seeded department (ADR-0012) this cable usually belongs to. Fibre,
    /// network and USB serve every department, so they have none.
    pub fn usual_department(&self) -> Option<&'static str> {
        match self {
            Category::Sdi | Category::Hdmi | Category::Dvi | Category::DisplayPort => Some("video"),
            Category::Audio | Category::Speaker => Some("audio"),
            Category::Dmx => Some("lighting"),
            Category::Socapex | Category::Power => Some("electrical"),
            _ => None,
        }
    }
}

/// A cable department of the project (`cable_departments`, ADR-0012).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Department {
    pub key: String,
    pub name_fr: String,
    pub name_en: String,
}

/// Usual words for the seeded departments, folded.
const DEPARTMENT_WORDS: &[(&str, &[&str])] = &[
    (
        "electrical",
        &["electricity", "electrique", "elec", "power", "alimentation"],
    ),
    ("audio", &["sound", "son", "sonorisation"]),
    ("lighting", &["light", "lights", "lx", "lumiere"]),
];

/// The project department a free text names: its key or name, else a usual
/// word for a seeded one. The whole text must match ("Audio FOH" does not).
pub fn department_key(text: &str, known: &[Department]) -> Option<String> {
    let t = fold(text);
    if t.is_empty() {
        return None;
    }
    known
        .iter()
        .find(|d| {
            [&d.key, &d.name_fr, &d.name_en]
                .iter()
                .any(|n| fold(n) == t)
        })
        .or_else(|| {
            let (key, _) = DEPARTMENT_WORDS
                .iter()
                .find(|(_, words)| words.contains(&t.as_str()))?;
            known.iter().find(|d| d.key == *key)
        })
        .map(|d| d.key.clone())
}
