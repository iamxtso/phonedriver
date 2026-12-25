//! What `shell` does around the device's own shell: trimming output for an agent's context and recognising commands
//! that only read.

pub const DEFAULT_HEAD: usize = 40;
const LINE_CHARS: usize = 300;

pub struct Tidy {
    pub text: String,
    /// The lines of standard output that `text` holds.
    pub stdout: String,
    /// The lines of standard error that `text` holds.
    pub stderr: String,
    pub omitted: usize,
    /// How many lines `grep` was given and kept none of.
    pub missed: Option<usize>,
}

fn clean(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('[') => {
                for n in chars.by_ref() {
                    if ('\u{40}'..='\u{7e}').contains(&n) {
                        break;
                    }
                }
            }
            Some(']') => {
                while let Some(n) = chars.next() {
                    if n == '\u{7}' {
                        break;
                    }
                    if n == '\u{1b}' {
                        chars.next();
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    out
}

fn lines_of(raw: &str) -> Vec<String> {
    let cleaned = clean(raw);
    let mut lines: Vec<String> = cleaned
        .split('\n')
        .map(|l| {
            let l = l.trim_end_matches('\r');
            let l = l.rsplit('\r').next().unwrap_or(l);
            let l = l.trim_end();
            if l.chars().count() > LINE_CHARS {
                let cut: String = l.chars().take(LINE_CHARS).collect();
                format!("{cut}…")
            } else {
                l.to_string()
            }
        })
        .collect();
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines
}

pub fn matcher(grep: &str) -> impl Fn(&str) -> bool {
    let alternatives: Vec<String> = grep
        .split('|')
        .filter(|a| !a.is_empty())
        .map(str::to_lowercase)
        .collect();
    move |line: &str| {
        let line = line.to_lowercase();
        alternatives.iter().any(|a| line.contains(a.as_str()))
    }
}

/// Standard output, then standard error under a `stderr:` line, with ANSI codes and carriage returns removed, only
/// the lines containing one of the `|`-separated words of `grep` (ignoring case), and at most `head` lines
/// (0 keeps all). `omitted` counts the lines that did not fit.
pub fn tidy(stdout: &str, stderr: &str, grep: Option<&str>, head: usize) -> Tidy {
    let mut out = lines_of(stdout);
    let mut err = lines_of(stderr);
    let mut note = None;
    let mut missed = None;
    if let Some(g) = grep.filter(|g| !g.is_empty()) {
        let keep = matcher(g);
        let total = out.len() + err.len();
        out.retain(|l| keep(l));
        err.retain(|l| keep(l));
        if out.is_empty() && err.is_empty() && total > 0 {
            note = Some(format!("no line of {total} matches \"{g}\""));
            missed = Some(total);
        }
    }
    let room = if head > 0 { head } else { usize::MAX };
    let stdout = out[..out.len().min(room)].join("\n");
    let stderr = err[..err.len().min(room.saturating_sub(out.len() + 1))].join("\n");
    let mut all = out;
    if !err.is_empty() {
        all.push("stderr:".into());
        all.extend(err);
    }
    let mut omitted = 0;
    if head > 0 && all.len() > head {
        omitted = all.len() - head;
        all.truncate(head);
    }
    let mut text = all.join("\n");
    if omitted > 0 {
        text.push_str(&format!(
            "\n… {omitted} more lines (narrow it with grep, or set head to 0 for all)"
        ));
    }
    if let Some(n) = note {
        text = n;
    }
    Tidy {
        text,
        stdout,
        stderr,
        omitted,
        missed,
    }
}

/// The tags of the Android framework whose lines fill an app's log without saying anything about the app.
const FRAMEWORK_TAGS: &[&str] = &[
    "HWUI",
    "Surface",
    "InsetsController",
    "ImeTracker",
    "WindowOnBackDispatcher",
    "CompatChangeReporter",
    "ProfileInstaller",
    "libc",
    "GFXSTREAM",
    "GraphicsEnvironment",
    "nativeloader",
    "DisplayManager",
    "Zygote",
];

fn brief_tag(line: &str) -> Option<(char, &str)> {
    let (priority, rest) = line.split_once('/')?;
    let mut chars = priority.chars();
    let priority = chars.next().filter(|_| chars.next().is_none())?;
    let (tag, after) = rest.split_once('(')?;
    let (pid, _) = after.split_once("): ")?;
    pid.trim()
        .bytes()
        .all(|b| b.is_ascii_digit())
        .then_some((priority, tag.trim_end()))
}

/// An Android `brief` log without the lines the framework wrote below a warning (`I/HWUI`, `D/InsetsController`, the
/// runtime's own tag, ...), and how many they were. Lines of any other shape are kept.
pub fn without_framework(text: &str, package: &str) -> (String, usize) {
    let process = package
        .char_indices()
        .rev()
        .nth(14)
        .map_or(package, |(i, _)| &package[i..]);
    let mut left_out = 0;
    let kept: Vec<&str> = text
        .lines()
        .filter(|line| {
            let framework = brief_tag(line).is_some_and(|(priority, tag)| {
                matches!(priority, 'V' | 'D' | 'I')
                    && (FRAMEWORK_TAGS.contains(&tag) || tag.starts_with("VRI[") || tag == process)
            });
            left_out += usize::from(framework);
            !framework
        })
        .collect();
    (kept.join("\n"), left_out)
}

fn file_name(word: &str) -> &str {
    word.rsplit('/')
        .find(|part| !part.is_empty())
        .unwrap_or(word)
}

const WRAPPERS: &[&str] = &[
    "su", "sudo", "0", "2000", "root", "-c", "env", "nohup", "exec", "time", "busybox", "toybox",
    "sh", "bash", "xargs", "eval", "command", "nice",
];

const PM_READS: &[&str] = &[
    "list",
    "path",
    "dump",
    "resolve-activity",
    "get-install-location",
];

/// The words each part of the command runs, split the way a shell splits them: a quoted `|` or `;` is data, a `$(` or
/// a backtick starts a part of its own, even inside double quotes. `None` when the command cannot be split with
/// certainty (an unclosed quote, `$'…'`), or when a wrapper such as `sh -c` is given a quoted string that holds
/// shell syntax: the commands in it are not looked at.
fn read_segments(command: &str) -> Option<Vec<Vec<String>>> {
    #[derive(PartialEq)]
    enum Quote {
        Off,
        Single,
        Double,
    }
    fn syntax(c: char) -> bool {
        matches!(
            c,
            '|' | '&' | ';' | '<' | '>' | '(' | ')' | '$' | '`' | '\n'
        )
    }
    struct Split {
        parts: Vec<Vec<String>>,
        words: Vec<String>,
        word: String,
        open: bool,
        quoted_syntax: bool,
        unread: bool,
    }
    impl Split {
        fn end_word(&mut self) {
            if self.open {
                self.words.push(std::mem::take(&mut self.word));
                self.open = false;
            }
        }
        fn end_part(&mut self) {
            self.end_word();
            let mut words = std::mem::take(&mut self.words);
            let skip = words
                .iter()
                .take_while(|t| WRAPPERS.contains(&file_name(t)))
                .count();
            if skip > 0 && self.quoted_syntax {
                self.unread = true;
            }
            self.quoted_syntax = false;
            words.drain(..skip);
            if let Some(first) = words.first_mut() {
                *first = file_name(first).to_string();
                self.parts.push(words);
            }
        }
        fn push(&mut self, c: char, quoted: bool) {
            self.word.push(c);
            self.open = true;
            self.quoted_syntax |= quoted && syntax(c);
        }
    }
    let chars: Vec<char> = command.chars().collect();
    let mut split = Split {
        parts: Vec::new(),
        words: Vec::new(),
        word: String::new(),
        open: false,
        quoted_syntax: false,
        unread: false,
    };
    let mut quote = Quote::Off;
    let mut inside = 0usize;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        match quote {
            Quote::Single if c == '\'' => quote = Quote::Off,
            Quote::Single => split.push(c, true),
            Quote::Double => match c {
                '"' => quote = Quote::Off,
                '\\' => {
                    i += 1;
                    split.push(*chars.get(i)?, true);
                }
                '`' => split.end_part(),
                '$' if next == Some('(') => {
                    split.end_part();
                    inside += 1;
                    i += 1;
                }
                ')' if inside > 0 => {
                    split.end_part();
                    inside -= 1;
                }
                _ => split.push(c, true),
            },
            Quote::Off => match c {
                '\'' => {
                    quote = Quote::Single;
                    split.open = true;
                }
                '"' => {
                    quote = Quote::Double;
                    split.open = true;
                }
                '\\' => {
                    i += 1;
                    split.push(*chars.get(i)?, false);
                }
                '$' if matches!(next, Some('\'' | '"')) => return None,
                '$' if next == Some('(') => {
                    split.end_part();
                    i += 1;
                }
                '\n' | ';' | '&' | '|' | '(' | ')' | '`' => split.end_part(),
                c if c.is_whitespace() => split.end_word(),
                _ => split.push(c, false),
            },
        }
        i += 1;
    }
    if quote != Quote::Off {
        return None;
    }
    split.end_part();
    (!split.unread).then_some(split.parts)
}

/// True when every part of the command only reads state, so the screen cannot have changed and `shell` skips the
/// settle wait. A form that can write, set or run something else is not read-only, so `cmd`, `am`, `content`, `sed`,
/// `dumpsys`, `date`, `sort` and `find` are matched by what they are asked to do, not by their name.
pub fn only_reads(command: &str) -> bool {
    if command.contains('>') {
        return false;
    }
    let Some(parts) = read_segments(command) else {
        return false;
    };
    !parts.is_empty()
        && parts.iter().all(|w| {
            let second = w.get(1).map(String::as_str);
            let third = w.get(2).map(String::as_str);
            let has = |names: &[&str]| w[1..].iter().any(|t| names.contains(&t.as_str()));
            match w[0].as_str() {
                "echo" | "cat" | "ls" | "getprop" | "ps" | "id" | "whoami" | "uname" | "df"
                | "grep" | "head" | "tail" | "wc" | "stat" | "du" | "uptime" | "printenv"
                | "readlink" | "pidof" | "cut" | "true" | "sleep" => true,
                "dumpsys" => !has(&[
                    "set",
                    "unplug",
                    "reset",
                    "--reset",
                    "--enable",
                    "--disable",
                    "--write",
                    "force-idle",
                    "unforce",
                    "step",
                ]),
                "date" => w[1..]
                    .iter()
                    .all(|t| t.starts_with('+') || matches!(t.as_str(), "-u" | "-R")),
                "sort" => !w[1..]
                    .iter()
                    .any(|t| t == "--output" || t.starts_with("--output=") || short_flag(t, 'o')),
                "find" => {
                    !has(FIND_RUNS) && !has(&["-delete", "-fprint", "-fprint0", "-fprintf", "-fls"])
                }
                "defaults" => second == Some("read"),
                "settings" => matches!(second, Some("get" | "list")),
                "pm" => second.is_some_and(|s| PM_READS.contains(&s)),
                "cmd" => match (second, third) {
                    (Some("package"), Some(sub)) => PM_READS.contains(&sub),
                    (Some("appops"), Some("get")) => true,
                    _ => false,
                },
                "am" => {
                    second.is_some_and(|s| s.starts_with("get-"))
                        || (second == Some("stack") && third == Some("list") && w.len() == 3)
                }
                "content" => second == Some("query"),
                "sed" => sed_reads(&w[1..]),
                "logcat" => w.iter().any(|t| t == "-d"),
                "wm" => w.len() == 2 && matches!(second, Some("size" | "density")),
                _ => false,
            }
        })
}

fn short_flag(token: &str, flag: char) -> bool {
    token.starts_with('-') && !token.starts_with("--") && token.contains(flag)
}

/// `sed` with a script that prints or deletes and never writes: no `-i`, no `-f`, no `w`, `e` or `r`, only the
/// commands in `sed_script_reads`.
fn sed_reads(args: &[String]) -> bool {
    let mut scripts = Vec::new();
    let mut positional = Vec::new();
    let mut with_e = false;
    let mut args = args.iter();
    while let Some(a) = args.next() {
        match a.as_str() {
            "-e" => match args.next() {
                Some(script) => {
                    with_e = true;
                    scripts.push(script.as_str());
                }
                None => return false,
            },
            f if f.len() > 1
                && f.starts_with('-')
                && f[1..].chars().all(|c| matches!(c, 'n' | 'E' | 'r')) => {}
            f if f.starts_with('-') && f != "-" => return false,
            other => positional.push(other),
        }
    }
    if !with_e {
        match positional.first() {
            Some(script) => scripts.push(script),
            None => return false,
        }
    }
    scripts
        .iter()
        .all(|s| sed_script_reads(s, false) && sed_script_reads(s, true))
}

/// A sed script of addresses and the commands `p d D n N P h H g G x = q Q { } s y`, with the `s` flags
/// `g p i I m M` and a number. A delimiter inside `[...]` ends a pattern for some seds and not for others, so the
/// caller asks for both readings.
fn sed_script_reads(script: &str, brackets: bool) -> bool {
    let c: Vec<char> = script.chars().collect();
    let len = c.len();
    let skip_blank = |mut i: usize| {
        while i < len && matches!(c[i], ' ' | '\t') {
            i += 1;
        }
        i
    };
    let digits = |mut i: usize| {
        while i < len && c[i].is_ascii_digit() {
            i += 1;
        }
        i
    };
    let part = |from: usize, delim: char, brackets: bool| -> Option<usize> {
        let mut i = from;
        while i < len {
            match c[i] {
                '\\' => i += 2,
                '\n' => return None,
                d if d == delim => return Some(i + 1),
                '[' if brackets => {
                    let mut j = i + 1;
                    if c.get(j) == Some(&'^') {
                        j += 1;
                    }
                    if c.get(j) == Some(&']') {
                        j += 1;
                    }
                    while j < len && c[j] != ']' {
                        j += 1;
                    }
                    i = j + 1;
                }
                _ => i += 1,
            }
        }
        None
    };
    let delimiter = |i: usize| {
        c.get(i)
            .copied()
            .filter(|d| !d.is_alphanumeric() && !d.is_whitespace() && !matches!(d, '\\' | ';'))
    };
    let address = |i: usize, second: bool| -> Option<Option<usize>> {
        match c.get(i) {
            Some(d) if d.is_ascii_digit() => {
                let mut j = digits(i);
                if c.get(j) == Some(&'~') {
                    j = digits(j + 1);
                }
                Some(Some(j))
            }
            Some('+' | '~') if second => Some(Some(digits(i + 1))),
            Some('$') => Some(Some(i + 1)),
            Some(&lead @ ('/' | '\\')) => {
                let (delim, from) = if lead == '/' {
                    ('/', i + 1)
                } else {
                    (delimiter(i + 1)?, i + 2)
                };
                let mut j = part(from, delim, brackets)?;
                while matches!(c.get(j), Some('I' | 'M')) {
                    j += 1;
                }
                Some(Some(j))
            }
            _ => Some(None),
        }
    };
    let mut i = 0;
    let mut any = false;
    loop {
        while i < len && (c[i].is_whitespace() || c[i] == ';') {
            i += 1;
        }
        if i == len {
            return any;
        }
        match address(i, false) {
            None => return false,
            Some(Some(j)) => {
                i = skip_blank(j);
                if c.get(i) == Some(&',') {
                    i = skip_blank(i + 1);
                    match address(i, true) {
                        Some(Some(j)) => i = j,
                        _ => return false,
                    }
                }
            }
            Some(None) => {}
        }
        i = skip_blank(i);
        while c.get(i) == Some(&'!') {
            i = skip_blank(i + 1);
        }
        let Some(&command) = c.get(i) else {
            return false;
        };
        i += 1;
        match command {
            'p' | 'd' | 'D' | 'n' | 'N' | 'P' | 'h' | 'H' | 'g' | 'G' | 'x' | '=' | '}' => {}
            '{' => {
                any = true;
                continue;
            }
            'q' | 'Q' => i = digits(skip_blank(i)),
            's' => {
                let Some(delim) = delimiter(i) else {
                    return false;
                };
                let Some(j) = part(i + 1, delim, brackets) else {
                    return false;
                };
                let Some(mut j) = part(j, delim, false) else {
                    return false;
                };
                while j < len && c[j].is_alphanumeric() {
                    if !(c[j].is_ascii_digit() || matches!(c[j], 'g' | 'p' | 'i' | 'I' | 'm' | 'M'))
                    {
                        return false;
                    }
                    j += 1;
                }
                i = j;
            }
            'y' => {
                let Some(delim) = delimiter(i) else {
                    return false;
                };
                let Some(j) = part(i + 1, delim, false) else {
                    return false;
                };
                let Some(j) = part(j, delim, false) else {
                    return false;
                };
                i = j;
            }
            _ => return false,
        }
        any = true;
        i = skip_blank(i);
        if i < len && !matches!(c[i], ';' | '}' | '\n') {
            return false;
        }
    }
}

/// The `find` expressions that run another program on what it found.
const FIND_RUNS: &[&str] = &["-exec", "-execdir", "-ok", "-okdir"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_new_reading_forms_are_exact_and_their_writing_neighbours_still_settle() {
        for c in [
            "content query --uri content://settings/system",
            "cmd appops get com.example",
            "cmd package list packages -3",
            "cmd package resolve-activity --brief com.example",
            "am get-standby-bucket com.example",
            "am get-current-user",
            "am stack list",
            "sed -n '5,10p'",
            "dumpsys window | sed 's/a b/c/g'",
            "dumpsys window | sed -n -e '/a/,/b/{p}'",
            "sed -E 's#a|b#c#'",
            "sed '/x/!d'",
            "sed -n '$p'",
            "sed 'y/abc/xyz/'",
            "sed 2q",
            "sed p /sdcard/f",
            "date +%s",
            "dumpsys battery",
            "sort -n",
        ] {
            assert!(only_reads(c), "{c}");
        }
        for c in [
            "content insert --uri content://settings/system --bind name:s:x",
            "content delete --uri content://media/external/images/media",
            "content update --uri content://settings/system --bind value:s:1",
            "content call --uri content://settings --method PUT_system",
            "content",
            "cmd",
            "cmd appops set com.example RUN_ANY_IN_BACKGROUND deny",
            "cmd appops reset",
            "cmd package install-existing com.example",
            "cmd package uninstall com.example",
            "cmd package",
            "cmd notification post -t x tag hi",
            "am start -a android.settings.APPLICATION_DETAILS_SETTINGS -d package:x",
            "am force-stop com.example",
            "am broadcast -a x",
            "am set-standby-bucket com.example rare",
            "am stack start 0 -a x",
            "am stack",
            "am",
            "sed -i 's/a/b/' /sdcard/f",
            "sed -ni p /sdcard/f",
            "sed --in-place s/a/b/ /sdcard/f",
            "sed -s p /sdcard/a /sdcard/b",
            "sed -f /sdcard/script /sdcard/f",
            "sed -n 'w /sdcard/out'",
            "sed -n '/x/w /sdcard/out'",
            "sed 's/a/b/w /sdcard/out'",
            "sed 's/a/b/e'",
            "sed 's/a/b/ge'",
            "sed e",
            "sed 'e id'",
            "sed 'r /sdcard/f'",
            "sed 'a hi'",
            "sed",
            "sed 's/a/b'",
            "sed 's/[/]/x/'",
            "sed -n '/a/'",
            "sed ';;'",
            "sed 'b end'",
            "sed 'W /sdcard/o'",
            "dumpsys battery set level 5",
            "dumpsys battery unplug",
            "dumpsys battery reset",
            "dumpsys batterystats --reset",
            "dumpsys deviceidle force-idle",
            "date 120612002026",
            "date -s 20261206.120000",
            "sort -o /sdcard/x /sdcard/y",
            "sort -ro /sdcard/x /sdcard/y",
            "find /sdcard -fprint /sdcard/x",
            "find /sdcard -fls /sdcard/x",
            "awk 'BEGIN{system(\"input tap 1 1\")}'",
        ] {
            assert!(!only_reads(c), "{c}");
        }
    }
}
