//! KB360 SmartSet action tokens. Physical key positions are separate (see board).
use std::sync::LazyLock;

pub const MODIFIERS: [&str; 8] = [
    "lctr", "lshf", "lalt", "lwin", "rctr", "rshf", "ralt", "rwin",
];
pub const GROUPS: [&str; 9] = [
    "Common",
    "Typing",
    "Modifiers",
    "Navigation",
    "Media",
    "Layers",
    "Function",
    "Keypad",
    "Mouse",
];

pub struct Action {
    pub token: &'static str,
    pub label: &'static str,
    pub group: &'static str,
}

pub static ACTIONS: LazyLock<Vec<Action>> = LazyLock::new(|| {
    let mut actions = Vec::new();
    let mut group = |name, data: &'static str| {
        for entry in data.split('|') {
            let (token, label) = entry.split_once(':').unwrap_or((entry, entry));
            actions.push(Action {
                token,
                label,
                group: name,
            });
        }
    };
    group(
        "Common",
        "esc:Escape|bspc:Backspace|tab:Tab|ent:Enter|spc:Space|del:Delete|caps:Caps Lock|null:Disable key",
    );
    group(
        "Modifiers",
        "lctr:Left Ctrl|rctr:Right Ctrl|lshf:Left Shift|rshf:Right Shift|lalt:Left Alt|ralt:Right Alt|lwin:Left Super|rwin:Right Super|hypr:Hyper|meh:Meh|caxx:Ctrl + Alt|cxwx:Ctrl + Super|cxxs:Ctrl + Shift|xawx:Alt + Super|xaxs:Alt + Shift|xxws:Super + Shift|caws:Ctrl Alt Super Shift|xaws:Ctrl Alt Super|cxws:Ctrl Super Shift|caxs:Ctrl Alt Shift|cawx:Alt Super Shift",
    );
    group(
        "Navigation",
        "left:Left arrow|rght:Right arrow|up:Up arrow|down:Down arrow|home:Home|end:End|pgup:Page Up|pgdn:Page Down|ins:Insert|prnt:Print Screen|sclk:Scroll Lock|paus:Pause|app:Menu",
    );
    group(
        "Media",
        "plpa:Play / pause|mute:Mute|vol+:Volume up|vol-:Volume down|prev:Previous track|next:Next track|stop:Stop|mmut:Mute mic|play:Play|cpau:Media pause|fwrd:Fast forward|rewd:Rewind|recr:Record|ejct:Eject|ranp:Shuffle|plsk:Play / skip|calc:Calculator",
    );
    group(
        "Layers",
        "defs:Hold Base|deft:Toggle Base|keys:Hold Keypad|keyt:Toggle Keypad|fn1s:Hold Fn 1|fn1t:Toggle Fn 1|fn2s:Hold Fn 2|fn2t:Toggle Fn 2|fn3s:Hold Fn 3|fn3t:Toggle Fn 3|pro0:Profile 0|pro1:Profile 1|pro2:Profile 2|pro3:Profile 3|pro4:Profile 4|pro5:Profile 5|pro6:Profile 6|pro7:Profile 7|pro8:Profile 8|pro9:Profile 9|ledt:Toggle LEDs|led+:Brighter LEDs|led-:Dimmer LEDs|mstp:Stop macros|ss:SmartSet",
    );
    group(
        "Function",
        "f1|f2|f3|f4|f5|f6|f7|f8|f9|f10|f11|f12|f13|f14|f15|f16|f17|f18|f19|f20|f21|f22|f23|f24",
    );
    group(
        "Typing",
        "a|b|c|d|e|f|g|h|i|j|k|l|m|n|o|p|q|r|s|t|u|v|w|x|y|z|1|2|3|4|5|6|7|8|9|0|hyph:-  Hyphen|eql:=  Equals|obrk:[  Open bracket|cbrk:]  Close bracket|bsls:\\  Backslash|scol:;  Semicolon|apos:'  Apostrophe|grav:`  Grave|comm:,  Comma|perd:.  Period|fsls:/  Slash",
    );
    group(
        "Keypad",
        "nmlk:Num Lock|kp0|kp1|kp2|kp3|kp4|kp5|kp6|kp7|kp8|kp9|kp/|kp*|kp-|kp+|kp=|kp.|kpen:Keypad Enter",
    );
    group(
        "Mouse",
        "lmou:Left click|rmou:Right click|mmou:Middle click|4mou:Button 4|5mou:Button 5|sumo:Scroll up|sdmo:Scroll down|moul:Move left|mour:Move right|mouu:Move up|moud:Move down",
    );
    actions
});

pub fn name(token: &str) -> String {
    match ACTIONS.iter().find(|a| a.token == token) {
        Some(a) if a.label != token => a.label.into(),
        _ => token.to_ascii_uppercase(),
    }
}

pub fn cap(token: &str) -> String {
    match token {
        "hyph" => "-",
        "eql" => "=",
        "obrk" => "[",
        "cbrk" => "]",
        "bsls" => "\\",
        "scol" => ";",
        "apos" => "'",
        "grav" => "`",
        "comm" => ",",
        "perd" => ".",
        "fsls" => "/",
        "lshf" | "rshf" => "Shift",
        "lctr" | "rctr" => "Ctrl",
        "lwin" | "rwin" => "Super",
        "lalt" | "ralt" => "Alt",
        "lfn" | "rfn" | "fn1s" => "Fn",
        "fn2s" => "Fn 2",
        "fn3s" => "Fn 3",
        "kp" | "keyt" => "Kp",
        "deft" => "Base",
        "left" => "←",
        "rght" => "→",
        "up" => "↑",
        "down" => "↓",
        "caps" => "Caps",
        "bspc" => "Bksp",
        "ent" => "Enter",
        "spc" => "Space",
        "pgup" => "PgUp",
        "pgdn" => "PgDn",
        "esc" => "Esc",
        "tab" => "Tab",
        "home" => "Home",
        "end" => "End",
        "del" => "Del",
        "ss" => "Set",
        "pedl" => "Pedal",
        "null" => "Off",
        "nmlk" => "Num",
        "kpen" => "KpEnt",
        "plpa" => "Play",
        "mute" => "Mute",
        _ => return token.to_ascii_uppercase(),
    }
    .into()
}

pub fn default_action(pos: &str, layer: usize) -> &str {
    if layer >= 2 {
        match pos {
            "eql" => return "f1",
            "1" => return "f2",
            "2" => return "f3",
            "3" => return "f4",
            "4" => return "f5",
            "5" => return "f6",
            "6" => return "f7",
            "7" => return "f8",
            "8" => return "f9",
            "9" => return "f10",
            "0" => return "f11",
            "hyph" => return "f12",
            _ => (),
        }
    }
    if layer == 1 {
        match pos {
            "kp" => return "deft",
            "7" => return "nmlk",
            "8" => return "kp=",
            "9" => return "kp/",
            "0" => return "kp*",
            "u" => return "kp7",
            "i" => return "kp8",
            "o" => return "kp9",
            "p" => return "kp-",
            "j" => return "kp4",
            "k" => return "kp5",
            "l" => return "kp6",
            "scol" => return "kp+",
            "m" => return "kp1",
            "comm" => return "kp2",
            "perd" => return "kp3",
            "fsls" => return "kpen",
            "obrk" => return "kp.",
            "spc" => return "kp0",
            _ => (),
        }
    }
    match pos {
        "kp" => "keyt",
        "lfn" | "rfn" => "fn1s",
        "hk1" | "hk2" | "hk3" | "hk4" | "pedl" => "null",
        _ => pos,
    }
}

/// Translate US keyboard text to macro tokens, explicitly releasing Shift.
pub fn text_tokens(text: &str) -> Result<Vec<String>, String> {
    const PLAIN: &str = "1234567890-=[]\\;'`,./";
    const SHIFT: &str = "!@#$%^&*()_+{}|:\"~<>?";
    let mut out = Vec::new();
    for c in text.chars() {
        let shifted = c.is_ascii_uppercase() || SHIFT.contains(c);
        let key = SHIFT
            .find(c)
            .map_or(c.to_ascii_lowercase(), |i| PLAIN.as_bytes()[i] as char);
        let token = match key {
            'a'..='z' | '0'..='9' => key.to_string(),
            ' ' => "spc".into(),
            '\n' => "ent".into(),
            '\t' => "tab".into(),
            _ => ACTIONS
                .iter()
                .find(|a| a.group == "Typing" && a.label.starts_with(key))
                .ok_or_else(|| format!("{c:?} is not a US keyboard character."))?
                .token
                .into(),
        };
        if shifted {
            out.push("-lshf".into());
        }
        out.push(token);
        if shifted {
            out.push("+lshf".into());
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn translated_text_preserves_case_and_symbols() {
        assert_eq!(
            text_tokens("Hi!\n_").unwrap(),
            [
                "-lshf", "h", "+lshf", "i", "-lshf", "1", "+lshf", "ent", "-lshf", "hyph", "+lshf"
            ]
        );
        assert!(text_tokens("é").is_err());
    }
}
