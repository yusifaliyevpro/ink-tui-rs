//! What the environment says about the terminal: color support and CI detection.

use std::env;
use std::io::{IsTerminal, stdout};

use crate::text::color::ColorLevel;

/// Port of the `supports-color` version bundled with `chalk` 6.
pub fn detect_color_level() -> ColorLevel {
    let level =
        detect(&|name| env::var(name).ok(), &env::args().skip(1).collect::<Vec<_>>(), stdout().is_terminal());
    match level {
        0 => ColorLevel::None,
        1 => ColorLevel::Basic,
        2 => ColorLevel::Ansi256,
        _ => ColorLevel::TrueColor,
    }
}

fn detect(var: &dyn Fn(&str) -> Option<String>, args: &[String], is_terminal: bool) -> u8 {
    let has = |name: &str| var(name).is_some();
    let flag = |names: &[&str]| {
        args.iter()
            .take_while(|arg| *arg != "--")
            .any(|arg| arg.strip_prefix("--").is_some_and(|arg| names.contains(&arg)))
    };

    let forced = var("FORCE_COLOR");
    let forced_level = forced
        .as_deref()
        .filter(|value| !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit()))
        .map(|value| value.parse::<u32>().map_or(3, |level| level.min(3) as u8));
    let forced = match forced.as_deref() {
        Some("false") => Some(0),
        Some("true" | "") => Some(1),
        _ => forced_level,
    };
    let forced = forced.or_else(|| {
        if flag(&["no-color", "no-colors", "color=false", "color=never"]) {
            Some(0)
        } else if flag(&["color", "colors", "color=true", "color=always"]) {
            Some(1)
        } else {
            None
        }
    });

    if forced == Some(0) {
        return 0;
    }
    if flag(&["color=16m", "color=full", "color=truecolor"]) {
        return 3;
    }
    if flag(&["color=256"]) {
        return 2;
    }
    if let Some(level) = forced_level {
        return level;
    }
    if has("TF_BUILD") && has("AGENT_NAME") {
        return 1;
    }
    if !is_terminal && forced.is_none() {
        return 0;
    }

    let min = forced.unwrap_or(0);
    let term = var("TERM").unwrap_or_default();
    if term == "dumb" {
        return min;
    }
    if cfg!(windows) {
        // Every Windows version Rust supports has a console with full color.
        return 3;
    }
    if has("CI") {
        if ["GITHUB_ACTIONS", "GITEA_ACTIONS", "CIRCLECI"].into_iter().any(has) {
            return 3;
        }
        let is_known = ["TRAVIS", "APPVEYOR", "GITLAB_CI", "BUILDKITE", "DRONE"].into_iter().any(has)
            || var("CI_NAME").as_deref() == Some("codeship");
        return if is_known { 1 } else { min };
    }
    if let Some(version) = var("TEAMCITY_VERSION") {
        return u8::from(is_modern_teamcity(&version));
    }
    if var("COLORTERM").as_deref() == Some("truecolor")
        || matches!(term.as_str(), "xterm-kitty" | "xterm-ghostty" | "wezterm")
    {
        return 3;
    }
    match var("TERM_PROGRAM").as_deref() {
        Some("iTerm.app") => {
            let version = var("TERM_PROGRAM_VERSION").unwrap_or_default();
            let major = version.split('.').next().and_then(|major| major.parse::<u32>().ok());
            return if major.is_some_and(|major| major >= 3) { 3 } else { 2 };
        }
        Some("Apple_Terminal") => return 2,
        _ => {}
    }
    let term = term.to_ascii_lowercase();
    if term.ends_with("-256") || term.ends_with("-256color") {
        return 2;
    }
    let is_color_terminal = ["screen", "xterm", "vt100", "vt220", "rxvt"].iter().any(|t| term.starts_with(t))
        || ["color", "ansi", "cygwin", "linux"].iter().any(|t| term.contains(t));
    if is_color_terminal || has("COLORTERM") { 1 } else { min }
}

/// TeamCity 9.1 and later.
fn is_modern_teamcity(version: &str) -> bool {
    let mut parts = version.split('.');
    let (Some(major), Some(minor)) = (parts.next(), parts.next()) else { return false };
    let is_number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !is_number(major) {
        return false;
    }
    major.len() >= 2
        || (major == "9" && parts.next().is_some() && is_number(minor) && minor.parse::<u32>() != Ok(0))
}

/// Whether an environment variable is set to `true`.
pub fn flag(name: &str) -> bool {
    env::var(name).is_ok_and(|value| value == "true")
}

/// Port of `is-in-ci`.
pub fn is_in_ci() -> bool {
    ["CI", "CONTINUOUS_INTEGRATION"]
        .into_iter()
        .any(|name| env::var(name).is_ok_and(|value| value != "0" && value != "false"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level(vars: &[(&str, &str)], args: &[&str], is_terminal: bool) -> u8 {
        let args: Vec<String> = args.iter().map(ToString::to_string).collect();
        let var = |name: &str| vars.iter().find(|(n, _)| *n == name).map(|(_, v)| (*v).to_owned());
        detect(&var, &args, is_terminal)
    }

    #[test]
    fn force_color_wins_over_detection() {
        assert_eq!(level(&[("FORCE_COLOR", "0")], &[], true), 0);
        assert_eq!(level(&[("FORCE_COLOR", "false")], &[], true), 0);
        assert_eq!(level(&[("FORCE_COLOR", "2")], &[], false), 2);
        assert_eq!(level(&[("FORCE_COLOR", "9")], &[], false), 3);
    }

    #[test]
    fn pipes_have_no_color_unless_forced() {
        assert_eq!(level(&[("TERM", "xterm-256color")], &[], false), 0);
        assert!(level(&[("FORCE_COLOR", "true"), ("TERM", "xterm-256color")], &[], false) >= 1);
    }

    #[test]
    fn flags_before_the_terminator_count() {
        assert_eq!(level(&[], &["--no-color"], true), 0);
        assert_eq!(level(&[], &["--color=256"], true), 2);
        assert_eq!(level(&[], &["--", "--color=256"], false), 0);
    }

    #[test]
    fn dumb_terminals_have_no_color() {
        assert_eq!(level(&[("TERM", "dumb")], &[], true), 0);
    }

    #[test]
    fn teamcity_supports_color_from_9_1() {
        assert!(is_modern_teamcity("9.1.0"));
        assert!(is_modern_teamcity("2023.05"));
        assert!(!is_modern_teamcity("9.0.5"));
        assert!(!is_modern_teamcity("8.1"));
    }
}
