//! What a product is, from the words of its name (French and English).
//!
//! Rental names read "what it is / brand and model", so only the part before the slash is
//! searched, and what comes after "pour" or "avec" says what it is for, not what it is.

use crate::figures::{diagonal_inches, feet_size};
use cablepath_pullsheet::normalize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Department {
    Video,
    Audio,
    Lighting,
    Electrical,
    Other,
}

impl Department {
    pub fn key(self) -> &'static str {
        match self {
            Department::Video => "video",
            Department::Audio => "audio",
            Department::Lighting => "lighting",
            Department::Electrical => "electrical",
            Department::Other => "other",
        }
    }

    /// The name given to a gear group (French, like the rest of the project data).
    pub fn label(self) -> &'static str {
        match self {
            Department::Video => "Vidéo",
            Department::Audio => "Audio",
            Department::Lighting => "Éclairage",
            Department::Electrical => "Électricité",
            Department::Other => "Autre",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Projector,
    ProjectorLens,
    ProjectionScreen,
    LedTile,
    LedProcessor,
    Display,
    Camera,
    Switcher,
    Converter,
    Matrix,
    MediaServer,
    Recorder,
    Computer,
    AudioConsole,
    StageBox,
    Speaker,
    Amplifier,
    Microphone,
    Intercom,
    AudioDevice,
    /// Video equipment with no kind of its own (camera controller).
    VideoDevice,
    LightingConsole,
    Fixture,
    Dimmer,
    PowerDistro,
    NetworkSwitch,
    Rigging,
    Cable,
    Accessory,
    /// Labour, transport, rental of a room service: nothing to place.
    Service,
    Unknown,
}

impl Kind {
    pub fn key(self) -> &'static str {
        use Kind::*;
        match self {
            Projector => "projector",
            ProjectorLens => "projector_lens",
            ProjectionScreen => "projection_screen",
            LedTile => "led_tile",
            LedProcessor => "led_processor",
            Display => "display",
            Camera => "camera",
            Switcher => "switcher",
            Converter => "converter",
            Matrix => "matrix",
            MediaServer => "media_server",
            Recorder => "recorder",
            Computer => "computer",
            AudioConsole => "audio_console",
            StageBox => "stage_box",
            Speaker => "speaker",
            Amplifier => "amplifier",
            Microphone => "microphone",
            Intercom => "intercom",
            AudioDevice => "audio_device",
            VideoDevice => "video_device",
            LightingConsole => "lighting_console",
            Fixture => "fixture",
            Dimmer => "dimmer",
            PowerDistro => "power_distro",
            NetworkSwitch => "network_switch",
            Rigging => "rigging",
            Cable => "cable",
            Accessory => "accessory",
            Service => "service",
            Unknown => "unknown",
        }
    }

    /// Equipment that belongs on the diagram. The rest is listed for the operator to add.
    pub fn is_device(self) -> bool {
        !matches!(
            self,
            Kind::ProjectorLens
                | Kind::Rigging
                | Kind::Cable
                | Kind::Accessory
                | Kind::Service
                | Kind::Unknown
        )
    }

    /// `None` when the kind belongs to no department by itself.
    pub(crate) fn department(self) -> Option<Department> {
        use Kind::*;
        Some(match self {
            Projector | ProjectorLens | ProjectionScreen | LedTile | LedProcessor | Display
            | Camera | Switcher | Converter | Matrix | MediaServer | Recorder | VideoDevice => {
                Department::Video
            }
            AudioConsole | StageBox | Speaker | Amplifier | Microphone | Intercom | AudioDevice => {
                Department::Audio
            }
            LightingConsole | Fixture | Dimmer => Department::Lighting,
            PowerDistro => Department::Electrical,
            Computer | NetworkSwitch | Rigging | Cable | Accessory | Service | Unknown => {
                return None;
            }
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Identity {
    pub kind: Kind,
    pub department: Department,
    /// False when the name alone does not settle it: the operator should look.
    pub sure: bool,
}

/// The department a section heading or category names.
pub fn department_of(text: &str) -> Option<Department> {
    let t = normalize(text);
    if t.len() > 40 {
        return None;
    }
    let mut words = t
        .split(' ')
        .filter(|w| w.chars().any(|c| c.is_ascii_alphabetic()));
    let first = words.next()?;
    // "ÉCLAIRAGE", "Section vidéo", not "Lumière de table 12 V".
    let first = if matches!(
        first,
        "section" | "departement" | "equipement" | "equipements"
    ) {
        words.next()?
    } else {
        first
    };
    if words.count() > 1 {
        return None;
    }
    Some(match first {
        "video" | "projection" | "led" => Department::Video,
        "audio" | "son" | "sonorisation" | "sound" => Department::Audio,
        "eclairage" | "lighting" | "lumiere" | "lumieres" | "lights" => Department::Lighting,
        "electricite" | "electrique" | "electrical" | "power" => Department::Electrical,
        "divers" | "autre" | "autres" | "other" | "misc" | "accessoires" => Department::Other,
        _ => return None,
    })
}

/// The first word of the head says a service, whatever follows.
const SERVICE: &[&str] = &[
    "pcm",
    "forfait",
    "livraison",
    "frais",
    "coordination",
    "heure",
    "licence",
    "license",
    "assistant",
    "chef",
    "directeur",
    "direction",
    "technicien",
    "technician",
    "transport",
    "hotel",
    "installation",
    "labour",
    "labor",
    "assurance",
    "insurance",
    "conception",
    "narration",
    "administrateur",
    "motion",
    "charge",
    "service",
    "logiciel",
    "software",
    "generic",
    "credit",
    "plan",
    "delivery",
    "crew",
    "operateur",
    "operator",
];
const ACCESSORY: &[&str] = &[
    "adapteur",
    "adaptateur",
    "adapter",
    "rallonge",
    "trepied",
    "tripod",
    "support",
    "stand",
    "plaque",
    "jupe",
    "toile",
    "cadre",
    "housse",
    "braquette",
    "bracket",
    "pince",
    "chariot",
    "cart",
    "lutrin",
    "lectern",
    "nappe",
    "rideau",
    "drape",
    "tulle",
    "tapis",
    "tape",
    "souris",
    "mouse",
    "base",
    "banc",
    "tete",
    "pied",
    "cle",
    "pile",
    "battery",
    "oeilleton",
    "alimentation",
    "table",
    "frise",
    "poteau",
    "drapeau",
    "escalier",
    "scene",
    "patte",
    "petit",
    "ecouteur",
    "headphone",
    "case",
    "etui",
    "benjamin",
    "barre",
    "rehausseur",
    "imprimante",
    "chronometre",
    "tarp",
    "escabeau",
    "quincaillerie",
    "powerbar",
    "pear",
];
const RIGGING: &[&str] = &[
    "palan",
    "moteur",
    "hoist",
    "pont",
    "truss",
    "cube",
    "manille",
    "shackle",
    "cheese",
    "pipe",
    "clamp",
    "sling",
    "round",
    "oval",
    "strap",
    "straprachet",
    "steel",
    "gripple",
    "bumper",
    "xbar",
    "echelle",
    "grappin",
    "section",
    "bluewater",
    "steelflex",
    "spigot",
    "turnbuckle",
];
const CABLE: &[&str] = &[
    "cable",
    "fil",
    "bobine",
    "multipaire",
    "multi",
    "socapex",
    "pieuvre",
    "camlock",
    "twoffer",
    "snake",
    "speakon",
    "extension",
    "tl3",
    "tl4",
    "ug",
];

/// Connector names: a cable when nothing else in the name says what it is.
const CONNECTOR: &[&str] = &[
    "cat5",
    "cat6",
    "displayport",
    "hdmi",
    "sdi",
    "ethercon",
    "dvi",
    "xlr",
    "usb",
    "dmx",
];

/// All the words of one entry in the head, first entry wins. Words are singular.
const WORDS: &[(&[&str], Kind)] = &[
    (&["processeur", "led"], Kind::LedProcessor),
    (&["processor", "led"], Kind::LedProcessor),
    (&["processeur", "mur"], Kind::LedProcessor),
    (&["tuile", "led"], Kind::LedTile),
    (&["tuile", "del"], Kind::LedTile),
    (&["tile", "led"], Kind::LedTile),
    (&["panel", "led"], Kind::LedTile),
    (&["mur", "led"], Kind::LedTile),
    (&["wall", "led"], Kind::LedTile),
    (&["console", "eclairage"], Kind::LightingConsole),
    (&["console", "lumiere"], Kind::LightingConsole),
    (&["console", "lighting"], Kind::LightingConsole),
    (&["gradateur"], Kind::Dimmer),
    (&["dimmer"], Kind::Dimmer),
    (&["boitier", "scene"], Kind::StageBox),
    (&["boite", "scene"], Kind::StageBox),
    (&["boite", "connexion"], Kind::StageBox),
    (&["stage", "box"], Kind::StageBox),
    (&["stagebox"], Kind::StageBox),
    (&["console", "audio"], Kind::AudioConsole),
    (&["console", "son"], Kind::AudioConsole),
    (&["console", "numerique"], Kind::AudioConsole),
    (&["console", "mixing"], Kind::AudioConsole),
    (&["mixer", "video"], Kind::Switcher),
    (&["mixer"], Kind::AudioConsole),
    (&["melangeur", "audio"], Kind::AudioConsole),
    (&["melangeur"], Kind::Switcher),
    (&["switcher"], Kind::Switcher),
    (&["serveur", "aiguillage"], Kind::Switcher),
    (&["aiguilleur"], Kind::Switcher),
    (&["regie", "video"], Kind::Switcher),
    (&["pupitre", "aiguillage"], Kind::Switcher),
    (&["console", "aiguillage"], Kind::Switcher),
    (&["commutateur", "video"], Kind::Switcher),
    (&["amplificateur", "video"], Kind::Converter),
    (&["convertisseur"], Kind::Converter),
    (&["converter"], Kind::Converter),
    (&["scaler"], Kind::Converter),
    (&["bidirectionnal"], Kind::Converter),
    (&["bidirectionnel"], Kind::Converter),
    (&["generateur", "synchronisation"], Kind::Converter),
    (&["interface", "capture"], Kind::Converter),
    (&["carte", "acquisition", "video"], Kind::Converter),
    (&["multiplicateur", "signal"], Kind::Converter),
    (&["amplifier", "distribution"], Kind::Converter),
    (&["distributeur", "sdi"], Kind::Converter),
    (&["distributeur", "hdmi"], Kind::Converter),
    (&["distributeur", "video"], Kind::Converter),
    (&["matrice"], Kind::Matrix),
    (&["matrix"], Kind::Matrix),
    (&["videohub"], Kind::Matrix),
    (&["serveur"], Kind::MediaServer),
    (&["server"], Kind::MediaServer),
    (&["enregistreur", "cd"], Kind::AudioDevice),
    (&["lecteur", "cd"], Kind::AudioDevice),
    (&["enregistreur", "audio"], Kind::AudioDevice),
    (&["enregistreur"], Kind::Recorder),
    (&["recorder"], Kind::Recorder),
    (&["lecteur", "media"], Kind::Recorder),
    (&["lecteur", "video"], Kind::Recorder),
    (&["intercommunication"], Kind::Intercom),
    (&["intercom"], Kind::Intercom),
    (&["beltpack"], Kind::Intercom),
    (&["boitier", "ceinture"], Kind::Intercom),
    (&["interface", "audio"], Kind::AudioDevice),
    (&["interface", "telephonique"], Kind::AudioDevice),
    (&["egalisateur"], Kind::AudioDevice),
    (&["boite", "directe"], Kind::AudioDevice),
    (&["direct", "box"], Kind::AudioDevice),
    (&["interface", "dante"], Kind::AudioDevice),
    (&["processeur", "audio"], Kind::AudioDevice),
    (&["distribution", "antenne"], Kind::AudioDevice),
    (&["distributeur", "antenne"], Kind::AudioDevice),
    (&["distribution", "mediatique"], Kind::AudioDevice),
    (&["amplificateur"], Kind::Amplifier),
    (&["amplifier"], Kind::Amplifier),
    (&["microphone"], Kind::Microphone),
    (&["micro"], Kind::Microphone),
    (&["mic"], Kind::Microphone),
    (&["lavalier"], Kind::Microphone),
    (&["unite", "emettrice"], Kind::Microphone),
    (&["haut", "parleur"], Kind::Speaker),
    (&["haut", "paleur"], Kind::Speaker),
    (&["enceinte"], Kind::Speaker),
    (&["speaker"], Kind::Speaker),
    (&["loudspeaker"], Kind::Speaker),
    (&["subwoofer"], Kind::Speaker),
    (&["sub"], Kind::Speaker),
    (&["sonorisation"], Kind::Speaker),
    (&["moniteur", "scene"], Kind::Speaker),
    (&["moniteur", "audio"], Kind::Speaker),
    (&["monitor", "stage"], Kind::Speaker),
    (&["moniteur", "personnel"], Kind::AudioDevice),
    (&["moniteur", "ear"], Kind::AudioDevice),
    (&["controleur", "camera"], Kind::VideoDevice),
    (&["camera"], Kind::Camera),
    (&["camescope"], Kind::Camera),
    (&["camcorder"], Kind::Camera),
    (&["webcam"], Kind::Camera),
    (&["ecran", "led"], Kind::LedTile),
    (&["ecran", "del"], Kind::LedTile),
    (&["screen", "led"], Kind::LedTile),
    (&["ecran", "lcd"], Kind::Display),
    (&["ecran", "tactile"], Kind::Display),
    (&["ecran", "plat"], Kind::Display),
    (&["ecran"], Kind::ProjectionScreen),
    (&["screen"], Kind::ProjectionScreen),
    (&["fast", "fold"], Kind::ProjectionScreen),
    (&["fastfold"], Kind::ProjectionScreen),
    (&["moniteur"], Kind::Display),
    (&["monitor"], Kind::Display),
    (&["televiseur"], Kind::Display),
    (&["television"], Kind::Display),
    (&["tv"], Kind::Display),
    (&["display"], Kind::Display),
    (&["distro", "antenne"], Kind::AudioDevice),
    (&["distro"], Kind::PowerDistro),
    (&["distribution", "electrique"], Kind::PowerDistro),
    (&["panneau", "electrique"], Kind::PowerDistro),
    (&["power", "distribution"], Kind::PowerDistro),
    (&["commutateur", "reseau"], Kind::NetworkSwitch),
    (&["commutateur", "ethernet"], Kind::NetworkSwitch),
    (&["switch"], Kind::NetworkSwitch),
    (&["routeur"], Kind::NetworkSwitch),
    (&["repartiteur", "reseau"], Kind::NetworkSwitch),
    (&["ordinateur"], Kind::Computer),
    (&["laptop"], Kind::Computer),
    (&["computer"], Kind::Computer),
    (&["macbook"], Kind::Computer),
    (&["ipad"], Kind::Computer),
    (&["station", "webdiffusion"], Kind::Computer),
    (&["eclairage"], Kind::Fixture),
    (&["lumiere"], Kind::Fixture),
    (&["lampe"], Kind::Fixture),
    (&["leko"], Kind::Fixture),
    (&["fresnel"], Kind::Fixture),
    (&["par", "led"], Kind::Fixture),
    (&["par", "64"], Kind::Fixture),
    (&["wash"], Kind::Fixture),
    (&["moving", "head"], Kind::Fixture),
    (&["moving", "light"], Kind::Fixture),
    (&["stroboscope"], Kind::Fixture),
    (&["strobe"], Kind::Fixture),
    (&["blinder"], Kind::Fixture),
    (&["panneau", "del"], Kind::Fixture),
    (&["tube", "pixel"], Kind::Fixture),
    (&["machine", "brouillard"], Kind::Fixture),
    (&["generateur", "brouillard"], Kind::Fixture),
    (&["repartiteur", "dmx"], Kind::Dimmer),
];

/// Words that settle a bare "projecteur" one way or the other.
const PROJECTOR_WORDS: &[&str] = &[
    "video", "hd", "uhd", "4k", "wuxga", "lumen", "laser", "dlp", "lcd",
];
const LIGHT_WORDS: &[&str] = &[
    "led",
    "del",
    "par",
    "leko",
    "fresnel",
    "wash",
    "spot",
    "beam",
    "ellipsoidal",
    "motorise",
    "lyre",
    "decoupe",
    "eclairage",
    "profile",
];

/// Without a plural `s`; applied to both sides, so "souris" still equals "souris".
fn singular(w: &str) -> &str {
    w.strip_suffix('s').filter(|_| w.len() > 4).unwrap_or(w)
}

/// English puts the noun last: a "speaker stand" is a stand. Words that carry a figure are
/// not nouns.
fn last_noun(words: &[String]) -> Option<Kind> {
    let last = words
        .iter()
        .rev()
        .find(|w| w.len() > 2 && !w.chars().any(|c| c.is_ascii_digit()))?;
    if words.first() == Some(last) {
        return None;
    }
    Some(match last.as_str() {
        "stand" | "mount" | "case" | "cart" | "bag" | "cover" | "remote" | "bracket"
        | "adapter" => Kind::Accessory,
        "cable" | "cord" => Kind::Cable,
        "clamp" => Kind::Rigging,
        "lens" => Kind::ProjectorLens,
        "screen" if !words.iter().any(|w| w == "led" || w == "green") => Kind::ProjectionScreen,
        _ => return None,
    })
}

/// The words of the name's head, in the singular.
fn head_words(name: &str) -> Vec<String> {
    let lower = name.to_lowercase();
    let mut head = lower.as_str();
    for cut in [
        " / ", "/ ", " /", " pour ", " avec ", " for ", " with ", ",", "(", ";",
    ] {
        if let Some((a, _)) = head.split_once(cut)
            && a.chars().any(char::is_alphabetic)
        {
            head = a;
        }
    }
    let mut words: Vec<String> = normalize(head)
        .split(' ')
        .filter(|w| !w.is_empty())
        .map(|w| singular(w).to_string())
        .collect();
    // "Ensemble de caméras", "Coffre de 6 tuiles LED": what is inside is what it is.
    if words.len() > 1
        && matches!(
            words[0].as_str(),
            "kit"
                | "ensemble"
                | "paire"
                | "pair"
                | "set"
                | "coffre"
                | "bundle"
                | "package"
                | "systeme"
        )
    {
        words.remove(0);
        while words.len() > 1
            && (matches!(words[0].as_str(), "de" | "d" | "of")
                || words[0].chars().all(|c| c.is_ascii_digit()))
        {
            words.remove(0);
        }
    }
    words
}

/// What a product is. `section` is the department of the heading above it, used only when the
/// name does not say.
pub fn identify(name: &str, section: Option<Department>) -> Identity {
    let words = head_words(name);
    let has = |w: &str| words.iter().any(|x| x == singular(w));
    let first = words.first().map(String::as_str).unwrap_or("");
    let all = normalize(name);
    let anywhere = |w: &str| all.split(' ').any(|x| singular(x) == w);
    let starts = |list: &[&str]| list.iter().any(|w| singular(w) == first);
    let service =
        starts(SERVICE) || all.starts_with("main d oeuvre") || all.starts_with("main d œuvre");
    let (kind, sure) = if service || all.ends_with(" hr") {
        (Kind::Service, true)
    } else if matches!(first, "lentille" | "lens" | "objectif") {
        if anywhere("camera") {
            (Kind::Accessory, true)
        } else {
            (Kind::ProjectorLens, true)
        }
    } else if has("table") && has("mixage") {
        (Kind::AudioConsole, true)
    } else if let Some(k) = last_noun(&words) {
        (k, true)
    } else if starts(ACCESSORY) || has("tape") || has("green") && has("screen") {
        (Kind::Accessory, true)
    } else if starts(RIGGING) {
        (Kind::Rigging, true)
    } else if starts(CABLE) {
        (Kind::Cable, true)
    } else if has("projecteur") || has("projector") || has("videoprojecteur") {
        if has("videoprojecteur") || PROJECTOR_WORDS.iter().any(|w| has(w)) {
            (Kind::Projector, true)
        } else if LIGHT_WORDS.iter().any(|w| has(w)) {
            (Kind::Fixture, true)
        } else if section == Some(Department::Lighting) {
            (Kind::Fixture, false)
        } else {
            (Kind::Projector, false)
        }
    } else if let Some((_, k)) = WORDS.iter().find(|(ws, _)| ws.iter().all(|w| has(w))) {
        // "Câblage mur LED", "Marche mur LED": parts of a wall, not tiles.
        let part = *k == Kind::LedTile
            && !["tuile", "tile", "panel", "ecran", "screen"]
                .iter()
                .any(|w| has(w))
            && !matches!(first, "mur" | "led" | "wall" | "video");
        // "Écran 55\"" is a display; a tripod screen is also sold by its diagonal.
        let display = *k == Kind::ProjectionScreen
            && !anywhere("trepied")
            && !anywhere("tripod")
            && feet_size(name).is_none()
            && diagonal_inches(name).is_some();
        let kind = match (part, display) {
            (true, _) => Kind::Accessory,
            (_, true) => Kind::Display,
            _ => *k,
        };
        (kind, true)
    } else if starts(CONNECTOR) || cablepath_inventory::family_of(name).is_some() {
        (Kind::Cable, true)
    } else if has("console") {
        match section {
            Some(Department::Audio) => (Kind::AudioConsole, false),
            Some(Department::Lighting) => (Kind::LightingConsole, false),
            _ => (Kind::Unknown, false),
        }
    } else {
        (Kind::Unknown, false)
    };
    Identity {
        kind,
        department: kind.department().or(section).unwrap_or(Department::Other),
        sure,
    }
}
