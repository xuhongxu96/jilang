//! Finds the font files of a video: local ones in the content folder, Google
//! ones in a cache that is filled on first use.

use std::{
    collections::HashSet,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context, Result, ensure};
use serde_json::Value;

use crate::{
    cache,
    fonts::{FontFile, unicode_ranges},
    spec::{Font, FontSource},
};

/// Google serves woff2 files only to browsers it recognizes.
const USER_AGENT: &str =
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 Chrome/130.0 Safari/537.36";

/// Every character in the resolved video; decides which slices are needed.
pub fn characters(value: &Value) -> HashSet<char> {
    fn walk(value: &Value, out: &mut HashSet<char>) {
        match value {
            Value::String(s) => out.extend(s.chars()),
            Value::Array(items) => items.iter().for_each(|v| walk(v, out)),
            Value::Object(entries) => entries.values().for_each(|v| walk(v, out)),
            _ => {}
        }
    }
    // Uppercased text needs its capitals too.
    let mut out: HashSet<char> = (' '..='~').collect();
    walk(value, &mut out);
    out
}

pub fn fonts(fonts: &[Font], used: &HashSet<char>, public_dir: &Path, dir: &Path) -> Result<Vec<FontFile>> {
    cache::tidy(dir);
    let mut files = Vec::new();
    for font in fonts {
        match &font.source {
            FontSource::File { file, weight, style } => files.push(FontFile {
                family: font.family.clone(),
                data: fs::read(public_dir.join(file))
                    .with_context(|| format!("cannot read font \"{file}\""))?,
                weight: weight.as_deref().and_then(|w| w.parse().ok()).unwrap_or(400),
                italic: style.as_deref() == Some("italic"),
                ranges: Vec::new(),
            }),
            FontSource::Google { name, weights } => {
                google(name, weights.as_deref(), used, dir, &font.family, &mut files)
                    .with_context(|| format!("Google font \"{name}\""))?;
            }
        }
    }
    Ok(files)
}

struct Slice {
    url: String,
    weight: i32,
    ranges: Vec<(u32, u32)>,
}

fn google(
    name: &str,
    weights: Option<&[String]>,
    used: &HashSet<char>,
    dir: &Path,
    family: &str,
    files: &mut Vec<FontFile>,
) -> Result<()> {
    fs::create_dir_all(dir)?;
    let family_name = name.replace(' ', "+");
    let all = ["100", "200", "300", "400", "500", "600", "700", "800", "900"].map(String::from);
    let mut wanted = weights.unwrap_or(&all).to_vec();
    wanted.sort();
    let url = format!("https://fonts.googleapis.com/css2?family={family_name}:wght@{}", wanted.join(";"));
    let css = fetch(&[url], dir)?.remove(0);
    let slices: Vec<Slice> = parse(&fs::read_to_string(css)?)
        .into_iter()
        .filter(|s| used.iter().any(|c| s.ranges.iter().any(|(a, b)| (*a..=*b).contains(&(*c as u32)))))
        .collect();
    let urls: Vec<String> = slices.iter().map(|s| s.url.clone()).collect();
    for (slice, path) in slices.into_iter().zip(fetch(&urls, dir)?) {
        files.push(FontFile {
            family: family.to_owned(),
            data: fs::read(path)?,
            weight: slice.weight,
            italic: false,
            ranges: slice.ranges,
        });
    }
    Ok(())
}

fn parse(css: &str) -> Vec<Slice> {
    css.split("@font-face")
        .skip(1)
        .filter_map(|block| {
            let value = |key: &str| {
                let rest = &block[block.find(&format!("{key}:"))? + key.len() + 1..];
                Some(rest[..rest.find([';', '}'])?].trim())
            };
            let source = value("src")?;
            let start = source.find("url(")? + 4;
            Some(Slice {
                url: source[start..start + source[start..].find(')')?].to_owned(),
                weight: value("font-weight")?.parse().ok()?,
                ranges: value("unicode-range").map(unicode_ranges).unwrap_or_default(),
            })
        })
        .collect()
}

/// Local copies of `urls`; downloads what is missing.
fn fetch(urls: &[String], dir: &Path) -> Result<Vec<PathBuf>> {
    let paths: Vec<PathBuf> = urls
        .iter()
        .map(|url| {
            let mut hash = DefaultHasher::new();
            url.hash(&mut hash);
            dir.join(format!("{:016x}", hash.finish()))
        })
        .collect();
    let mut missing: Vec<_> = urls.iter().zip(&paths).filter(|(_, path)| !path.exists()).collect();
    missing.sort();
    missing.dedup();
    paths.iter().for_each(|path| cache::touch(path));
    if missing.is_empty() {
        return Ok(paths);
    }
    let mut curl = Command::new("curl");
    curl.args(["--fail", "--silent", "--show-error", "--parallel", "--user-agent", USER_AGENT]);
    for (url, path) in &missing {
        curl.arg(url).arg("--output").arg(path.with_extension("part"));
    }
    ensure!(
        curl.status()?.success(),
        "download failed; check the network connection, the font's name and its \"weights\""
    );
    for (_, path) in &missing {
        fs::rename(path.with_extension("part"), path)?;
    }
    Ok(paths)
}
