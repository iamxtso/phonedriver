//! Source Sight (decisions D332 and D333): the file and line in the app's own code that made an element, as a
//! framework's debug build reports it. A location is shown only when the app said it: an element's id names the
//! widget that carries it, or its label is the text of the app's own widgets made at one place. Never a guess.

use std::collections::HashMap;
use std::fmt;
use std::path::Path;
use std::time::Instant;

use crate::element::Element;
use crate::geometry::Rect;
use crate::render::Rendered;

/// How far a measured view may differ from an element's bounds, in points, and still be the same view.
const BOUNDS_SLACK: f32 = 1.5;

/// What the app's own code made on the screen now, read from a framework's debug build.
#[derive(Clone, PartialEq)]
pub struct Sight {
    /// The build, in words: `Flutter debug build`.
    pub framework: String,
    /// The app's package root on the machine that built it, with `/` between folders. It is never shown: a path in
    /// a reply is relative to the folder the command runs in, or to this root.
    pub root: String,
    /// The widgets made by files under `root`, parents before their children.
    pub made: Vec<Made>,
    /// Something the read could not do that a person should know, ended on the closing line.
    pub note: Option<String>,
}

/// The build machine's folders hold a person's user name, so they stay out of every debug print and trace.
impl fmt::Debug for Sight {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sight")
            .field("framework", &self.framework)
            .field("made", &self.made.len())
            .finish_non_exhaustive()
    }
}

/// One widget the app's code made.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Made {
    /// Its type: `ElevatedButton`, `Text`, `Semantics`.
    pub widget: String,
    /// The file that made it, relative to the package root: `lib/main.dart`.
    pub file: String,
    pub line: u32,
    pub column: u32,
    /// The nearest widget above it that the app's code also made, as an index into `Sight::made`.
    pub parent: Option<usize>,
    /// A text widget's text.
    pub text: Option<String>,
    /// The identifier a semantics widget gives what is under it (`Semantics(identifier: 'b1')`).
    pub identifier: Option<String>,
    /// Where the view that shows the text is on screen, when the build can measure it.
    pub bounds: Option<Rect>,
    /// This entry is the element's own view (one an Android layout declares), so its id or its label names it
    /// directly. A Flutter widget entry is part of a tree and is found through its parents.
    pub exact: bool,
    /// The few attributes of a layout element that an accessibility fix reads, as the layout wrote them:
    /// `layout_width` `24dp`, `contentDescription` `Share`.
    pub attrs: Vec<(String, String)>,
}

/// Where one element was made.
#[derive(Debug, Clone, PartialEq)]
pub struct Spot {
    /// The file as a person opens it from the folder the command runs in.
    pub path: String,
    pub line: u32,
    pub column: u32,
    pub widget: String,
    /// The line of the text widget that gives its label, when that is another line of the same file.
    pub label_line: Option<u32>,
}

/// Why an element has no location, when it has a label or an id to look for.
#[derive(Debug, Clone, PartialEq)]
pub enum Unplaced {
    /// No widget of the app's own code has the element's id or text.
    NotMade,
    /// The app's widgets that carry the element's text were made in this many places.
    Places(usize),
}

impl Sight {
    fn below(&self, top: usize) -> impl Iterator<Item = usize> + '_ {
        (top + 1..self.made.len()).take_while(move |&i| self.descends(i, top))
    }

    /// Whether `i` is under `top`. A parent comes before its child, so the walk only goes back and always ends,
    /// whatever a reader sent.
    fn descends(&self, mut i: usize, top: usize) -> bool {
        while let Some(p) = self.made[i].parent.filter(|&p| p < i) {
            if p == top {
                return true;
            }
            i = p;
        }
        false
    }

    /// The widget that made `e`: by its id and then by its label.
    pub fn locate(&self, e: &Element) -> Result<(usize, Option<usize>), Unplaced> {
        if self.made.iter().any(|m| m.exact) {
            return self.locate_exact(e).map(|i| (i, None));
        }
        let label = e.label.as_deref().map(str::trim).filter(|l| !l.is_empty());
        if let Some(id) = e.id.as_deref().map(short_id).filter(|id| !id.is_empty()) {
            let carriers: Vec<usize> = (0..self.made.len())
                .filter(|&i| self.made[i].identifier.as_deref() == Some(id))
                .collect();
            if let [one] = carriers[..]
                && let Some(made) = self.below(one).next()
            {
                let text = label.and_then(|l| {
                    std::iter::once(made)
                        .chain(self.below(made))
                        .find(|&i| self.made[i].text.as_deref().map(str::trim) == Some(l))
                });
                return Ok((made, text));
            }
        }
        let Some(label) = label else {
            return Err(Unplaced::NotMade);
        };
        let texts: Vec<usize> = (0..self.made.len())
            .filter(|&i| self.made[i].text.as_deref().map(str::trim) == Some(label))
            .collect();
        let mut places: Vec<(&str, u32, u32)> = texts
            .iter()
            .map(|&i| {
                (
                    self.made[i].file.as_str(),
                    self.made[i].line,
                    self.made[i].column,
                )
            })
            .collect();
        places.sort_unstable();
        places.dedup();
        match places.len() {
            0 => Err(Unplaced::NotMade),
            1 => Ok((texts[0], None)),
            n => self.by_bounds(&texts, e).ok_or(Unplaced::Places(n)),
        }
    }

    /// The entry for `e` among the entries that are views themselves: by its id, else by its text when the element
    /// or the view has no id; an id declared more than once is told apart by the text. Several entries at one line
    /// are that line; several lines are none.
    pub(crate) fn locate_exact(&self, e: &Element) -> Result<usize, Unplaced> {
        let label = e.label.as_deref().map(str::trim).filter(|l| !l.is_empty());
        let id = e.id.as_deref().map(short_id).filter(|id| !id.is_empty());
        let labelled = |m: &Made| label.is_some() && m.text.as_deref().map(str::trim) == label;
        let said = |m: &Made| labelled(m) && (id.is_none() || m.identifier.is_none());
        let keep = |f: &dyn Fn(&Made) -> bool| -> Vec<usize> {
            (0..self.made.len())
                .filter(|&i| self.made[i].exact && f(&self.made[i]))
                .collect()
        };
        let mut found = match id {
            Some(id) => keep(&|m| m.identifier.as_deref() == Some(id)),
            None => Vec::new(),
        };
        if found.is_empty() {
            found = keep(&said);
        }
        if self.places(&found) > 1 {
            let narrow: Vec<usize> = found
                .iter()
                .copied()
                .filter(|&i| labelled(&self.made[i]))
                .collect();
            if !narrow.is_empty() {
                found = narrow;
            }
        }
        match self.places(&found) {
            0 => Err(Unplaced::NotMade),
            1 => Ok(found[0]),
            n => Err(Unplaced::Places(n)),
        }
    }

    fn places(&self, v: &[usize]) -> usize {
        let mut p: Vec<(&str, u32)> = v
            .iter()
            .map(|&i| (self.made[i].file.as_str(), self.made[i].line))
            .collect();
        p.sort_unstable();
        p.dedup();
        p.len()
    }

    /// The one place among `texts` whose view is where `e` is, when the build measured the views.
    fn by_bounds(&self, texts: &[usize], e: &Element) -> Option<(usize, Option<usize>)> {
        let same = |b: &Rect| near(b, &e.bounds);
        let here: Vec<usize> = texts
            .iter()
            .copied()
            .filter(|&i| self.made[i].bounds.as_ref().is_some_and(same))
            .collect();
        let first = *here.first()?;
        let at = |i: usize| (&self.made[i].file, self.made[i].line, self.made[i].column);
        here.iter()
            .all(|&i| at(i) == at(first))
            .then_some((first, None))
    }

    /// Where `e` was made, its file shown from `folder` when the file is there.
    pub fn spot(&self, e: &Element, folder: Option<&Path>) -> Result<Spot, Unplaced> {
        let (made, text) = self.locate(e)?;
        let m = &self.made[made];
        let label_line = text
            .map(|t| &self.made[t])
            .filter(|t| t.file == m.file && t.line != m.line)
            .map(|t| t.line);
        Ok(Spot {
            path: self.shown(&m.file, folder),
            line: m.line,
            column: m.column,
            widget: m.widget.clone(),
            label_line,
        })
    }

    /// For an Android app, whose layout files are named by their place in the package (`res/layout/shop.xml`):
    /// each file found once under `folder` gets its path from there and its line moves to where the tag begins, a
    /// file found nowhere under it is a library's and not the app's, so its entries go, and a file found twice keeps
    /// its name. A folder that holds none of the files is not the project, and nothing changes.
    pub fn placed(mut self, folder: Option<&Path>) -> Sight {
        let Some(folder) = folder.filter(|_| self.root.is_empty()) else {
            return self;
        };
        let mut wanted: Vec<String> = self
            .made
            .iter()
            .filter(|m| m.exact)
            .map(|m| m.file.clone())
            .collect();
        wanted.sort_unstable();
        wanted.dedup();
        let found = under(folder, &wanted);
        if found.values().all(Vec::is_empty) {
            return self;
        }
        let kept: Vec<bool> = self
            .made
            .iter()
            .map(|m| !m.exact || found.get(&m.file).is_some_and(|f| !f.is_empty()))
            .collect();
        self.keep(&kept);
        let mut texts: HashMap<String, Option<String>> = HashMap::new();
        for m in &mut self.made {
            if let Some([one]) = found.get(&m.file).map(Vec::as_slice) {
                m.file = one.clone();
                let src = texts
                    .entry(one.clone())
                    .or_insert_with(|| std::fs::read_to_string(folder.join(one)).ok());
                if m.exact
                    && let Some(src) = src
                {
                    m.line = tag_start(src, m.line);
                }
            }
        }
        self
    }

    /// Keeps the entries `kept` marks, each under its nearest kept parent.
    fn keep(&mut self, kept: &[bool]) {
        let mut at = vec![None; self.made.len()];
        let mut n = 0;
        for (i, &k) in kept.iter().enumerate() {
            if k {
                at[i] = Some(n);
                n += 1;
            }
        }
        let up: Vec<Option<usize>> = self.made.iter().map(|m| m.parent).collect();
        for (i, m) in self.made.iter_mut().enumerate() {
            let mut p = up[i].filter(|&p| p < i);
            m.parent = loop {
                match p {
                    Some(q) if at[q].is_some() => break at[q],
                    Some(q) => p = up[q].filter(|&r| r < q),
                    None => break None,
                }
            };
        }
        let mut i = 0;
        self.made.retain(|_| {
            i += 1;
            kept[i - 1]
        });
    }

    /// `file` relative to `folder` when it is under it and there, else relative to the package root.
    pub fn shown(&self, file: &str, folder: Option<&Path>) -> String {
        let whole = format!("{}/{file}", self.root.trim_end_matches('/'));
        let Some(folder) = folder else {
            return file.to_string();
        };
        let base = folder.to_string_lossy().replace('\\', "/");
        let base = base.trim_end_matches('/');
        let under = whole
            .strip_prefix(base)
            .or_else(|| {
                (whole.len() >= base.len() && whole[..base.len()].eq_ignore_ascii_case(base))
                    .then(|| &whole[base.len()..])
            })
            .and_then(|rest| rest.strip_prefix('/'));
        match under {
            Some(rel) if !base.is_empty() && folder.join(rel).is_file() => rel.to_string(),
            _ => file.to_string(),
        }
    }
}

const SKIPPED: [&str; 9] = [
    "build",
    "target",
    ".git",
    ".gradle",
    ".idea",
    "node_modules",
    "Pods",
    ".dart_tool",
    ".cxx",
];

/// For each wanted file (a name or a path ending in one), the paths under `folder` that are it, from `folder`.
fn under(folder: &Path, wanted: &[String]) -> std::collections::HashMap<String, Vec<String>> {
    let mut found: std::collections::HashMap<String, Vec<String>> =
        wanted.iter().map(|w| (w.clone(), Vec::new())).collect();
    let mut todo = vec![(folder.to_path_buf(), String::new(), 0)];
    let mut seen = 0;
    while let Some((dir, rel, depth)) = todo.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            seen += 1;
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = if rel.is_empty() {
                name.clone()
            } else {
                format!("{rel}/{name}")
            };
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                if depth < 14 && seen < 200_000 && !SKIPPED.contains(&name.as_str()) {
                    todo.push((entry.path(), path, depth + 1));
                }
            } else {
                for w in wanted {
                    if path == *w || path.ends_with(&format!("/{w}")) {
                        found.entry(w.clone()).or_default().push(path.clone());
                    }
                }
            }
        }
    }
    found
}

/// The compiled XML keeps the line a start tag ends on; the tag begins on the nearest line above that opens one.
fn tag_start(src: &str, line: u32) -> u32 {
    let lines: Vec<&str> = src.lines().collect();
    let mut at = line as usize;
    if at == 0 || at > lines.len() {
        return line;
    }
    while at > 1 {
        let t = lines[at - 1].trim_start();
        if t.starts_with('<')
            && !t.starts_with("</")
            && !t.starts_with("<!--")
            && !t.starts_with("<?")
        {
            break;
        }
        at -= 1;
    }
    at as u32
}

fn near(a: &Rect, b: &Rect) -> bool {
    [(a.x, b.x), (a.y, b.y), (a.w, b.w), (a.h, b.h)]
        .iter()
        .all(|(a, b)| (a - b).abs() <= BOUNDS_SLACK)
}

/// The part of an Android resource name after `:id/`: Flutter gives a semantics identifier as the whole name.
fn short_id(id: &str) -> &str {
    id.split_once(":id/").map_or(id, |(_, name)| name)
}

impl Spot {
    /// `lib/main.dart:118:11  ElevatedButton (label at :121)`, as `where` prints it.
    pub fn line(&self) -> String {
        let mut s = match self.column {
            0 => format!("{}:{}  {}", self.path, self.line, self.widget),
            c => format!("{}:{}:{c}  {}", self.path, self.line, self.widget),
        };
        if let Some(l) = self.label_line {
            s.push_str(&format!(" (label at :{l})"));
        }
        s
    }
}

/// A snapshot's text with `  ← lib/main.dart:118` after each element line whose element has a location, and the
/// closing line that says how many have one: `source: Flutter debug build, 9 of 13 elements`. `None` once `until` has
/// passed: each element is matched against every call, and matching that went on past its limit would keep a core
/// busy after the snapshot has answered (decision D899).
pub fn annotate(
    text: &str,
    rendered: &Rendered,
    sight: &Sight,
    folder: Option<&Path>,
    until: Instant,
) -> Option<String> {
    let mut out = String::with_capacity(text.len() + 256);
    let (mut lines, mut placed) = (0, 0);
    for (n, line) in text.split('\n').enumerate() {
        if Instant::now() >= until {
            return None;
        }
        if n > 0 {
            out.push('\n');
        }
        out.push_str(line);
        let Some(e) = element_of(line, rendered) else {
            continue;
        };
        lines += 1;
        if let Ok(spot) = sight.spot(e, folder) {
            placed += 1;
            out.push_str(&format!("  ← {}:{}", spot.path, spot.line));
        }
    }
    out.push_str(&format!(
        "\nsource: {}, {placed} of {lines} elements",
        sight.framework
    ));
    if let Some(note) = &sight.note {
        out.push_str(&format!("; {note}"));
    }
    Some(out)
}

/// The element whose line this is: the line's first word is its ref.
fn element_of<'a>(line: &str, rendered: &'a Rendered) -> Option<&'a Element> {
    let word = line.trim_start().split(' ').next()?;
    let n: u32 = word.strip_prefix("@e")?.parse().ok()?;
    rendered
        .elements
        .iter()
        .find(|e| e.r#ref == crate::element::Ref(n))
}
