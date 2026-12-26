//! Project intake (ADR-0016): what the review shows and what the operator decided.

use serde::{Deserialize, Serialize};

/// Everything staged for the open project. Rebuilt by the core after each change.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct IntakeStateDto {
    pub rules_version: String,
    /// Names this staging area. Every command that changes it carries it back, so a file
    /// or a decision meant for one project can never reach the next one opened.
    pub session: String,
    /// Grows with each change of the staged files, their kinds, columns or ticks. An apply
    /// names the revision it was decided on and is refused on any other.
    pub revision: u64,
    pub files: Vec<IntakeFileDto>,
    pub products: Vec<IntakeProductDto>,
    pub screens: Vec<IntakeScreenDto>,
    pub projectors: Vec<IntakeProjectorDto>,
    pub led: Vec<IntakeLedDto>,
    /// LED tiles of the library, to choose from when a wall is described.
    pub led_tiles: Vec<IntakeModelDto>,
    /// Channel names the microphones would give, in console order.
    pub microphones: Vec<String>,
    /// False when the project already has saved audio strips: they are left alone.
    pub microphones_free: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct IntakeFileDto {
    pub id: String,
    pub name: String,
    /// The staged copy, to open a cable sheet in the existing column review.
    pub path: String,
    pub size: u64,
    /// `drawing`, `cables`, `equipment`, `avoffice`, `ledwall` or `document`.
    pub kind: String,
    /// The kind the core detected (`kind` when the operator did not change it).
    pub detected: String,
    /// Why the file cannot be read as its kind; empty when it can.
    pub problem: String,
    /// Why a table or PDF kept as a document gave no equipment (French sentence of the core);
    /// empty for every other file.
    pub note: String,
    /// Worksheet read and every worksheet of the file (workbooks).
    pub sheet: Option<String>,
    pub sheets: Vec<String>,
    /// Equipment lists: header line (1-based), its cells, the columns used (0-based).
    pub header_line: Option<usize>,
    pub headers: Vec<String>,
    pub quantity_column: Option<usize>,
    pub name_column: Option<usize>,
    /// First lines as read, to choose the header by hand.
    pub head: Vec<(usize, Vec<String>)>,
    /// Lines read: equipment lines or planned cables.
    pub line_count: u32,
    pub skipped: Vec<IntakeSkippedDto>,
    /// The file is applied, and what it lists is in the review. Set by the core when the
    /// file arrives, then by the operator (`ws_intake_tick`). A cable sheet with a `review`
    /// cannot be ticked, and at most one cable sheet is.
    pub ticked: bool,
    /// Why a cable sheet goes through the existing cable sheet review instead of the intake:
    /// `columns` (the operator chooses the columns), `replaces` (the project already has
    /// planned lines, which that review compares line by line). Empty: the intake applies it.
    pub review: String,
    /// What an `.avoffice` file would add: `gear`, `cables` (diagram patches), `racks`,
    /// `walls`, `networks` and counts.
    /// Zero counts are left out. Nothing the project has is changed by it.
    pub adds: Vec<(String, u32)>,
    /// The same file is already registered in the project.
    pub already_known: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct IntakeSkippedDto {
    pub row: u32,
    pub text: String,
    /// French sentence of the core.
    pub reason: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct IntakeModelDto {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct IntakeSourceDto {
    pub file: String,
    pub row: u32,
    pub page: Option<u32>,
    pub quantity: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct IntakeProductDto {
    pub key: String,
    /// As written on the sheet.
    pub name: String,
    pub short: String,
    pub quantity: u32,
    /// `cablepath_intake::Kind::key()`.
    pub kind: String,
    /// `video`, `audio`, `lighting`, `electrical` or `other`.
    pub department: String,
    /// False: the name alone did not settle the kind.
    pub sure: bool,
    /// `exact`, `close`, `generic` or `none`.
    pub matched: String,
    /// The library model that would be placed (`exact`, `generic`).
    pub model: Option<IntakeModelDto>,
    /// Models near the name, for `close`.
    pub suggestions: Vec<IntakeModelDto>,
    pub sources: Vec<IntakeSourceDto>,
    pub in_several_files: bool,
    /// Items this product would add, and items it already has in the project.
    pub new_count: u32,
    pub present_count: u32,
    /// Items in the project beyond the sheet's quantity (reported, never removed).
    pub extra_count: u32,
    pub preselected: bool,
}

/// A projection screen of the video project. Sizes in micrometres.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct IntakeScreenDto {
    pub id: String,
    pub product_key: String,
    pub name: String,
    /// `None`: the sheet does not write it; the operator types it.
    pub width_um: Option<i64>,
    pub height_um: Option<i64>,
    pub px_w: u32,
    pub px_h: u32,
    pub pixels_assumed: bool,
    pub present: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct IntakeProjectorDto {
    pub id: String,
    pub product_key: String,
    pub label: String,
    /// The one projector lens of the sheet, when there is exactly one.
    pub lens_name: String,
    pub throw_min_milli: u32,
    pub throw_max_milli: u32,
    /// The one screen width of the sheet, when there is exactly one.
    pub wanted_width_um: Option<i64>,
    pub present: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct IntakeLedDto {
    pub product_key: String,
    pub name: String,
    /// Units on the sheet (tiles, or cases of tiles as written).
    pub quantity: u32,
    /// The tile the name matches in the library.
    pub tile_id: Option<String>,
    pub present: bool,
}

/// What the operator accepted. Anything not listed is left out.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct IntakeChoicesDto {
    /// The `session` and `revision` of the state reviewed.
    pub session: String,
    pub revision: u64,
    /// Keys of the products to place.
    pub products: Vec<String>,
    /// (product key, model id) picked among the suggestions.
    pub models: Vec<(String, String)>,
    pub screens: Vec<IntakeScreenChoiceDto>,
    /// Ids of the projector setups to add.
    pub projectors: Vec<String>,
    pub walls: Vec<IntakeWallChoiceDto>,
    pub microphones: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct IntakeScreenChoiceDto {
    pub id: String,
    pub width_um: i64,
    pub height_um: i64,
    pub px_w: u32,
    pub px_h: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct IntakeWallChoiceDto {
    pub product_key: String,
    pub tile_id: String,
    pub cols: u32,
    pub rows: u32,
}

/// One line of the result, per file or per destination.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct IntakeResultDto {
    pub ok: bool,
    /// File name, or `gear`, `screens`, `projectors`, `walls`, `microphones`, `intake`.
    pub subject: String,
    /// Things added.
    pub added: u32,
    /// The error, a French sentence of the core; empty when `ok`.
    pub message: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct IntakeReportDto {
    pub results: Vec<IntakeResultDto>,
    /// What is still staged (files that failed or were not ticked).
    pub left: IntakeStateDto,
}
