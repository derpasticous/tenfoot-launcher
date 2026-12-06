//! Helpers shared by the Phase 0 spike programs.
//!
//! - [`Args`]: tiny command-line reader (`--name value`, `--flag`).
//! - [`Csv`]: a results file that is flushed after every row, so a crash or a
//!   pulled power cord keeps everything written so far.
//! - [`win`]: Windows window helpers (only on Windows).

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(windows)]
pub mod win;

/// Command-line arguments as a list of `--name value` pairs and bare flags.
pub struct Args {
    items: Vec<String>,
}

impl Args {
    pub fn from_env() -> Args {
        Args { items: std::env::args().skip(1).collect() }
    }

    pub fn from_vec(items: Vec<String>) -> Args {
        Args { items }
    }

    pub fn flag(&self, name: &str) -> bool {
        self.items.iter().any(|a| a == name)
    }

    /// The value after the first `name`, or after `name=`.
    pub fn value(&self, name: &str) -> Option<String> {
        self.values(name).into_iter().next()
    }

    /// Every value given for a repeatable option such as `--app`.
    pub fn values(&self, name: &str) -> Vec<String> {
        let prefix = format!("{name}=");
        let mut out = Vec::new();
        let mut iter = self.items.iter();
        while let Some(item) = iter.next() {
            if item == name {
                if let Some(v) = iter.next() {
                    out.push(v.clone());
                }
            } else if let Some(v) = item.strip_prefix(&prefix) {
                out.push(v.to_string());
            }
        }
        out
    }

    pub fn number<T: std::str::FromStr>(&self, name: &str, default: T) -> T {
        self.value(name).and_then(|v| v.parse().ok()).unwrap_or(default)
    }

    pub fn results_dir(&self) -> PathBuf {
        self.value("--results").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("results"))
    }
}

/// A CSV results file, flushed after every row.
pub struct Csv {
    file: File,
    pub path: PathBuf,
}

impl Csv {
    pub fn create(dir: &Path, name: &str, header: &[&str]) -> std::io::Result<Csv> {
        std::fs::create_dir_all(dir)?;
        let path = dir.join(name);
        let fresh = !path.exists();
        let mut file = OpenOptions::new().create(true).append(true).open(&path)?;
        if fresh {
            writeln!(file, "{}", header.join(","))?;
        }
        Ok(Csv { file, path })
    }

    pub fn row(&mut self, fields: &[String]) -> std::io::Result<()> {
        let line: Vec<String> = fields.iter().map(|f| escape(f)).collect();
        writeln!(self.file, "{}", line.join(","))?;
        self.file.flush()
    }
}

fn escape(field: &str) -> String {
    if field.contains([',', '"', '\n']) { format!("\"{}\"", field.replace('"', "\"\"")) } else { field.to_string() }
}

/// Seconds since 1970, for time stamps in results files.
pub fn unix_time() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Prints a clear "missing prerequisite" message in the shape every spike uses.
pub fn missing(what: &str, how_to_fix: &str) {
    eprintln!();
    eprintln!("MISSING: {what}");
    eprintln!("  How to fix: {how_to_fix}");
    eprintln!();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Args {
        Args::from_vec(list.iter().map(|s| s.to_string()).collect())
    }

    #[test]
    fn reads_values_flags_and_repeats() {
        let a = args(&["--runs", "5", "--app", "a=x", "--app=b=y", "--quiet"]);
        assert_eq!(a.number("--runs", 20), 5);
        assert_eq!(a.values("--app"), vec!["a=x".to_string(), "b=y".to_string()]);
        assert!(a.flag("--quiet"));
        assert!(!a.flag("--loud"));
        assert_eq!(a.number("--missing", 7), 7);
    }

    #[test]
    fn escapes_csv_fields() {
        assert_eq!(escape("plain"), "plain");
        assert_eq!(escape("a,b"), "\"a,b\"");
        assert_eq!(escape("say \"hi\""), "\"say \"\"hi\"\"\"");
    }
}
