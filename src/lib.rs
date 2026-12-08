//! SigmaOS-translations — gettext .po catalog parser and coverage
//! analysis. Inspired by GNU gettext and Weblate conventions:
//! msgid/msgstr pairs, fuzzy flags, plural forms, contexts,
//! obsolete entries (#~), and header metadata.

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub msgid: String,
    pub msgid_plural: Option<String>,
    pub msgstr: Vec<String>, // [0]=singular, [1..]=plurals
    pub msgctxt: Option<String>,
    pub references: Vec<String>, // "file:line" comments
    pub translator_comments: Vec<String>,
    pub flags: Vec<String>, // fuzzy, c-format...
    pub obsolete: bool,     // #~ entries
}

impl Entry {
    pub fn is_fuzzy(&self) -> bool {
        self.flags.iter().any(|f| f == "fuzzy")
    }
    pub fn is_translated(&self) -> bool {
        !self.msgstr.is_empty() && !self.msgstr[0].is_empty() && !self.is_fuzzy()
    }
}

#[derive(Debug, Default)]
pub struct Catalog {
    pub entries: Vec<Entry>,
    pub header: BTreeMap<String, String>,
}

impl Catalog {
    pub fn len(&self) -> usize {
        self.entries.iter().filter(|e| !e.obsolete).count()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// Translation coverage: translated / total non-obsolete.
    pub fn coverage(&self) -> (usize, usize) {
        let active: Vec<&Entry> = self.entries.iter().filter(|e| !e.obsolete).collect();
        let done = active.iter().filter(|e| e.is_translated()).count();
        (done, active.len())
    }
    /// Fuzzy entries needing review.
    pub fn fuzzy(&self) -> Vec<&Entry> {
        self.entries
            .iter()
            .filter(|e| !e.obsolete && e.is_fuzzy())
            .collect()
    }
    /// Untranslated entries.
    pub fn untranslated(&self) -> Vec<&Entry> {
        self.entries
            .iter()
            .filter(|e| !e.obsolete && !e.is_translated())
            .collect()
    }
    /// Lookup by msgid (first non-obsolete match).
    pub fn lookup(&self, msgid: &str) -> Option<&Entry> {
        self.entries
            .iter()
            .find(|e| !e.obsolete && e.msgid == msgid)
    }
}

fn unquote(s: &str) -> String {
    let s = s.trim();
    if s.starts_with('"') && s.ends_with('"') && s.len() >= 2 {
        s[1..s.len() - 1].to_string()
    } else {
        s.to_string()
    }
}

/// Unescape C-style sequences in quoted strings.
fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some('\\') => out.push('\\'),
                Some('"') => out.push('"'),
                Some('\'') => out.push('\''),
                Some('0') => out.push('\0'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Which string a continuation line ("...") appends to.
#[derive(Clone, Copy, PartialEq)]
enum StrTarget {
    Msgid,
    MsgidPlural,
    Msgctxt,
    Msgstr(usize),
}

/// Parse a .po file into a Catalog.
#[allow(unused_assignments)] // flush! macro resets flags mid-parse
pub fn parse(text: &str) -> Catalog {
    let mut cat = Catalog::default();
    let mut cur = Entry {
        msgid: String::new(),
        msgid_plural: None,
        msgstr: vec![],
        msgctxt: None,
        references: vec![],
        translator_comments: vec![],
        flags: vec![],
        obsolete: false,
    };
    let mut have_entry = false;
    let mut target: Option<StrTarget> = None;
    let mut refs: Vec<String> = Vec::new();
    let mut trans: Vec<String> = Vec::new();
    let mut flags: Vec<String> = Vec::new();

    macro_rules! flush {
        () => {
            if have_entry {
                cur.references = std::mem::take(&mut refs);
                cur.translator_comments = std::mem::take(&mut trans);
                cur.flags = std::mem::take(&mut flags);
                cat.entries.push(std::mem::replace(
                    &mut cur,
                    Entry {
                        msgid: String::new(),
                        msgid_plural: None,
                        msgstr: vec![],
                        msgctxt: None,
                        references: vec![],
                        translator_comments: vec![],
                        flags: vec![],
                        obsolete: false,
                    },
                ));
                have_entry = false;
                target = None;
            }
        };
    }

    for raw in text.lines() {
        let t = raw.trim();
        if t.is_empty() {
            flush!();
            continue;
        }

        // obsolete entry lines start with "#~"
        let (obsolete_line, body) = if let Some(b) = t.strip_prefix("#~") {
            (true, b.trim())
        } else {
            (false, t)
        };

        if body.starts_with('#') {
            let rest = body.strip_prefix('#').unwrap().trim_start();
            if let Some(fstr) = rest.strip_prefix(',') {
                for f in fstr.split(',') {
                    let f = f.trim();
                    if !f.is_empty() {
                        flags.push(f.to_string());
                    }
                }
            } else if let Some(r) = rest.strip_prefix(':') {
                for tok in r.split_whitespace() {
                    if !tok.is_empty() {
                        refs.push(tok.to_string());
                    }
                }
            } else if let Some(r) = rest.strip_prefix('.') {
                trans.push(format!(".{}", r.trim_start()));
            } else if let Some(r) = rest.strip_prefix('|') {
                trans.push(format!("|{}", r.trim_start()));
            } else {
                trans.push(rest.to_string());
            }
            continue;
        }

        // continuation string line: just "..."
        if let Some(frag) = body.strip_prefix('"') {
            if let Some(inner) = frag.strip_suffix('"') {
                let s = unescape(inner);
                match target {
                    Some(StrTarget::Msgid) => cur.msgid.push_str(&s),
                    Some(StrTarget::MsgidPlural) => {
                        if let Some(p) = cur.msgid_plural.as_mut() {
                            p.push_str(&s);
                        }
                    }
                    Some(StrTarget::Msgctxt) => {
                        if let Some(c) = cur.msgctxt.as_mut() {
                            c.push_str(&s);
                        }
                    }
                    Some(StrTarget::Msgstr(i)) if i < cur.msgstr.len() => {
                        cur.msgstr[i].push_str(&s)
                    }
                    _ => {}
                }
                continue;
            }
        }

        if let Some(v) = body.strip_prefix("msgctxt ") {
            flush!();
            cur.msgctxt = Some(unescape(&unquote(v)));
            target = Some(StrTarget::Msgctxt);
            have_entry = true;
        } else if let Some(v) = body.strip_prefix("msgid_plural ") {
            cur.msgid_plural = Some(unescape(&unquote(v)));
            target = Some(StrTarget::MsgidPlural);
            have_entry = true;
        } else if let Some(v) = body.strip_prefix("msgid ") {
            if have_entry && !cur.msgid.is_empty() {
                flush!();
            }
            cur.msgid = unescape(&unquote(v));
            cur.obsolete = obsolete_line;
            target = Some(StrTarget::Msgid);
            have_entry = true;
        } else if let Some(v) = body.strip_prefix("msgstr[") {
            if let Some(end) = v.find(']') {
                if let Ok(idx) = v[..end].trim().parse::<usize>() {
                    while cur.msgstr.len() <= idx {
                        cur.msgstr.push(String::new());
                    }
                    cur.msgstr[idx] = unescape(&unquote(v[end + 1..].trim()));
                    target = Some(StrTarget::Msgstr(idx));
                    have_entry = true;
                }
            }
        } else if let Some(v) = body.strip_prefix("msgstr ") {
            if cur.msgstr.is_empty() {
                cur.msgstr.push(String::new());
            }
            cur.msgstr[0] = unescape(&unquote(v));
            target = Some(StrTarget::Msgstr(0));
            have_entry = true;
        }
        if obsolete_line {
            cur.obsolete = true;
        }
    }
    flush!();
    let _ = have_entry;
    cat
}

/// Parse .po header entry (msgid "") into metadata map.
pub fn parse_header(cat: &Catalog) -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    if let Some(e) = cat
        .entries
        .iter()
        .find(|e| e.msgid.is_empty() && !e.obsolete)
    {
        for line in e.msgstr[0].lines() {
            if let Some((k, v)) = line.split_once(':') {
                m.insert(k.trim().to_string(), v.trim().to_string());
            }
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    const PO: &str = "# German translations\n\
# Translators: Team\n\
msgid \"\"\nmsgstr \"\"\n\"Project-Id-Version: demo 1.0\\n\"\n\"Content-Type: text/plain; charset=UTF-8\\n\"\n\n\
#. extracted comment\n\
#: src/main.c:10\n\
#, fuzzy\n\
msgid \"Hello\"\nmsgstr \"Hallo\"\n\n\
msgid \"File %d of %d\"\nmsgstr[0] \"Datei %d von %d\"\nmsgstr[1] \"Dateien %d von %d\"\n\n\
msgctxt \"menu\"\nmsgid \"Open\"\nmsgstr \"Öffnen\"\n\n\
#~ msgid \"Old string\"\n#~ msgstr \"Alter Text\"\n";

    #[test]
    fn parses_entries() {
        let c = parse(PO);
        assert!(c.len() >= 4);
        let hello = c.lookup("Hello").unwrap();
        assert_eq!(hello.msgstr[0], "Hallo");
        assert!(hello.is_fuzzy());
        assert_eq!(hello.references, vec!["src/main.c:10"]);
    }

    #[test]
    fn plurals_and_context() {
        let c = parse(PO);
        let plural = c.entries.iter().find(|e| e.msgid.contains("File")).unwrap();
        assert_eq!(plural.msgstr.len(), 2);
        let open = c.entries.iter().find(|e| e.msgid == "Open").unwrap();
        assert_eq!(open.msgctxt.as_deref(), Some("menu"));
        assert_eq!(open.msgstr[0], "Öffnen");
    }

    #[test]
    fn obsolete_marked() {
        let c = parse(PO);
        assert!(c
            .entries
            .iter()
            .any(|e| e.obsolete && e.msgid == "Old string"));
        assert!(c.lookup("Old string").is_none());
    }

    #[test]
    fn header_meta() {
        let c = parse(PO);
        let h = parse_header(&c);
        assert_eq!(
            h.get("Project-Id-Version").map(String::as_str),
            Some("demo 1.0")
        );
    }

    #[test]
    fn coverage() {
        let c = parse(PO);
        let (done, total) = c.coverage();
        assert!(total > 0);
        assert!(done <= total);
    }
}
