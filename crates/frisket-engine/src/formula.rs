//! Displayed formulas are set by Tympan's math typesetting, as a drawing without a frame.

use frisket_layout::{FORMULA_SCALE, FormulaRequest, formula_requests};
use std::collections::BTreeMap;

use frisket_model::ast::Document;
use frisket_model::diag::{Diagnostic, Severity};

use crate::tympan_bridge::{CompiledTympan, compile_figure};

/// Compile each displayed formula into the assets the layout and the exporters read.
pub(crate) fn compile_formulas(
    doc: &Document,
    compiled: &mut CompiledTympan,
    diags: &mut Vec<Diagnostic>,
) {
    for formula in formula_requests(doc) {
        let failed = |why: &str| Diagnostic {
            code: "F004".to_owned(),
            severity: Severity::Error,
            message: format!("displayed formula cannot be set: {why}"),
            span: Some(formula.span),
            fixes: Vec::new(),
        };
        if formula.body.is_empty() || has_dollar(&formula.body) {
            diags.push(failed(
                "write one formula between the `$$` lines, without `$`",
            ));
            continue;
        }
        let source = figure_source(&formula);
        if let Err(why) = compile_figure(
            compiled,
            &formula.key,
            source.as_bytes(),
            &BTreeMap::new(),
            FORMULA_SCALE,
        ) {
            diags.extend(why.iter().map(|w| failed(w)));
        }
    }
}

/// Whether an unescaped dollar would end the formula early.
fn has_dollar(body: &str) -> bool {
    body.replace("\\\\", "").replace("\\$", "").contains('$')
}

/// A figure of one frameless box that says the formula, its number beside it.
fn figure_source(formula: &FormulaRequest) -> String {
    let number = formula
        .number
        .map(|n| format!(" \\qquad ({n})"))
        .unwrap_or_default();
    let label: String = format!("${}{number}$", formula.body)
        .chars()
        .flat_map(|c| match c {
            '\\' | '"' => vec!['\\', c],
            c if c.is_control() => vec![' '],
            c => vec![c],
        })
        .collect();
    format!(
        "[figure]\nmath = true\nwrap = false\npadding = 0\nareas = \"f\"\n\n[box.f]\nshape = \"text\"\ntext = \"note\"\nlabel = \"{label}\"\n"
    )
}
