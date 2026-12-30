//! Versioned report and diagnostic contracts (`frisket.report/v1`).

use crate::span::Span;
use serde::{Deserialize, Serialize};

/// Schema identifier for the Frisket JSON report.
pub const REPORT_SCHEMA: &str = "frisket.report/v1";

/// Diagnostic severity level.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

/// A deterministic, byte-exact source replacement tried before being offered.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Fix {
    pub description: String,
    pub span: Span,
    pub replacement: String,
}

/// A single diagnostic finding with stable code (`S0xx`, `R0xx`, `K0xx`, `L0xx`, `F0xx`, `C0xx`).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Diagnostic {
    pub code: String,
    pub severity: Severity,
    pub message: String,
    pub span: Option<Span>,
    pub fixes: Vec<Fix>,
}

/// Page-by-page structural readout ("The Document in Words").
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct ReadingPage {
    pub page: u32,
    pub fill_percent: u8,
    pub summary: String,
}

/// Structural comparison against an earlier revision (`frisket check --before`).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct StructuralChanges {
    pub before_name: String,
    pub pages_before: u32,
    pub pages_after: u32,
    pub errors_delta: i64,
    pub warnings_delta: i64,
    pub blocks_changed: usize,
    pub blocks_added: usize,
    pub blocks_removed: usize,
    pub summary: Vec<String>,
}

/// One tried fix that was kept during `frisket fix`.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct AppliedFix {
    pub round: usize,
    pub code: String,
    pub description: String,
    pub span: Span,
    pub replacement: String,
}

/// Result of running the bounded tried-fix loop (`frisket fix`).
#[tauten::persisted]
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct FixOutcome {
    pub fixed_source: String,
    pub changed: bool,
    pub rounds: usize,
    pub applied: Vec<AppliedFix>,
    pub report: Report,
}

/// Versioned top-level report returned by `frisket check`.
#[tauten::persisted]
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Report {
    pub schema: String,
    pub ok: bool,
    pub kit: String,
    pub pages: u32,
    pub errors: usize,
    pub warnings: usize,
    pub reading: Vec<ReadingPage>,
    pub diagnostics: Vec<Diagnostic>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changes: Option<StructuralChanges>,
}

impl Report {
    #[must_use]
    pub fn new(
        kit: String,
        pages: u32,
        reading: Vec<ReadingPage>,
        diagnostics: Vec<Diagnostic>,
    ) -> Self {
        let errors = diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .count();
        let warnings = diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Warning)
            .count();
        Self {
            schema: REPORT_SCHEMA.to_owned(),
            ok: errors == 0,
            kit,
            pages,
            errors,
            warnings,
            reading,
            diagnostics,
            changes: None,
        }
    }
}
