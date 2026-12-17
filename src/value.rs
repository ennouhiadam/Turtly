use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::collections::HashSet;
use std::fmt;
use std::rc::Rc;

pub type DictRef = Rc<RefCell<Dictionary>>;

#[derive(Debug)]
pub enum DictEntries {
    List(Vec<Value>),
    Keyed(Vec<(Value, Value)>),
}

#[derive(Debug)]
pub struct Dictionary {
    pub entries: DictEntries,
    pub readonly: bool,
}

impl Dictionary {
    pub fn list(items: Vec<Value>) -> Self {
        Self {
            entries: DictEntries::List(items),
            readonly: false,
        }
    }

    pub fn keyed(entries: Vec<(Value, Value)>) -> Self {
        let mut dict = Self {
            entries: DictEntries::Keyed(Vec::new()),
            readonly: false,
        };
        let DictEntries::Keyed(target) = &mut dict.entries else {
            return dict;
        };
        for (key, value) in entries {
            if let Some((_, existing)) = target.iter_mut().find(|(known, _)| known.equals(&key)) {
                *existing = value;
            } else {
                target.push((key, value));
            }
        }
        dict
    }

    pub fn len(&self) -> usize {
        match &self.entries {
            DictEntries::List(items) => items.len(),
            DictEntries::Keyed(entries) => entries.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn display(&self) -> String {
        self.display_nested(&mut HashSet::new(), 0)
    }

    fn display_nested(&self, seen: &mut HashSet<usize>, depth: usize) -> String {
        let mut out = String::from("[");
        match &self.entries {
            DictEntries::List(items) => {
                for (index, value) in items.iter().enumerate() {
                    if index > 0 {
                        out.push_str(", ");
                    }
                    out.push_str(&value.display_nested(seen, depth));
                }
            }
            DictEntries::Keyed(entries) => {
                for (index, (key, value)) in entries.iter().enumerate() {
                    if index > 0 {
                        out.push_str(", ");
                    }
                    out.push_str(&key.display_nested(seen, depth));
                    out.push_str(": ");
                    out.push_str(&value.display_nested(seen, depth));
                }
            }
        }
        out.push(']');
        out
    }

    pub fn equals(&self, other: &Dictionary) -> bool {
        self.equals_nested(other, &mut HashSet::new(), 0)
    }

    fn equals_nested(
        &self,
        other: &Dictionary,
        seen: &mut HashSet<(usize, usize)>,
        depth: usize,
    ) -> bool {
        match (&self.entries, &other.entries) {
            (DictEntries::List(a), DictEntries::List(b)) => {
                a.len() == b.len()
                    && a.iter()
                        .zip(b.iter())
                        .all(|(x, y)| x.equals_nested(y, seen, depth))
            }
            (DictEntries::Keyed(a), DictEntries::Keyed(b)) => {
                a.len() == b.len()
                    && a.iter().all(|(key, value)| {
                        b.iter()
                            .find(|(known, _)| known.equals_nested(key, seen, depth))
                            .is_some_and(|(_, known)| known.equals_nested(value, seen, depth))
                    })
            }
            _ => false,
        }
    }

    pub fn freeze(&mut self, seen: &mut HashSet<usize>) {
        self.readonly = true;
        match &mut self.entries {
            DictEntries::List(items) => {
                for item in items.iter() {
                    item.freeze(seen);
                }
            }
            DictEntries::Keyed(entries) => {
                for (key, value) in entries.iter() {
                    key.freeze(seen);
                    value.freeze(seen);
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Number {
    Int(i64),
    Float(f64),
}

impl Number {
    pub fn is_int(self) -> bool {
        matches!(self, Number::Int(_))
    }

    pub fn as_f64(self) -> f64 {
        match self {
            Number::Int(n) => n as f64,
            Number::Float(n) => n,
        }
    }

    pub fn as_i64(self) -> Option<i64> {
        match self {
            Number::Int(n) => Some(n),
            Number::Float(n) => {
                if n.is_finite()
                    && n.fract() == 0.0
                    && n >= i64::MIN as f64
                    && n < 9_223_372_036_854_775_808.0
                {
                    Some(n as i64)
                } else {
                    None
                }
            }
        }
    }

    pub fn checked_neg(self) -> Option<Number> {
        match self {
            Number::Int(n) => n.checked_neg().map(Number::Int),
            Number::Float(n) => Some(Number::Float(-n)),
        }
    }

    pub fn checked_add(self, other: Number) -> Option<Number> {
        match (self, other) {
            (Number::Int(a), Number::Int(b)) => a.checked_add(b).map(Number::Int),
            (a, b) => finite_float(a.as_f64() + b.as_f64()),
        }
    }

    pub fn checked_sub(self, other: Number) -> Option<Number> {
        match (self, other) {
            (Number::Int(a), Number::Int(b)) => a.checked_sub(b).map(Number::Int),
            (a, b) => finite_float(a.as_f64() - b.as_f64()),
        }
    }

    pub fn checked_mul(self, other: Number) -> Option<Number> {
        match (self, other) {
            (Number::Int(a), Number::Int(b)) => a.checked_mul(b).map(Number::Int),
            (a, b) => finite_float(a.as_f64() * b.as_f64()),
        }
    }

    pub fn checked_div(self, other: Number) -> Option<Number> {
        let denominator = other.as_f64();
        if denominator == 0.0 {
            return None;
        }
        finite_float(self.as_f64() / denominator)
    }

    pub fn checked_floor_div(self, other: Number) -> Option<Number> {
        match (self, other) {
            (Number::Int(a), Number::Int(b)) => {
                if b == 0 || (a == i64::MIN && b == -1) {
                    None
                } else {
                    Some(Number::Int(a.div_euclid(b)))
                }
            }
            (a, b) => {
                let denominator = b.as_f64();
                if denominator == 0.0 {
                    return None;
                }
                finite_float((a.as_f64() / denominator).floor())
            }
        }
    }

    pub fn checked_mod(self, other: Number) -> Option<Number> {
        match (self, other) {
            (Number::Int(a), Number::Int(b)) => {
                if b == 0 {
                    return None;
                }
                if b == -1 {
                    return Some(Number::Int(0));
                }
                let mut result = a % b;
                if result != 0 && (result < 0) != (b < 0) {
                    result = result.checked_add(b)?;
                }
                Some(Number::Int(result))
            }
            (a, b) => {
                let denominator = b.as_f64();
                if denominator == 0.0 {
                    return None;
                }
                let left = a.as_f64();
                let mut result = left % denominator;
                if result != 0.0 && (result < 0.0) != (denominator < 0.0) {
                    result += denominator;
                }
                finite_float(result)
            }
        }
    }

    pub fn checked_pow(self, other: Number) -> Option<Number> {
        match (self, other) {
            (Number::Int(a), Number::Int(b)) if b >= 0 => {
                let exponent = u32::try_from(b).ok()?;
                a.checked_pow(exponent).map(Number::Int)
            }
            (a, b) => {
                let result = a.as_f64().powf(b.as_f64());
                if result.is_nan() || !result.is_finite() {
                    None
                } else {
                    Some(Number::Float(result))
                }
            }
        }
    }

    pub fn equals(self, other: Number) -> bool {
        match (self, other) {
            (Number::Int(a), Number::Int(b)) => a == b,
            (Number::Float(a), Number::Float(b)) => a == b,
            (Number::Int(a), Number::Float(b)) => compare_int_float(a, b) == Some(Ordering::Equal),
            (Number::Float(a), Number::Int(b)) => compare_int_float(b, a) == Some(Ordering::Equal),
        }
    }

    pub fn compare(self, other: Number) -> Option<Ordering> {
        match (self, other) {
            (Number::Int(a), Number::Int(b)) => Some(a.cmp(&b)),
            (Number::Float(a), Number::Float(b)) => a.partial_cmp(&b),
            (Number::Int(a), Number::Float(b)) => compare_int_float(a, b),
            (Number::Float(a), Number::Int(b)) => compare_int_float(b, a).map(Ordering::reverse),
        }
    }

    pub fn text(self) -> String {
        match self {
            Number::Int(n) => n.to_string(),
            Number::Float(n) => number_text(n),
        }
    }

    pub fn truthy(self) -> bool {
        match self {
            Number::Int(n) => n != 0,
            Number::Float(n) => n != 0.0,
        }
    }
}

fn finite_float(value: f64) -> Option<Number> {
    if value.is_finite() {
        Some(Number::Float(value))
    } else {
        None
    }
}

fn compare_int_float(integer: i64, decimal: f64) -> Option<Ordering> {
    if decimal.is_nan() {
        return None;
    }
    let upper = 9_223_372_036_854_775_808.0;
    if decimal >= upper {
        return Some(Ordering::Less);
    }
    if decimal < i64::MIN as f64 {
        return Some(Ordering::Greater);
    }
    let rounded = integer as f64;
    match rounded.partial_cmp(&decimal)? {
        Ordering::Less => Some(Ordering::Less),
        Ordering::Greater => Some(Ordering::Greater),
        Ordering::Equal => {
            if decimal.fract() == 0.0 {
                Some((decimal as i64).cmp(&integer))
            } else if decimal > 0.0 {
                Some(Ordering::Less)
            } else {
                Some(Ordering::Greater)
            }
        }
    }
}

impl PartialEq for Number {
    fn eq(&self, other: &Self) -> bool {
        self.equals(*other)
    }
}

#[derive(Clone)]
pub struct Closure {
    pub function: u32,
    pub captures: Rc<RefCell<Vec<Value>>>,
}

#[derive(Debug)]
pub struct ListValue {
    pub items: RefCell<Vec<Value>>,
    pub readonly: Cell<bool>,
}

#[derive(Debug)]
pub struct RecordValue {
    pub name: Rc<str>,
    pub fields: RefCell<Vec<(Rc<str>, Value)>>,
    pub readonly: Cell<bool>,
}

pub type ListRef = Rc<ListValue>;
pub type RecordRef = Rc<RecordValue>;

impl ListValue {
    fn freeze(&self, seen: &mut HashSet<usize>) {
        if !seen.insert(self as *const Self as usize) {
            return;
        }
        self.readonly.set(true);
        if let Ok(items) = self.items.try_borrow() {
            for item in items.iter() {
                item.freeze(seen);
            }
        }
    }
}

impl RecordValue {
    fn freeze(&self, seen: &mut HashSet<usize>) {
        if !seen.insert(self as *const Self as usize) {
            return;
        }
        self.readonly.set(true);
        if let Ok(fields) = self.fields.try_borrow() {
            for (_, value) in fields.iter() {
                value.freeze(seen);
            }
        }
    }
}

#[derive(Clone)]
pub enum Value {
    Uninit,
    Null,
    Number(Number),
    Bool(bool),
    Text(Rc<str>),
    Path(Rc<str>),
    Dict(DictRef),
    Closure(Rc<Closure>),
    List(ListRef),
    Record(RecordRef),
    Enum { name: Rc<str>, case: Rc<str> },

    Range { start: i64, stop: i64 },

    Iterator(Rc<RefCell<IterValue>>),
}

#[derive(Debug, Clone)]
pub enum IterValue {
    Range { next: Option<i64>, stop: i64 },
    Dict { items: DictRef, index: usize },
    List { items: ListRef, index: usize },
    Text { chars: Vec<char>, index: usize },
}

impl Value {
    pub fn text(s: impl Into<String>) -> Self {
        Value::Text(Rc::from(s.into()))
    }

    pub fn path(s: impl Into<String>) -> Self {
        Value::Path(Rc::from(s.into()))
    }

    pub fn dict(items: Vec<Value>) -> Self {
        Value::Dict(Rc::new(RefCell::new(Dictionary::list(items))))
    }

    pub fn keyed_dict(entries: Vec<(Value, Value)>) -> Self {
        Value::Dict(Rc::new(RefCell::new(Dictionary::keyed(entries))))
    }

    pub fn list(items: Vec<Value>) -> Self {
        Value::List(Rc::new(ListValue {
            items: RefCell::new(items),
            readonly: Cell::new(false),
        }))
    }

    pub fn record(name: impl Into<String>, fields: Vec<(impl Into<String>, Value)>) -> Self {
        let fields = fields
            .into_iter()
            .map(|(name, value)| (Rc::from(name.into()), value))
            .collect();
        Value::Record(Rc::new(RecordValue {
            name: Rc::from(name.into()),
            fields: RefCell::new(fields),
            readonly: Cell::new(false),
        }))
    }

    pub fn enum_value(name: impl Into<String>, case: impl Into<String>) -> Self {
        Value::Enum {
            name: Rc::from(name.into()),
            case: Rc::from(case.into()),
        }
    }

    pub fn freeze_deep(&self) {
        let mut seen = HashSet::new();
        self.freeze(&mut seen);
    }

    fn freeze(&self, seen: &mut HashSet<usize>) {
        match self {
            Value::Dict(dict) => {
                if !seen.insert(Rc::as_ptr(dict) as usize) {
                    return;
                }
                let Ok(mut dict) = dict.try_borrow_mut() else {
                    return;
                };
                dict.freeze(seen);
            }
            Value::List(list) => list.freeze(seen),
            Value::Record(record) => record.freeze(seen),
            _ => {}
        }
    }

    pub fn int(n: i64) -> Self {
        Value::Number(Number::Int(n))
    }

    pub fn float(n: f64) -> Self {
        Value::Number(Number::Float(n))
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Uninit => "nothing yet",
            Value::Null => "null",
            Value::Number(Number::Int(_)) => "whole number",
            Value::Number(Number::Float(_)) => "decimal number",
            Value::Bool(_) => "boolean",
            Value::Text(_) => "text",
            Value::Path(_) => "path",
            Value::Dict(_) => "dictionary",
            Value::List(_) => "list",
            Value::Record(_) => "record",
            Value::Enum { .. } => "enum",
            Value::Closure(_) => "function",
            Value::Range { .. } => "range",
            Value::Iterator(_) => "loop",
        }
    }

    pub fn truthy(&self) -> Result<bool, String> {
        match self {
            Value::Uninit => Err("uninitialised value".to_string()),
            Value::Null => Ok(false),
            Value::Bool(b) => Ok(*b),
            Value::Number(n) => Ok(n.truthy()),
            Value::Text(s) | Value::Path(s) => Ok(!s.is_empty()),
            Value::Dict(d) => Ok(!d.borrow().is_empty()),
            Value::List(items) => Ok(!items.items.borrow().is_empty()),
            Value::Record(record) => Ok(!record.fields.borrow().is_empty()),
            Value::Enum { .. } => Ok(true),
            Value::Closure(_) => Ok(true),
            Value::Range { start, stop } => Ok(start <= stop),
            Value::Iterator(_) => Ok(true),
        }
    }

    pub fn display(&self) -> String {
        self.display_nested(&mut HashSet::new(), 0)
    }

    fn display_nested(&self, seen: &mut HashSet<usize>, depth: usize) -> String {
        match self {
            Value::Uninit => "<uninitialised>".to_string(),
            Value::Null => "null".to_string(),
            Value::Number(n) => n.text(),
            Value::Bool(b) => b.to_string(),
            Value::Text(s) | Value::Path(s) => s.to_string(),
            Value::Closure(_) => "<function>".to_string(),
            Value::Enum { name, case } => format!("{}.{}", name, case),
            Value::List(items) => {
                let key = Rc::as_ptr(items) as usize;
                if depth >= 64 {
                    return "[...]".to_string();
                }
                if !seen.insert(key) {
                    return "<cycle>".to_string();
                }
                let text = match items.items.try_borrow() {
                    Ok(items) => {
                        let mut out = String::from("[");
                        for (index, value) in items.iter().enumerate() {
                            if index > 0 {
                                out.push_str(", ");
                            }
                            out.push_str(&value.display_nested(seen, depth + 1));
                        }
                        out.push(']');
                        out
                    }
                    Err(_) => "[...]".to_string(),
                };
                seen.remove(&key);
                text
            }
            Value::Record(record) => {
                let key = Rc::as_ptr(record) as usize;
                if depth >= 64 {
                    return format!("{}(...)", record.name);
                }
                if !seen.insert(key) {
                    return "<cycle>".to_string();
                }
                let text = match record.fields.try_borrow() {
                    Ok(fields) => {
                        let mut out = format!("{}(", record.name);
                        for (index, (field, value)) in fields.iter().enumerate() {
                            if index > 0 {
                                out.push_str(", ");
                            }
                            out.push_str(field);
                            out.push_str(": ");
                            out.push_str(&value.display_nested(seen, depth + 1));
                        }
                        out.push(')');
                        out
                    }
                    Err(_) => format!("{}(...)", record.name),
                };
                seen.remove(&key);
                text
            }
            Value::Dict(items) => {
                let key = Rc::as_ptr(items) as usize;
                if depth >= 64 {
                    return "[...]".to_string();
                }
                if !seen.insert(key) {
                    return "<cycle>".to_string();
                }
                let text = match items.try_borrow() {
                    Ok(items) => items.display_nested(seen, depth + 1),
                    Err(_) => "[...]".to_string(),
                };
                seen.remove(&key);
                text
            }
            Value::Range { start, stop } => format!("range({start}, {stop})"),
            Value::Iterator(_) => "<loop>".to_string(),
        }
    }

    pub fn equals(&self, other: &Value) -> bool {
        self.equals_nested(other, &mut HashSet::new(), 0)
    }

    fn equals_nested(
        &self,
        other: &Value,
        seen: &mut HashSet<(usize, usize)>,
        depth: usize,
    ) -> bool {
        if depth >= 256 {
            return false;
        }
        match (self, other) {
            (Value::Null, Value::Null) => true,
            (Value::Number(a), Value::Number(b)) => a.equals(*b),
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Text(a), Value::Text(b)) => a == b,
            (Value::Path(a), Value::Path(b)) => a == b,
            (Value::Dict(a), Value::Dict(b)) => {
                if Rc::ptr_eq(a, b) {
                    return true;
                }
                let pair = (Rc::as_ptr(a) as usize, Rc::as_ptr(b) as usize);
                if !seen.insert(pair) {
                    return true;
                }
                let equal = match (a.try_borrow(), b.try_borrow()) {
                    (Ok(a), Ok(b)) => a.equals_nested(&b, seen, depth + 1),
                    _ => false,
                };
                seen.remove(&pair);
                equal
            }
            (Value::Range { start: a, stop: b }, Value::Range { start: c, stop: d }) => {
                a == c && b == d
            }
            (Value::Closure(a), Value::Closure(b)) => Rc::ptr_eq(a, b),
            (
                Value::Enum {
                    name: a_name,
                    case: a_case,
                },
                Value::Enum {
                    name: b_name,
                    case: b_case,
                },
            ) => a_name == b_name && a_case == b_case,
            (Value::Record(a), Value::Record(b)) => {
                if Rc::ptr_eq(a, b) {
                    return true;
                }
                if a.name != b.name {
                    return false;
                }
                let pair = (Rc::as_ptr(a) as usize, Rc::as_ptr(b) as usize);
                if !seen.insert(pair) {
                    return true;
                }
                let equal = match (a.fields.try_borrow(), b.fields.try_borrow()) {
                    (Ok(a), Ok(b)) if a.len() == b.len() => {
                        a.iter()
                            .zip(b.iter())
                            .all(|((a_name, a_value), (b_name, b_value))| {
                                a_name == b_name && a_value.equals_nested(b_value, seen, depth + 1)
                            })
                    }
                    _ => false,
                };
                seen.remove(&pair);
                equal
            }
            (Value::List(a), Value::List(b)) => {
                if Rc::ptr_eq(a, b) {
                    return true;
                }
                let pair = (Rc::as_ptr(a) as usize, Rc::as_ptr(b) as usize);
                if !seen.insert(pair) {
                    return true;
                }
                let equal = match (a.items.try_borrow(), b.items.try_borrow()) {
                    (Ok(a), Ok(b)) if a.len() == b.len() => a
                        .iter()
                        .zip(b.iter())
                        .all(|(a, b)| a.equals_nested(b, seen, depth + 1)),
                    _ => false,
                };
                seen.remove(&pair);
                equal
            }
            (Value::Iterator(a), Value::Iterator(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }

    pub fn is_number(&self) -> bool {
        matches!(self, Value::Number(_))
    }

    pub fn as_number(&self) -> Option<Number> {
        match self {
            Value::Number(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_text(&self) -> Option<&str> {
        match self {
            Value::Text(s) => Some(s),
            _ => None,
        }
    }

    pub fn is_texty(&self) -> bool {
        matches!(self, Value::Text(_) | Value::Path(_) | Value::Dict(_))
    }
}

pub fn number_text(n: f64) -> String {
    if n == 0.0 {
        return "0".to_string();
    }
    format!("{n}")
}

impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.display())
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        self.equals(other)
    }
}

pub fn normalize_path(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut last_slash = false;
    for ch in input.chars() {
        let ch = if ch == '\\' { '/' } else { ch };
        if ch == '/' {
            if last_slash {
                continue;
            }
            last_slash = true;
        } else {
            last_slash = false;
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_numbers_have_no_decimal() {
        assert_eq!(Value::int(3).display(), "3");
        assert_eq!(Value::float(3.5).display(), "3.5");
        assert_eq!(Value::float(-0.0).display(), "0");
        assert_eq!(Value::float(3.0).display(), "3");
    }

    #[test]
    fn int_and_float_compare_by_value() {
        assert!(Value::int(3).equals(&Value::float(3.0)));
        assert!(!Value::int(3).equals(&Value::float(3.5)));
        assert!(!Value::Number(Number::Int(9_007_199_254_740_993))
            .equals(&Value::float(9_007_199_254_740_992.0)));
    }

    #[test]
    fn arithmetic_keeps_whole_results_whole() {
        let a = Number::Int(2);
        let b = Number::Int(3);
        assert!(matches!(a.checked_add(b), Some(Number::Int(5))));
        assert!(matches!(a.checked_div(b), Some(Number::Float(v)) if v == 2.0 / 3.0));
        assert!(matches!(
            Number::Int(7).checked_floor_div(Number::Int(2)),
            Some(Number::Int(3))
        ));
        assert!(matches!(
            Number::Int(-7).checked_floor_div(Number::Int(2)),
            Some(Number::Int(-4))
        ));
        assert!(matches!(
            Number::Int(-7).checked_mod(Number::Int(3)),
            Some(Number::Int(2))
        ));
        assert!(matches!(
            Number::Int(2).checked_pow(Number::Int(3)),
            Some(Number::Int(8))
        ));
    }

    #[test]
    fn int_overflow_is_detected() {
        assert!(Number::Int(i64::MAX).checked_add(Number::Int(1)).is_none());
        assert!(Number::Int(i64::MIN).checked_neg().is_none());
    }

    #[test]
    fn dictionary_display_has_no_quotes() {
        let v = Value::dict(vec![
            Value::text("apple"),
            Value::text("grape"),
            Value::text("50 Calories"),
            Value::int(20),
        ]);
        assert_eq!(v.display(), "[apple, grape, 50 Calories, 20]");
    }

    #[test]
    fn paths_are_not_text() {
        assert!(!Value::path("a/b").equals(&Value::text("a/b")));
    }

    #[test]
    fn normalizes_paths() {
        assert_eq!(
            normalize_path("~\\game\\\\assets\\Logo.ico"),
            "~/game/assets/Logo.ico"
        );
        assert_eq!(normalize_path("/usr/local//bin"), "/usr/local/bin");
    }

    #[test]
    fn truthiness_matches_python_shape() {
        assert!(!Value::Null.truthy().unwrap());
        assert!(!Value::int(0).truthy().unwrap());
        assert!(!Value::text("").truthy().unwrap());
        assert!(!Value::dict(vec![]).truthy().unwrap());
        assert!(Value::int(-1).truthy().unwrap());
    }
}
