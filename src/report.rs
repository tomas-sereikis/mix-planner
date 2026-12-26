//! What the user sends to the maker. Crashes: what went wrong is written down beside the mixes, and sent only when the user presses Send at the next start.
//! No names of tracks and no places of files are in it.
use std::backtrace::Backtrace;
use std::io::Write;
use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// A form of Google's that anybody may fill in: no account, no server of our own
const FORM: &str = "https://docs.google.com/forms/d/e/1FAIpQLSeGYE0mwonIyWbMS2V-ZtrX3QACy1A9V76VtVKG3bG7EHF90g/formResponse";
const FIELD: &str = "entry.1708238138";
const LONGEST: usize = 6000;

/// Of this run, and of the one before that ended badly
fn files(data: &Path) -> [PathBuf; 2] {
    [data.join("crash.txt"), data.join("crash-before.txt")]
}
/// Called first of all: from now on a crash is written down
pub fn watch(data: &Path) {
    let [now, before] = files(data);
    let _ = std::fs::rename(&now, before);
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        usual(info);
        let text = describe(info);
        // One panic may bring on another: the first one tells the most
        if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(&now) {
            let _ = file.write_all(text.as_bytes());
        }
    }));
}
/// The app was quit as it should be: what went wrong in the background did not stop it
pub fn quit_well(data: &Path) {
    let _ = std::fs::remove_file(&files(data)[0]);
}
/// Of the last run, if it crashed and nobody has answered yet
pub fn waiting(data: &Path) -> Option<String> {
    let text = std::fs::read_to_string(&files(data)[1]).ok()?;
    let end = text.char_indices().nth(LONGEST).map_or(text.len(), |(i, _)| i);
    Some(text[..end].trim().to_string()).filter(|t| !t.is_empty())
}
pub fn answered(data: &Path) {
    let _ = std::fs::remove_file(&files(data)[1]);
}

fn describe(info: &PanicHookInfo) -> String {
    let payload = info.payload();
    let said = payload.downcast_ref::<&str>().map(ToString::to_string).or_else(|| payload.downcast_ref::<String>().cloned()).unwrap_or_default();
    let place = info.location().map_or_else(String::new, |l| format!("{}:{}", short(l.file()), l.line()));
    let calls = Backtrace::force_capture().to_string();
    format!("{}\n{place}: {}\n{}\n", about(), plain(&said), names(&calls))
}
/// The end of a path of the source: the rest is of the computer it was built on
fn short(file: &str) -> String {
    let parts: Vec<&str> = file.split('/').collect();
    parts[parts.len().saturating_sub(3)..].join("/")
}
/// Errors may quote a file or a title: from there on it is left out
fn plain(said: &str) -> String {
    let end = said.find(['"', '/', '“', '\n']).unwrap_or(said.len());
    said[..end].chars().take(200).collect()
}
/// The functions that led there, ours and of the window, without the machinery of the panic itself
fn names(calls: &str) -> String {
    let name = |line: &str| line.trim().split_once(": ").filter(|(n, _)| n.parse::<u32>().is_ok()).map(|(_, name)| name.to_string());
    let ours = |n: &String| (n.contains("mix_planner") || n.contains("gpui")) && !n.contains("mix_planner::report");
    calls.lines().filter_map(name).filter(ours).take(25).map(|n| format!("  {n}\n")).collect()
}
fn system() -> String {
    let about = std::fs::read_to_string("/System/Library/CoreServices/SystemVersion.plist").unwrap_or_default();
    let version = about.split_once("<key>ProductVersion</key>").and_then(|(_, rest)| rest.split_once("<string>")?.1.split_once("</string>"));
    version.map_or_else(|| "?".into(), |(v, _)| v.to_string())
}

/// What is told with a wish or a question
pub fn about() -> String {
    format!("Mix Planner {}, macOS {}, {}", env!("CARGO_PKG_VERSION"), system(), std::env::consts::ARCH)
}

/// Sends it, with what the user wrote. Takes a while
pub fn send(note: &str, report: &str) -> Result<(), String> {
    // Another place for trying it out
    let to = std::env::var("MIXPLANNER_REPORTS").unwrap_or_else(|_| FORM.into());
    let gone = |e: std::io::Error| format!("The report could not be sent: {e}");
    let curl = ["--silent", "--fail", "--max-time", "20", "--output", "/dev/null", "--data-urlencode", &format!("{FIELD}@-"), &to].map(String::from);
    let mut curl = Command::new("/usr/bin/curl").args(curl).stdin(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(gone)?;
    let text = if note.trim().is_empty() { report.to_string() } else { format!("“{}”\n\n{report}", note.trim()) };
    if let Some(mut into) = curl.stdin.take() {
        into.write_all(text.as_bytes()).map_err(gone)?;
    }
    curl.wait().map_err(gone)?.success().then_some(()).ok_or_else(|| "The report could not be sent. Is the internet there?".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crash_is_kept_until_it_is_answered_and_names_no_files() {
        let data = std::env::temp_dir().join(format!("mix-planner-report-{}", std::process::id()));
        std::fs::create_dir_all(&data).unwrap();
        let usual = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| ()));
        watch(&data);
        assert!(waiting(&data).is_none());
        let _ = std::thread::spawn(|| panic!("Cannot read {:?} at all", "/Users/me/Music/Secret - Song.wav")).join();
        std::panic::set_hook(usual);
        // The next start
        std::fs::rename(&files(&data)[0], &files(&data)[1]).unwrap();
        let text = waiting(&data).unwrap();
        assert!(text.contains("src/report.rs:") && text.contains("Cannot read") && text.contains(env!("CARGO_PKG_VERSION")), "{text}");
        assert!(!text.contains("Secret") && !text.contains("/Users"), "{text}");
        answered(&data);
        assert!(waiting(&data).is_none());
        std::fs::write(&files(&data)[0], "x").unwrap();
        quit_well(&data);
        assert!(!files(&data)[0].exists());
        std::fs::remove_dir_all(data).unwrap();
    }
}
