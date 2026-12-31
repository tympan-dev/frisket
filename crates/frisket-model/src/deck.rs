//! Placed 16:9 slide deck contracts (`#26`, `#27`, `#28`) in exact `1/4 EMU` sub-units.

use serde::{Deserialize, Serialize};

use crate::layout::{FigureFrame, KitSpec, PlacedItem, PlacedLine, PlacedRow};
use crate::span::BoxRect;

/// Built-in 16:9 Swiss grid slide templates.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SlideTemplate {
    Title,
    Section,
    Statement,
    #[default]
    Split,
    ThreeCard,
    Grid2x2,
    Metrics,
    Table,
    Figure,
}

impl SlideTemplate {
    /// Parse a template name from `::: slide { template = ... }`.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "title" => Some(Self::Title),
            "section" => Some(Self::Section),
            "statement" => Some(Self::Statement),
            "split" => Some(Self::Split),
            "three-card" => Some(Self::ThreeCard),
            "grid-2x2" => Some(Self::Grid2x2),
            "metrics" => Some(Self::Metrics),
            "table" => Some(Self::Table),
            "figure" => Some(Self::Figure),
            _ => None,
        }
    }
}

/// Slide color theme (`light` or APCA-verified `dark`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DeckTheme {
    #[default]
    Light,
    Dark,
}

/// Fixed 16:9 slide canvas preset (`gslides` 720x405 pt or `widescreen` 960x540 pt).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SlideSize {
    #[default]
    GSlides,
    Widescreen,
}

/// Kind of element placed inside a slide slot on the 12-column Swiss grid.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SlideElementKind {
    HeroTitle {
        title_lines: Vec<String>,
        subtitle: Option<String>,
        kicker: Option<String>,
    },
    TextSlot {
        heading: Option<String>,
        body_size_sub: i32,
        paragraphs: Vec<Vec<PlacedLine>>,
        bullets: Vec<PlacedItem>,
    },
    Card {
        role: String,
        #[serde(default)]
        metric: Option<String>,
        title_lines: Vec<String>,
        body_size_sub: i32,
        paragraphs: Vec<Vec<PlacedLine>>,
        bullets: Vec<PlacedItem>,
    },
    Table {
        col_widths_sub: Vec<i32>,
        pad_x_sub: i32,
        pad_y_sub: i32,
        rows: Vec<PlacedRow>,
    },
    Figure {
        src: String,
        caption: String,
        frame: FigureFrame,
    },
}

/// One kernel-validated element positioned inside a slide canvas.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct PlacedSlideElement {
    pub object_id: String,
    pub rect: BoxRect,
    pub kind: SlideElementKind,
}

/// One finished 16:9 slide with exact element rects and speaker notes.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct PlacedSlide {
    pub index: u32,
    pub id: String,
    pub template: SlideTemplate,
    pub title_lines: Vec<String>,
    pub subtitle: Option<String>,
    pub elements: Vec<PlacedSlideElement>,
    pub notes: String,
    pub word_count: usize,
}

/// A finished, kernel-validated 16:9 slide deck ready for PDF, `.pptx`, HTML, and Google Slides.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct PlacedDeck {
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub theme: DeckTheme,
    pub slide_size: SlideSize,
    pub kit: KitSpec,
    pub slides: Vec<PlacedSlide>,
}
