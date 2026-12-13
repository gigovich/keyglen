//! SmartSet records are edited in place: unknown syntax never goes through a serializer.
use crate::actions::MODIFIERS;
use std::{collections::HashMap, fmt::Write};

pub const LAYERS: [&str; 5] = ["base", "keypad", "function1", "function2", "function3"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Binding {
    Remap(String),
    TapHold(String, u16, String),
    Macro {
        modifiers: Vec<String>,
        actions: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Led {
    pub function: String,
    pub color: [u8; 3],
}

#[derive(Clone, Copy)]
struct Line<'a> {
    start: usize,
    raw: &'a str,
    code: &'a str,
}

fn lines(text: &str) -> impl Iterator<Item = Line<'_>> {
    let mut rest = text.strip_prefix('\u{feff}').unwrap_or(text);
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let start = text.len() - rest.len();
        let len = rest.find(['\r', '\n']).unwrap_or(rest.len());
        let tail = &rest[len..];
        let end = len
            + if tail.starts_with("\r\n") {
                2
            } else {
                usize::from(!tail.is_empty())
            };
        let raw = &rest[..end];
        rest = &rest[end..];
        let body = raw[..len].trim();
        // Only recognize trailing comments after whitespace: kp* and int# are tokens.
        let comment = body.match_indices(char::is_whitespace).find(|(i, space)| {
            let s = &body[i + space.len()..];
            s.starts_with(['*', '#', ';']) || s.starts_with("//")
        });
        let code = comment.map_or(body, |(i, _)| body[..i].trim_end());
        Some(Line { start, raw, code })
    })
}

// Preserve surrounding whitespace, token spacing and capitalization on an edited line.
fn write_side(out: &mut String, mut old: &str, new: &str) {
    let words = |c: char| c.is_whitespace() || "[]{}".contains(c);
    let old_tokens = old.split(words).filter(|s| !s.is_empty());
    let new_tokens = new.split(words).filter(|s| !s.is_empty());
    if old.trim_start().as_bytes().first() != new.as_bytes().first()
        || old_tokens.clone().count() != new_tokens.clone().count()
    {
        out.push_str(&old[..old.len() - old.trim_start().len()]);
        out.push_str(new);
        out.push_str(&old[old.trim_end().len()..]);
        return;
    }
    for (from, to) in old_tokens.zip(new_tokens) {
        let (prefix, suffix) = old.split_once(from).unwrap();
        out.push_str(prefix);
        out.push_str(if from.eq_ignore_ascii_case(to) {
            from
        } else {
            to
        });
        old = suffix;
    }
    out.push_str(old);
}

// Match replacements to the last occurrences so deleting a slot never revives a shadowed rule.
fn rewrite(
    text: &str,
    hits: &[Line<'_>],
    insert: usize,
    records: &[String],
    keep_trigger: bool,
) -> String {
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0;
    let remove = hits.len().saturating_sub(records.len());
    for (index, line) in hits.iter().enumerate() {
        out.push_str(&text[cursor..line.start]);
        let (indent, suffix) = line.raw.split_once(line.code).unwrap();
        if index >= remove {
            let (left, right) = line.code.split_once('>').unwrap();
            let (new_left, new_right) = records[index - remove].split_once('>').unwrap();
            out.push_str(indent);
            if keep_trigger {
                out.push_str(left);
            } else {
                write_side(&mut out, left, new_left);
            }
            out.push('>');
            write_side(&mut out, right, new_right);
            out.push_str(suffix);
        } else if !suffix.trim().is_empty() {
            out.push_str(indent);
            out.push_str(suffix);
        }
        cursor = line.start + line.raw.len();
    }
    if records.len() > hits.len() {
        let at = if hits.is_empty() { insert } else { cursor };
        out.push_str(&text[cursor..at]);
        let eol = match text.find(['\r', '\n']) {
            Some(i) if text[i..].starts_with('\n') => "\n",
            Some(i) if !text[i..].starts_with("\r\n") => "\r",
            _ => "\r\n",
        };
        let empty = out.is_empty() || out == "\u{feff}";
        let terminated = out.ends_with(['\r', '\n']);
        if !empty && !terminated {
            out.push_str(eol);
        }
        for (i, record) in records[hits.len()..].iter().enumerate() {
            if i > 0 {
                out.push_str(eol);
            }
            out.push_str(record);
        }
        if empty || terminated || at < text.len() {
            out.push_str(eol);
        }
        cursor = at;
    }
    out.push_str(&text[cursor..]);
    out
}

fn take<'a>(s: &mut &'a str, open: char, close: char) -> Option<&'a str> {
    let (token, tail) = s.strip_prefix(open)?.split_once(close)?;
    let token = token.trim();
    if token.is_empty()
        || !token
            .bytes()
            .all(|b| b.is_ascii_graphic() && !b"[]{}<>".contains(&b))
    {
        return None;
    }
    *s = tail.trim_start();
    Some(token)
}

fn square<'a>(s: &mut &'a str) -> Option<&'a str> {
    take(s, '[', ']')
}
fn curly<'a>(s: &mut &'a str) -> Option<&'a str> {
    take(s, '{', '}')
}

fn millis(s: &str) -> Option<u16> {
    if s.len() > 3 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok().filter(|&n| n > 0)
}

// Borrow the trigger and body so quota checks don't allocate every action in the profile.
struct Rule<'a> {
    position: &'a str,
    modifiers: Option<[&'static str; 4]>,
    body: &'a str,
}

impl<'a> Rule<'a> {
    fn parse(mut s: &'a str) -> Option<Self> {
        let (position, modifiers) = if s.starts_with('[') {
            (square(&mut s)?, None)
        } else {
            let mut pos = None;
            let mut mods = [""; 4];
            let mut count = 0;
            while s.starts_with('{') {
                let key = curly(&mut s)?;
                if let Some(&m) = MODIFIERS.iter().find(|m| m.eq_ignore_ascii_case(key)) {
                    if mods.contains(&m) {
                        return None;
                    }
                    *mods.get_mut(count)? = m;
                    count += 1;
                } else if pos.replace(key).is_some() {
                    return None;
                }
            }
            (pos?, Some(mods))
        };
        let body = s.strip_prefix('>')?.trim_start();
        Some(Self {
            position,
            modifiers,
            body,
        })
    }

    fn binding(&self) -> Option<Binding> {
        let mut body = self.body;
        if let Some(mods) = self.modifiers {
            let mut actions = Vec::new();
            while !body.is_empty() {
                actions.push(curly(&mut body)?.to_ascii_lowercase());
            }
            if actions.is_empty() {
                return None;
            }
            let modifiers = mods
                .into_iter()
                .take_while(|m| !m.is_empty())
                .map(str::to_owned)
                .collect();
            return Some(Binding::Macro { modifiers, actions });
        }
        let tap = square(&mut body)?;
        if body.is_empty() {
            return Some(Binding::Remap(tap.to_ascii_lowercase()));
        }
        let delay = square(&mut body)?;
        if !delay.get(..3)?.eq_ignore_ascii_case("t&h") {
            return None;
        }
        let ms = millis(&delay[3..])?;
        let hold = square(&mut body)?;
        if !body.is_empty() {
            return None;
        }
        Some(Binding::TapHold(
            tap.to_ascii_lowercase(),
            ms,
            hold.to_ascii_lowercase(),
        ))
    }

    fn macro_size(&self) -> Option<usize> {
        self.modifiers?;
        let mut body = self.body;
        let mut count = 0;
        while !body.is_empty() {
            curly(&mut body)?;
            count += 1;
        }
        (count != 0).then_some(count)
    }
}

impl Binding {
    fn same_slot(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Macro { modifiers: a, .. }, Self::Macro { modifiers: b, .. }) => {
                a.len() == b.len() && a.iter().all(|m| b.contains(m))
            }
            (Self::Macro { .. }, _) | (_, Self::Macro { .. }) => false,
            _ => true,
        }
    }

    fn record(&self, position: &str) -> Result<String, String> {
        match self {
            Self::Remap(action) => Ok(format!("[{position}]>[{action}]")),
            Self::TapHold(tap, delay, hold) => {
                if !(1..=999).contains(delay) {
                    return Err("Tap-and-hold must be 1–999 ms.".into());
                }
                Ok(format!("[{position}]>[{tap}][t&h{delay:03}][{hold}]"))
            }
            Self::Macro { modifiers, actions } => {
                if !(1..=300).contains(&actions.len()) {
                    return Err("A macro needs 1–300 action tokens.".into());
                }
                let mut line = String::new();
                for m in modifiers {
                    write!(line, "{{{m}}}").unwrap();
                }
                write!(line, "{{{position}}}>").unwrap();
                for action in actions {
                    if let Some(d) = action.strip_prefix('d')
                        && d.starts_with(|c: char| c.is_ascii_digit())
                        && millis(d).is_none()
                    {
                        return Err("Macro delays must be 1–999 ms.".into());
                    }
                    write!(line, "{{{action}}}").unwrap();
                }
                Ok(line)
            }
        }
    }
}

fn header(code: &str) -> Option<&str> {
    Some(code.strip_prefix('<')?.strip_suffix('>')?.trim())
}

pub fn bindings(layout: &str, layer: usize) -> HashMap<String, Vec<Binding>> {
    let mut map = HashMap::<String, Vec<Binding>>::new();
    let Some(name) = LAYERS.get(layer) else {
        return map;
    };
    let mut active = layer == 0;
    for line in lines(layout) {
        if let Some(h) = header(line.code) {
            active = h.eq_ignore_ascii_case(name);
        } else if active
            && let Some(rule) = Rule::parse(line.code)
            && let Some(binding) = rule.binding()
        {
            let entries = map.entry(rule.position.to_ascii_lowercase()).or_default();
            if let Some(prev) = entries.iter_mut().find(|prev| prev.same_slot(&binding)) {
                *prev = binding;
            } else {
                entries.push(binding);
            }
        }
    }
    map
}

pub fn edit(
    layout: &str,
    layer: usize,
    position: &str,
    old: Option<&Binding>,
    new: Option<&Binding>,
) -> Result<String, String> {
    let name = LAYERS.get(layer).ok_or("Unknown layer.")?;
    let Some(slot) = old.or(new) else {
        return Ok(layout.to_owned());
    };
    let mut hits = Vec::new();
    let mut section = Some(0);
    let mut section_end = None;
    let mut macros = 0;
    let mut tokens = 0;
    let adding_macro = matches!(new, Some(Binding::Macro { .. }));
    for line in lines(layout) {
        if let Some(h) = header(line.code) {
            section = LAYERS.iter().position(|l| h.eq_ignore_ascii_case(l));
            if section == Some(layer) {
                section_end = Some(line.start + line.raw.len());
            }
            continue;
        }
        let active = section == Some(layer);
        if active && section_end.is_some() {
            section_end = Some(line.start + line.raw.len());
        }
        if !active && (!adding_macro || section.is_none()) {
            continue;
        }
        let Some(rule) = Rule::parse(line.code) else {
            continue;
        };
        if active
            && rule.position.eq_ignore_ascii_case(position)
            && let Some(binding) = rule.binding()
        {
            if slot.same_slot(&binding) {
                hits.push(line);
                continue;
            }
            if new.is_some_and(|b| b.same_slot(&binding)) {
                return Err("That trigger already has a binding. Edit it directly or choose another trigger.".into());
            }
        }
        if adding_macro && let Some(size) = rule.macro_size() {
            macros += 1;
            tokens += size;
        }
    }
    let mut records = Vec::new();
    if let Some(b) = new {
        if hits.is_empty() && section_end.is_none() {
            records.push(format!("<{name}>"));
        }
        records.push(b.record(position)?);
        if let Binding::Macro { actions, .. } = b {
            if macros >= 100 {
                return Err("A profile can have at most 100 macros.".into());
            }
            if tokens + actions.len() > 7200 {
                return Err("A profile can have at most 7,200 macro tokens.".into());
            }
        }
    }
    let keep_trigger = new.is_some_and(|b| slot.same_slot(b));
    Ok(rewrite(
        layout,
        &hits,
        section_end.unwrap_or(layout.len()),
        &records,
        keep_trigger,
    ))
}

struct Indicator {
    function: &'static str,
    color: [u8; 3],
    compact: bool,
}

fn indicator(mut code: &str, number: u8) -> Option<Indicator> {
    let id = square(&mut code)?;
    if !id.get(..3)?.eq_ignore_ascii_case("ind") || id[3..].parse::<u8>().ok()? != number {
        return None;
    }
    code = code.strip_prefix('>')?.trim_start();
    let function = square(&mut code)?;
    let function = [
        "caps", "nmlk", "sclk", "prof", "null", "layd", "layk", "lay1", "lay2", "lay3", "lay",
    ]
    .into_iter()
    .find(|f| f.eq_ignore_ascii_case(function))?;
    if function == "null" && code.is_empty() {
        return Some(Indicator {
            function,
            color: [0; 3],
            compact: false,
        });
    }
    let red = square(&mut code)?;
    let compact = red.len() == 9;
    let channels = if compact {
        [&red[..3], &red[3..6], &red[6..]]
    } else {
        [red, square(&mut code)?, square(&mut code)?]
    };
    if !code.is_empty()
        || channels
            .iter()
            .any(|s| s.len() > 3 || !s.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    let [r, g, b] = channels.map(str::parse::<u8>);
    Some(Indicator {
        function,
        color: [r.ok()?, g.ok()?, b.ok()?],
        compact,
    })
}

pub fn lights(text: &str, number: u8) -> Vec<Led> {
    let mut result = Vec::<Led>::new();
    for ind in lines(text).filter_map(|line| indicator(line.code, number)) {
        let function = if ind.function == "lay" {
            "lay3"
        } else {
            ind.function
        };
        if !function.starts_with("lay")
            || result
                .first()
                .is_some_and(|l| !l.function.starts_with("lay"))
        {
            result.clear();
        }
        if let Some(prev) = result.iter_mut().find(|l| l.function == function) {
            prev.color = ind.color;
        } else {
            result.push(Led {
                function: function.into(),
                color: ind.color,
            });
        }
    }
    result
}

pub fn set_lights(text: &str, number: u8, leds: &[Led]) -> String {
    let mut hits = Vec::new();
    let mut styles = Vec::new();
    let mut fn3 = "lay3";
    let mut bare_null = false;
    for line in lines(text) {
        if let Some(ind) = indicator(line.code, number) {
            if matches!(ind.function, "lay" | "lay3") {
                fn3 = ind.function;
            }
            if ind.function == "null" {
                bare_null = line.code.matches('[').count() == 2;
            }
            hits.push(line);
            styles.push(ind);
        }
    }
    let mut records = Vec::with_capacity(leds.len());
    for led in leds {
        let function = if matches!(led.function.as_str(), "lay" | "lay3") {
            fn3
        } else {
            &led.function
        };
        let style = styles
            .iter()
            .rev()
            .find(|i| i.function == function)
            .or_else(|| styles.last());
        let [r, g, b] = led.color;
        records.push(if function == "null" && bare_null {
            format!("[IND{number}]>[null]")
        } else if style.is_some_and(|i| i.compact) {
            format!("[IND{number}]>[{function}][{r:03}{g:03}{b:03}]")
        } else {
            format!("[IND{number}]>[{function}][{r:03}][{g:03}][{b:03}]")
        });
    }
    rewrite(text, &hits, text.len(), &records, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sequence(modifiers: &[&str], count: usize) -> Binding {
        Binding::Macro {
            modifiers: modifiers.iter().map(|s| s.to_string()).collect(),
            actions: vec!["a".into(); count],
        }
    }

    #[test]
    fn reset_removes_shadows_but_not_macros_comments_or_foreign_sections() {
        let original = "\u{feff}<BaSe>\r\n*[a]>[b]\r\n[A]>[c]\r\n{a}>{kp*}{int#}\r\n[a]>[x][T&H005][Y]\r\n[a]>[x][bad]\r\n<other>\r\n[a]>[z]";
        let current = bindings(original, 0);
        let tap = Binding::TapHold("x".into(), 5, "y".into());
        assert_eq!(current["a"][0], tap);
        let reset = edit(original, 0, "a", Some(&tap), None).unwrap();
        assert_eq!(
            reset,
            "\u{feff}<BaSe>\r\n*[a]>[b]\r\n{a}>{kp*}{int#}\r\n[a]>[x][bad]\r\n<other>\r\n[a]>[z]"
        );
    }

    #[test]
    fn macro_order_is_not_a_distinct_slot_and_collisions_fail() {
        let layout = "<base>\n{lctr}{rshf}{a}>{c}\n{A}{RSHF}{LCTR}>{s9} {X3}{-lshf}{d001}{+lshf}\n{a}>{b}\n[a]>[tab]";
        let map = bindings(layout, 0);
        let slots = &map["a"];
        assert_eq!(slots.len(), 3);
        let Binding::Macro { actions, .. } = &slots[0] else {
            panic!()
        };
        assert_eq!(actions, &["s9", "x3", "-lshf", "d001", "+lshf"]);
        assert!(edit(layout, 0, "a", Some(&slots[0]), Some(&sequence(&[], 1))).is_err());
        let replaced = edit(layout, 0, "a", None, Some(&sequence(&["lctr", "rshf"], 2))).unwrap();
        assert_eq!(
            replaced,
            "<base>\n{A}{RSHF}{LCTR}>{a}{a}\n{a}>{b}\n[a]>[tab]"
        );
        let moved = edit(
            layout,
            0,
            "a",
            Some(&slots[0]),
            Some(&sequence(&["ralt"], 2)),
        )
        .unwrap();
        assert_eq!(moved, "<base>\n{ralt}{a}>{a}{a}\n{a}>{b}\n[a]>[tab]");
    }

    #[test]
    fn preserves_whitespace_and_inserts_inside_the_requested_layer() {
        let original = "<base>\r\n  [CAPS] \t> [ esc ]  * note\r\n<keypad>";
        let changed = edit(
            original,
            0,
            "caps",
            None,
            Some(&Binding::Remap("tab".into())),
        )
        .unwrap();
        assert_eq!(
            changed,
            "<base>\r\n  [CAPS] \t> [ tab ]  * note\r\n<keypad>"
        );
        let added = edit(&changed, 0, "a", None, Some(&sequence(&[], 1))).unwrap();
        assert!(added.ends_with("\r\n{a}>{a}\r\n<keypad>"));
        let added = edit(
            &added,
            4,
            "a",
            None,
            Some(&Binding::TapHold("a".into(), 1, "lctr".into())),
        )
        .unwrap();
        assert!(added.ends_with("<keypad>\r\n<function3>\r\n[a]>[a][t&h001][lctr]"));
    }

    #[test]
    fn budgets_include_other_layers_but_exclude_the_replaced_macro() {
        let mut layout = String::from("<base>\n{a}>{b}\n<function1>\n");
        let actions = "{a}".repeat(300);
        for i in 1..=23 {
            writeln!(layout, "{{f{i}}}>{actions}").unwrap();
        }
        let full = edit(&layout, 0, "a", None, Some(&sequence(&[], 300))).unwrap();
        assert!(edit(&full, 0, "c", None, Some(&sequence(&[], 1))).is_err());
        assert!(edit("", 0, "c", None, Some(&sequence(&[], 301))).is_err());
        let mut hundred = String::new();
        for layer in LAYERS {
            writeln!(hundred, "<{layer}>").unwrap();
            for key in 'a'..='t' {
                writeln!(hundred, "{{{key}}}>{{b}}").unwrap();
            }
        }
        assert!(edit(&hundred, 0, "u", None, Some(&sequence(&[], 1))).is_err());
        assert!(
            edit(
                "",
                0,
                "a",
                None,
                Some(&Binding::TapHold("a".into(), 0, "b".into()))
            )
            .is_err()
        );
        let invalid_delay = Binding::Macro {
            modifiers: vec![],
            actions: vec!["d000".into()],
        };
        assert!(edit("", 0, "a", None, Some(&invalid_delay)).is_err());
    }

    #[test]
    fn indicator_formats_and_unknown_records_survive_color_edits() {
        let text = "[IND1]>[caps][000][000][255]\r\n[ind3]>[LAYD][000][001][002]\r\n[IND3]>[lay][002003004]\r\n[IND3]>[future][123456789]";
        let mut leds = lights(text, 3);
        assert_eq!(
            leds[1],
            Led {
                function: "lay3".into(),
                color: [2, 3, 4]
            }
        );
        leds[1].color = [9, 7, 255];
        assert_eq!(
            set_lights(text, 3, &leds),
            text.replace("002003004", "009007255")
        );
        let disabled = lights("[ind2]>[caps][255000000]\n[IND2]>[null]", 2);
        assert_eq!(
            disabled,
            [Led {
                function: "null".into(),
                color: [0; 3]
            }]
        );
        assert_eq!(set_lights("[IND2]>[null]", 2, &disabled), "[IND2]>[null]");
    }
}
