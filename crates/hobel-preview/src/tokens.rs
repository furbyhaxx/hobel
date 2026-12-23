//! DTCG groups, inherited types, and aliases. Resolve only when a bundle changes.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fmt;
use std::io::{self, Read};
use std::rc::Rc;

use hobel::{Color, Family};
use hobel_script::{Data, Sources};
use serde::de::{DeserializeSeed, Deserializer, Error, IgnoredAny, MapAccess, Visitor};
use serde_json::Value;

use crate::SurfaceError;

pub(crate) type SharedTokens = Rc<RefCell<Tokens>>;

#[derive(Default)]
pub(crate) struct Tokens {
    light: Mode,
    dark: Mode,
}

#[derive(Default)]
pub(crate) struct Mode {
    pub(crate) colors: BTreeMap<String, Color>,
    pub(crate) dimensions: BTreeMap<String, f32>,
    pub(crate) families: BTreeMap<String, Family>,
    pub(crate) values: BTreeMap<String, Rc<Data>>,
}

impl Tokens {
    pub(crate) fn mode(&self, dark: bool) -> &Mode {
        if dark { &self.dark } else { &self.light }
    }

    pub(crate) fn read(sources: &Sources) -> Result<Self, SurfaceError> {
        let Some(raw) = sources.get("tokens.json") else {
            return Ok(Self::default());
        };
        let line = Cell::new(1);
        let reader = Lines {
            bytes: raw.as_bytes(),
            line: &line,
        };
        let mut parser = serde_json::Deserializer::from_reader(reader);
        let path = RefCell::new(String::new());
        let root = GroupSeed {
            line: &line,
            path: &path,
        }
        .deserialize(&mut parser)
        .and_then(|root| {
            parser.end()?;
            Ok(root)
        })
        .map_err(|e| {
            let key = path.borrow();
            error(
                e.line(),
                if key.is_empty() { "$" } else { &key },
                e.to_string(),
            )
        })?;
        let mut leaves = BTreeMap::new();
        root.flatten("", None, &mut leaves)?;
        Ok(Self {
            light: Mode::resolve(&leaves, "light")?,
            dark: Mode::resolve(&leaves, "dark")?,
        })
    }
}

fn error(line: usize, key: &str, reason: impl Into<String>) -> SurfaceError {
    SurfaceError::Tokens {
        line,
        key: key.to_owned(),
        reason: reason.into(),
    }
}

// serde_json's reader consumes a byte at a time. Capture locations on the same pass as parsing.
struct Lines<'a> {
    bytes: &'a [u8],
    line: &'a Cell<usize>,
}

impl Read for Lines<'_> {
    fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> {
        let n = self.bytes.read(dst)?;
        if dst[..n].contains(&b'\n') {
            self.line.set(self.line.get() + 1);
        }
        Ok(n)
    }
}

#[derive(Default)]
struct Group {
    line: usize,
    kind: Option<String>,
    value: Option<Value>,
    children: BTreeMap<String, Group>,
}

#[derive(Clone, Copy)]
struct GroupSeed<'a> {
    line: &'a Cell<usize>,
    path: &'a RefCell<String>,
}

impl<'de> DeserializeSeed<'de> for GroupSeed<'_> {
    type Value = Group;
    fn deserialize<D: Deserializer<'de>>(self, de: D) -> Result<Group, D::Error> {
        de.deserialize_map(self)
    }
}

impl<'de> Visitor<'de> for GroupSeed<'_> {
    type Value = Group;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a token or group object")
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Group, A::Error> {
        let mut group = Group {
            line: self.line.get(),
            ..Group::default()
        };
        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                "$value" => {
                    if group.value.is_some() {
                        return Err(A::Error::custom("duplicate $value"));
                    }
                    group.line = self.line.get();
                    group.value = Some(map.next_value()?);
                }
                "$type" => {
                    if group.kind.is_some() {
                        return Err(A::Error::custom("duplicate $type"));
                    }
                    group.kind = Some(map.next_value()?);
                }
                _ if key.starts_with('$') && key != "$root" => {
                    map.next_value::<IgnoredAny>()?;
                }
                _ => {
                    let len = self.path.borrow().len();
                    if len != 0 {
                        self.path.borrow_mut().push('.');
                    }
                    self.path.borrow_mut().push_str(&key);
                    let child = map.next_value_seed(self)?;
                    if group.children.insert(key, child).is_some() {
                        return Err(A::Error::custom("duplicate group or token"));
                    }
                    self.path.borrow_mut().truncate(len);
                }
            }
        }
        Ok(group)
    }
}

struct Leaf<'a> {
    line: usize,
    kind: Option<&'a str>,
    value: &'a Value,
}

type Leaves<'a> = BTreeMap<String, Leaf<'a>>;

impl Group {
    fn flatten<'a>(
        &'a self,
        path: &str,
        inherited: Option<&'a str>,
        out: &mut Leaves<'a>,
    ) -> Result<(), SurfaceError> {
        let kind = self.kind.as_deref().or(inherited);
        if let Some(value) = &self.value {
            if !self.children.is_empty() || path.is_empty() {
                return Err(error(self.line, path, "a token cannot also be a group"));
            }
            let leaf = Leaf {
                line: self.line,
                kind,
                value,
            };
            if out.insert(path.to_owned(), leaf).is_some() {
                return Err(error(self.line, path, "duplicate token"));
            }
        }
        for (name, child) in &self.children {
            let key = if name == "$root" {
                path.to_owned()
            } else if path.is_empty() {
                name.clone()
            } else {
                format!("{path}.{name}")
            };
            child.flatten(&key, kind, out)?;
        }
        Ok(())
    }
}

fn relative(key: &str) -> (Option<&str>, &str) {
    match key.split_once('.') {
        Some((mode @ ("light" | "dark"), name)) => (Some(mode), name),
        _ => (None, key),
    }
}

struct InvalidValue(&'static str);

impl From<&'static str> for InvalidValue {
    fn from(reason: &'static str) -> Self {
        Self(reason)
    }
}

impl Mode {
    fn resolve(leaves: &Leaves<'_>, mode: &str) -> Result<Self, SurfaceError> {
        let mut names = BTreeMap::new();
        for key in leaves.keys() {
            match relative(key) {
                (None, name) => {
                    names.entry(name).or_insert(key.as_str());
                }
                (Some(m), name) if m == mode => {
                    names.insert(name, key.as_str());
                }
                _ => {}
            }
        }
        let mut result = Self::default();
        let mut resolved = BTreeMap::new();
        for (name, &key) in &names {
            let mut path = Vec::new();
            let mut seen = std::collections::BTreeSet::new();
            let mut current = key;
            let (mut kind, value, data) = loop {
                if let Some((kind, value, data)) = resolved.get(current) {
                    break (*kind, *value, Rc::clone(data));
                }
                let leaf = &leaves[current];
                if !seen.insert(current) {
                    return Err(error(leaf.line, current, "alias cycle"));
                }
                path.push(current);
                let Some(alias) = leaf
                    .value
                    .as_str()
                    .and_then(|v| v.strip_prefix('{')?.strip_suffix('}'))
                else {
                    break (leaf.kind, leaf.value, Rc::new(Data::from_json(leaf.value)));
                };
                current = names
                    .get(alias)
                    .copied()
                    .or_else(|| leaves.get_key_value(alias).map(|(k, _)| k.as_str()))
                    .ok_or_else(|| {
                        error(leaf.line, current, format!("unknown alias {{{alias}}}"))
                    })?;
            };
            for key in path.into_iter().rev() {
                let leaf = &leaves[key];
                if let (Some(expected), Some(actual)) = (leaf.kind, kind)
                    && expected != actual
                {
                    return Err(error(
                        leaf.line,
                        key,
                        format!("expected {expected}, alias has type {actual}"),
                    ));
                }
                kind = leaf.kind.or(kind);
                resolved.insert(key, (kind, value, Rc::clone(&data)));
            }
            let leaf = &leaves[key];
            result
                .insert(name, kind, value)
                .map_err(|reason| error(leaf.line, key, reason.0))?;
            result.values.insert((*name).to_owned(), data);
        }
        Ok(result)
    }

    fn insert(&mut self, key: &str, kind: Option<&str>, value: &Value) -> Result<(), InvalidValue> {
        let expected = match key {
            "color.accent"
            | "color.onAccent"
            | "color.canvas"
            | "color.background"
            | "color.surface"
            | "color.card"
            | "color.border"
            | "color.text"
            | "color.textSecondary"
            | "color.danger"
            | "color.warning"
            | "color.success" => Some("color"),
            "font.family" | "font.family.ui" | "font.family.body" | "font.family.mono" => {
                Some("fontFamily")
            }
            "radius.xs" | "radius.sm" | "radius.md" | "radius.lg" | "radius.xl" | "spacing.xs"
            | "spacing.sm" | "spacing.md" | "spacing.lg" | "spacing.xl" | "type.size.ui"
            | "type.size.body" | "type.size.small" | "type.size.mono" | "font.size.ui"
            | "font.size.body" | "font.size.small" | "font.size.mono" => Some("dimension"),
            _ => None,
        };
        if let (Some(expected), Some(kind)) = (expected, kind)
            && expected != kind
            && !(expected == "dimension" && kind == "number")
        {
            return Err(InvalidValue(match expected {
                "color" => "wrong type: expected color",
                "dimension" => "wrong type: expected dimension",
                _ => "wrong type: expected fontFamily",
            }));
        }
        match expected.or(kind) {
            Some("color") => {
                let c = color(value).ok_or("expected a hex or sRGB color")?;
                self.colors.insert(key.to_owned(), c);
            }
            Some("dimension") => {
                let n = dimension(value).ok_or("expected a finite dimension in px or rem")?;
                if expected.is_some() && (n < 0.0 || (key.contains(".size.") && n == 0.0)) {
                    return Err(InvalidValue(
                        "expected non-negative spacing or radius and positive type size",
                    ));
                }
                self.dimensions.insert(key.to_owned(), n);
            }
            Some("fontFamily") => {
                let name = match value {
                    Value::String(name) => name.clone(),
                    Value::Array(names) => names
                        .iter()
                        .map(Value::as_str)
                        .collect::<Option<Vec<_>>>()
                        .ok_or("expected a list of font family names")?
                        .join(", "),
                    _ => return Err(InvalidValue("expected a font family name or list")),
                };
                if name.trim().is_empty() {
                    return Err(InvalidValue("empty font family"));
                }
                if expected.is_some() {
                    self.families.insert(key.to_owned(), family(&name)?);
                }
            }
            Some("number") if !value.is_number() => return Err(InvalidValue("expected a number")),
            Some("string") if !value.is_string() => return Err(InvalidValue("expected a string")),
            Some("boolean") if !value.is_boolean() => {
                return Err(InvalidValue("expected a boolean"));
            }
            _ => {}
        }
        Ok(())
    }
}

fn dimension(value: &Value) -> Option<f32> {
    let (n, unit) = match value {
        Value::Number(n) => (n.as_f64()?, "px"),
        Value::String(s) => {
            let number = s.trim_end_matches("px").trim_end_matches("rem");
            (number.parse().ok()?, &s[number.len()..])
        }
        _ => (value.get("value")?.as_f64()?, value.get("unit")?.as_str()?),
    };
    let size = match unit {
        "px" => n,
        "rem" => n * 16.0,
        _ => return None,
    } as f32;
    size.is_finite().then_some(size)
}

fn color(value: &Value) -> Option<Color> {
    if let Some(s) = value.as_str() {
        return hobel::color::hex(s.is_ascii().then_some(s)?);
    }
    if value.get("colorSpace")?.as_str()? != "srgb" {
        return None;
    }
    let [r, g, b] = value.get("components")?.as_array()?.as_slice() else {
        return None;
    };
    let channel = |v: &Value| {
        let n = v.as_f64()?;
        (0.0..=1.0).contains(&n).then_some(n as f32)
    };
    Some(Color {
        r: hobel::color::srgb_decode(channel(r)?),
        g: hobel::color::srgb_decode(channel(g)?),
        b: hobel::color::srgb_decode(channel(b)?),
        a: match value.get("alpha") {
            Some(a) => channel(a)?,
            None => 1.0,
        },
    })
}

fn family(name: &str) -> Result<Family, InvalidValue> {
    match name {
        "sans-serif" | "sans" => return Ok(Family::Sans),
        "monospace" | "mono" => return Ok(Family::Mono),
        "system-mono" => return Ok(Family::SystemMono),
        _ => {}
    }
    // Family::Named requires static names. Bound both the number and size across live reloads.
    static NAMES: [std::sync::OnceLock<String>; 256] = [const { std::sync::OnceLock::new() }; 256];
    if name.len() <= 256 {
        for slot in &NAMES {
            let stored = slot.get_or_init(|| name.to_owned());
            if stored == name {
                return Ok(Family::Named(stored));
            }
        }
    }
    Err(InvalidValue(
        "font family limit exceeded (256 names of up to 256 bytes)",
    ))
}
