use sigmaos_translations::*;
use std::collections::BTreeMap;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut files: Vec<String> = Vec::new();
    for a in &args[1..] {
        if std::path::Path::new(a).is_dir() {
            if let Ok(rd) = std::fs::read_dir(a) {
                for e in rd.flatten() {
                    let p = e.path();
                    if p.extension().is_some_and(|x| x == "po") {
                        files.push(p.to_string_lossy().to_string());
                    }
                }
            }
        } else {
            files.push(a.clone());
        }
    }
    if files.is_empty() {
        // auto-discover common locale dirs
        for base in ["/usr/share/locale", "/usr/share/i18n"] {
            if let Ok(rd) = std::fs::read_dir(base) {
                for loc in rd.flatten() {
                    let d = loc.path();
                    if let Ok(sub) = std::fs::read_dir(&d) {
                        for e in sub.flatten() {
                            let p = e.path();
                            if p.extension().is_some_and(|x| x == "po") {
                                files.push(p.to_string_lossy().to_string());
                            }
                        }
                    }
                }
            }
        }
    }
    files.sort();
    files.dedup();
    if files.is_empty() {
        println!("no .po files found");
        return;
    }
    let mut langs: BTreeMap<String, (usize, usize, usize)> = BTreeMap::new(); // (translated,total,fuzzy)
    for f in files.iter().take(500) {
        let Ok(t) = std::fs::read_to_string(f) else {
            continue;
        };
        let c = parse(&t);
        let (done, total) = c.coverage();
        let lang = std::path::Path::new(f)
            .parent()
            .and_then(|p| p.file_name())
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "?".into());
        let e = langs.entry(lang).or_default();
        e.0 += done;
        e.1 += total;
        e.2 += c.fuzzy().len();
    }
    println!("translation catalogs: {}", files.len());
    for (l, (d, t, fz)) in langs.iter().take(20) {
        let pct = if *t > 0 {
            *d as f64 / *t as f64 * 100.0
        } else {
            0.0
        };
        println!("  {l}: {d}/{t} ({pct:.0}%) fuzzy={fz}");
    }
}
