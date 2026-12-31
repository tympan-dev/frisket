//! What each place in a source accepts: the one table the parser checks against, the guide is
//! tested against and the attribute walk test goes through.

use std::collections::BTreeMap;

use frisket_model::ast::AttrValue;
use frisket_model::diag::{Diagnostic, Fix};
use frisket_model::span::Span;

use crate::attrs::{RawAttrs, RawPair, err};
use crate::near::nearest;

/// The kind of value a key takes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ValueType {
    /// A quoted string.
    Text,
    /// A whole number in an inclusive range.
    Int { min: i64, max: i64 },
    /// One of a closed list of words, quoted or not.
    Word(&'static [&'static str]),
    /// A name (a role or a template), quoted or not; who knows the names checks it.
    Name,
}

/// One accepted key.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Key {
    pub name: &'static str,
    pub value: ValueType,
}

/// One place attributes can be written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Place {
    /// The directive word, `code` for a code fence, `span` for `[text]{...}`.
    pub name: &'static str,
    pub keys: &'static [Key],
    /// Whether an id written here names something.
    pub takes_id: bool,
}

const fn key(name: &'static str, value: ValueType) -> Key {
    Key { name, value }
}

const fn place(name: &'static str, keys: &'static [Key], takes_id: bool) -> Place {
    Place {
        name,
        keys,
        takes_id,
    }
}

const BOX_KEYS: &[Key] = &[key("title", ValueType::Text), key("role", ValueType::Name)];
const FIGURE_KEYS: &[Key] = &[
    key("src", ValueType::Text),
    key("caption", ValueType::Text),
    key("scale", ValueType::Int { min: 1, max: 4 }),
    key("frame", ValueType::Word(&["none", "hairline", "mat"])),
    key("scene_width", ValueType::Int { min: 1, max: 2000 }),
    key("scene_height", ValueType::Int { min: 40, max: 1200 }),
];
const SLIDE_KEYS: &[Key] = &[
    key("template", ValueType::Name),
    key("title", ValueType::Text),
    key("subtitle", ValueType::Text),
    key("kicker", ValueType::Text),
];
const CARD_KEYS: &[Key] = &[
    key("role", ValueType::Name),
    key("metric", ValueType::Text),
    key("title", ValueType::Text),
];
const SPAN_KEYS: &[Key] = &[
    key("badge", ValueType::Name),
    key("service", ValueType::Name),
    key("code", ValueType::Name),
    key("chip", ValueType::Name),
];

/// Every place that can carry `{ key = value }`.
pub const PLACES: &[Place] = &[
    place("callout", BOX_KEYS, false),
    place("theorem", BOX_KEYS, true),
    place("lemma", BOX_KEYS, true),
    place("proof", BOX_KEYS, false),
    place("decision", BOX_KEYS, false),
    place("figure-grid", &[key("caption", ValueType::Text)], true),
    place("slide", SLIDE_KEYS, true),
    place("slot", &[], false),
    place("card", CARD_KEYS, false),
    place("card-grid", &[], false),
    place("notes", &[], false),
    place("figure", FIGURE_KEYS, true),
    place("asset", FIGURE_KEYS, true),
    place("divider", &[], false),
    place("table", &[key("caption", ValueType::Text)], true),
    place("code", &[], false),
    place("span", SPAN_KEYS, false),
];

/// The place a directive word, `code` or `span` names.
#[must_use]
pub fn find_place(name: &str) -> Option<&'static Place> {
    PLACES.iter().find(|p| p.name == name)
}

/// Check what was written against what the place accepts, keeping only what is accepted.
pub(crate) fn check_attrs(
    place_name: &str,
    raw: RawAttrs,
    diags: &mut Vec<Diagnostic>,
) -> (Option<String>, BTreeMap<String, AttrValue>) {
    let mut attrs = BTreeMap::new();
    let Some(place) = find_place(place_name) else {
        return (None, attrs);
    };
    let id = check_id(place, raw.id, diags);
    let mut span_key: Option<String> = None;
    let mut height_at: Option<Span> = None;
    for pair in raw.pairs {
        let Some(known) = place.keys.iter().find(|k| k.name == pair.key) else {
            diags.push(unknown_key(place, &pair));
            continue;
        };
        if attrs.contains_key(&pair.key) {
            diags.push(err(
                "S007",
                &format!("`{}` is given twice", pair.key),
                Some(pair.key_span),
                Vec::new(),
            ));
            continue;
        }
        if place.name == "span"
            && let Some(first) = &span_key
        {
            diags.push(err(
                "S015",
                &format!("a span takes one of `badge`, `service`, `code` or `chip`; it already has `{first}`"),
                Some(pair.key_span),
                Vec::new(),
            ));
            continue;
        }
        if let Some(bad) = bad_value(*known, &pair) {
            diags.push(bad);
            continue;
        }
        span_key = Some(pair.key.clone());
        if pair.key == "scene_height" {
            height_at = Some(pair.key_span);
        }
        attrs.insert(pair.key, pair.value);
    }
    if let Some(span) = height_at
        && !attrs.contains_key("scene_width")
    {
        diags.push(err(
            "S015",
            "`scene_height` sizes a placeholder only together with `scene_width`",
            Some(span),
            Vec::new(),
        ));
    }
    (id, attrs)
}

fn check_id(
    place: &Place,
    id: Option<(String, Span)>,
    diags: &mut Vec<Diagnostic>,
) -> Option<String> {
    let (id, span) = id?;
    if !is_id(&id) {
        diags.push(err(
            "S007",
            &format!("`{id}` is not an id; attributes go in braces, as in `{{ key = value }}`"),
            Some(span),
            Vec::new(),
        ));
        return None;
    }
    if !place.takes_id {
        diags.push(err(
            "S015",
            &format!(
                "nothing can refer to a `{}`, so it takes no id; remove `{id}`",
                place.name
            ),
            Some(span),
            vec![Fix {
                description: format!("remove the id `{id}`"),
                span,
                replacement: String::new(),
            }],
        ));
        return None;
    }
    Some(id)
}

/// Whether `s` matches the `id` rule of the grammar, with an optional `ns:` prefix.
pub(crate) fn is_id(s: &str) -> bool {
    let bare = s.split_once(':').map_or(s, |(_, rest)| rest);
    let mut bytes = bare.bytes();
    bytes.next().is_some_and(|b| b.is_ascii_alphabetic())
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn unknown_key(place: &Place, pair: &RawPair) -> Diagnostic {
    let names: Vec<&str> = place.keys.iter().map(|k| k.name).collect();
    let code = if place.name == "span" { "K005" } else { "S015" };
    let what = match place.name {
        "span" => "inline span".to_owned(),
        "code" => "code fence".to_owned(),
        other => format!("`::: {other}`"),
    };
    let near = if place.name == "span" && pair.key == "role" {
        Some("service")
    } else {
        nearest(&pair.key, &names)
    };
    let hint = match near {
        Some(n) => format!("did you mean `{n}`?"),
        None if names.is_empty() => "it takes no attributes".to_owned(),
        None => format!("it takes `{}`", names.join("`, `")),
    };
    let fixes = near
        .map(|n| {
            vec![Fix {
                description: format!("rename `{}` to `{n}`", pair.key),
                span: pair.key_span,
                replacement: n.to_owned(),
            }]
        })
        .unwrap_or_default();
    err(
        code,
        &format!("unknown attribute `{}` on {what}; {hint}", pair.key),
        Some(pair.key_span),
        fixes,
    )
}

fn bad_value(known: Key, pair: &RawPair) -> Option<Diagnostic> {
    let (wanted, fix) = match (known.value, &pair.value) {
        (ValueType::Text, AttrValue::Str(_)) => return None,
        (ValueType::Text, _) => (
            "a quoted string".to_owned(),
            Some(format!("\"{}\"", pair.written)),
        ),
        (ValueType::Int { min, max }, AttrValue::Int(n)) if (min..=max).contains(n) => return None,
        (ValueType::Int { min, max }, _) => (format!("a whole number from {min} to {max}"), None),
        (ValueType::Word(words), AttrValue::Ident(w) | AttrValue::Str(w))
            if words.contains(&w.as_str()) =>
        {
            return None;
        }
        (ValueType::Word(words), _) => (format!("one of `{}`", words.join("`, `")), None),
        (ValueType::Name, AttrValue::Ident(w) | AttrValue::Str(w)) if is_id(w) => return None,
        (ValueType::Name, _) => ("a single name".to_owned(), None),
    };
    let fixes = fix
        .map(|replacement| {
            vec![Fix {
                description: "quote the value".to_owned(),
                span: pair.value_span,
                replacement,
            }]
        })
        .unwrap_or_default();
    Some(err(
        "S016",
        &format!("`{}` takes {wanted}, not `{}`", known.name, pair.written),
        Some(pair.value_span),
        fixes,
    ))
}
