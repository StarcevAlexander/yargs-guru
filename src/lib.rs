//! Yargs-style command-line argument parsing for Rust: positional
//! arguments, options with short/long aliases, boolean flags with implicit
//! values, defaults, typed numbers, `--` terminator, usage text and
//! subcommand routing. Zero dependencies.
//!
//! ```rust,ignore
//! use yargs_guru::Parser;
//!
//! let parser = Parser::new()
//!     .describe("port", "TCP port to listen on")
//!     .number("port")
//!     .default("port", "8080")
//!     .boolean("verbose");
//!
//! let matches = parser.parse(vec![
//!     "app".to_string(),
//!     "--port".to_string(),
//!     "9000".to_string(),
//!     "--verbose".to_string(),
//!     "file.txt".to_string(),
//! ]).unwrap();
//! assert_eq!(matches.get("port"), Some("9000"));
//! assert!(matches.flag("verbose"));
//! assert_eq!(matches.positionals(), &["file.txt"]);
//! ```

use std::collections::BTreeMap;
use std::fmt;

/// The parsed result: option values plus positional arguments.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Matches {
    values: BTreeMap<String, String>,
    positionals: Vec<String>,
}

impl Matches {
    /// The value of an option, as set on the command line or by default.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.values.get(name).map(String::as_str)
    }

    /// The option parsed as a number.
    pub fn number(&self, name: &str) -> Option<f64> {
        self.get(name).and_then(|value| value.parse().ok())
    }

    /// Whether a boolean flag is present and truthy.
    pub fn flag(&self, name: &str) -> bool {
        self.get(name).map(|value| value == "true").unwrap_or(false)
    }

    /// Positional arguments in order of appearance.
    pub fn positionals(&self) -> &[String] {
        &self.positionals
    }
}

/// Why parsing failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// An option was given without its value.
    MissingValue(String),
    /// A `number`-declared option got a non-numeric value.
    NotANumber(String),
    /// An option that was never declared was given.
    UnknownOption(String),
    /// The `demand` count of positionals was not met.
    MissingPositional(usize),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::MissingValue(name) => write!(f, "option --{name} needs a value"),
            ParseError::NotANumber(name) => write!(f, "option --{name} must be a number"),
            ParseError::UnknownOption(name) => write!(f, "unknown option --{name}"),
            ParseError::MissingPositional(expected) => {
                write!(
                    f,
                    "not enough arguments: expected at least {expected} positional"
                )
            }
        }
    }
}

impl std::error::Error for ParseError {}

/// One declared option: aliases, value kind, default and help text.
#[derive(Debug, Clone, PartialEq)]
struct OptionSpec {
    canonical: String,
    aliases: Vec<String>,
    kind: Kind,
    default: Option<String>,
    describe: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Value,
    Boolean,
    Number,
}

/// The parser builder: declare options, demand positionals, print usage.
#[derive(Debug, Clone, Default)]
pub struct Parser {
    options: Vec<OptionSpec>,
    demanded: usize,
    script_name: String,
    usage_text: Option<String>,
    subcommands: Vec<String>,
}

impl Parser {
    /// An empty parser.
    pub fn new() -> Self {
        <Self as Default>::default()
    }

    /// Program name used in the usage line.
    pub fn script_name(mut self, name: impl Into<String>) -> Self {
        self.script_name = name.into();
        self
    }

    /// Declares a value-taking option.
    pub fn option(mut self, name: impl Into<String>) -> Self {
        self.push_option(name.into(), Kind::Value);
        self
    }

    /// Declares a boolean flag; `--flag` implies `true` and `--no-flag`
    /// implies `false`.
    pub fn boolean(mut self, name: impl Into<String>) -> Self {
        let canonical = name.into();
        self.options.push(OptionSpec {
            canonical: canonical.clone(),
            aliases: vec![format!("no-{canonical}")],
            kind: Kind::Boolean,
            default: None,
            describe: None,
        });
        self
    }

    /// Declares an option whose value must parse as a number.
    pub fn number(mut self, name: impl Into<String>) -> Self {
        self.push_option(name.into(), Kind::Number);
        self
    }

    /// Adds a short or long alias for an option; the option itself is
    /// auto-created when not declared yet.
    pub fn alias(mut self, name: impl Into<String>, alias: impl Into<String>) -> Self {
        let name = name.into();
        let alias = alias.into();
        match self.options.iter_mut().find(|spec| spec.canonical == name) {
            Some(spec) => spec.aliases.push(alias),
            None => self.options.push(OptionSpec {
                canonical: name,
                aliases: vec![alias],
                kind: Kind::Value,
                default: None,
                describe: None,
            }),
        }
        self
    }

    /// Sets the default value of an option; the option is auto-created
    /// when not declared yet.
    pub fn default(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        let name = name.into();
        match self.options.iter_mut().find(|spec| spec.canonical == name) {
            Some(spec) => spec.default = Some(value.into()),
            None => self.options.push(OptionSpec {
                canonical: name,
                aliases: Vec::new(),
                kind: Kind::Value,
                default: Some(value.into()),
                describe: None,
            }),
        }
        self
    }

    /// Sets the help text of an option; the option is auto-created when
    /// not declared yet.
    pub fn describe(mut self, name: impl Into<String>, text: impl Into<String>) -> Self {
        let name = name.into();
        match self.options.iter_mut().find(|spec| spec.canonical == name) {
            Some(spec) => spec.describe = Some(text.into()),
            None => self.options.push(OptionSpec {
                canonical: name,
                aliases: Vec::new(),
                kind: Kind::Value,
                default: None,
                describe: Some(text.into()),
            }),
        }
        self
    }

    /// Requires at least `count` positional arguments.
    pub fn demand(mut self, count: usize) -> Self {
        self.demanded = count;
        self
    }

    /// Registers known subcommand names for `route`.
    pub fn command(mut self, name: impl Into<String>) -> Self {
        self.subcommands.push(name.into());
        self
    }

    /// Overrides the usage line shown by `render_usage`.
    pub fn usage(mut self, text: impl Into<String>) -> Self {
        self.usage_text = Some(text.into());
        self
    }

    fn push_option(&mut self, name: String, kind: Kind) {
        if let Some(spec) = self.options.iter_mut().find(|spec| spec.canonical == name) {
            spec.kind = kind;
        } else {
            self.options.push(OptionSpec {
                canonical: name,
                aliases: Vec::new(),
                kind,
                default: None,
                describe: None,
            });
        }
    }

    fn looks_like_option(&self, token: &str) -> bool {
        token.starts_with('-')
            && token.len() > 1
            && token != "--"
            && self.spec_for(token.trim_start_matches('-')).is_some()
    }

    fn spec_for(&self, token: &str) -> Option<&OptionSpec> {
        self.options
            .iter()
            .find(|spec| spec.canonical == token || spec.aliases.iter().any(|alias| alias == token))
    }

    /// Parses `argv` (including argv[0]); returns matches or the first error.
    pub fn parse(&self, argv: Vec<String>) -> Result<Matches, ParseError> {
        let mut values: BTreeMap<String, String> = BTreeMap::new();
        let mut positionals: Vec<String> = Vec::new();
        let mut args = argv.into_iter().skip(1).peekable();
        let mut after_dash_dash = false;

        while let Some(arg) = args.next() {
            if after_dash_dash {
                positionals.push(arg);
                continue;
            }
            if arg == "--" {
                after_dash_dash = true;
                continue;
            }
            if arg.starts_with('-') && arg.len() > 1 {
                if let Some(name) = arg.strip_prefix("--no-")
                    && self.spec_for(name).map(|spec| spec.kind) == Some(Kind::Boolean)
                {
                    values.insert(name.to_string(), "false".to_string());
                    continue;
                }
                let stripped = arg.trim_start_matches('-');
                let (name, inline) = match stripped.split_once('=') {
                    Some((name, value)) => (name.to_string(), Some(value.to_string())),
                    None => (stripped.to_string(), None),
                };
                let Some(spec) = self.spec_for(&name) else {
                    return Err(ParseError::UnknownOption(name));
                };
                let canonical = spec.canonical.clone();
                match spec.kind {
                    Kind::Boolean => {
                        values.insert(canonical, "true".to_string());
                    }
                    Kind::Value | Kind::Number => {
                        let raw = if let Some(inline) = inline {
                            inline
                        } else {
                            match args.peek() {
                                Some(next) if !self.looks_like_option(next) => args.next().unwrap(),
                                _ => return Err(ParseError::MissingValue(name)),
                            }
                        };
                        if spec.kind == Kind::Number && raw.parse::<f64>().is_err() {
                            return Err(ParseError::NotANumber(name));
                        }
                        values.insert(canonical, raw);
                    }
                }
                continue;
            }
            positionals.push(arg);
        }

        for spec in &self.options {
            if let Some(default) = &spec.default
                && !values.contains_key(&spec.canonical)
            {
                values.insert(spec.canonical.clone(), default.clone());
            }
        }

        if positionals.len() < self.demanded {
            return Err(ParseError::MissingPositional(self.demanded));
        }

        Ok(Matches {
            values,
            positionals,
        })
    }

    /// The first registered subcommand found among the positionals.
    pub fn route<'a>(&'a self, matches: &'a Matches) -> Option<&'a str> {
        matches
            .positionals()
            .first()
            .map(String::as_str)
            .filter(|first| self.subcommands.iter().any(|name| name == first))
    }

    /// The usage text: the override or the generated default.
    pub fn render_usage(&self) -> String {
        if let Some(text) = &self.usage_text {
            return text.clone();
        }
        let program = if self.script_name.is_empty() {
            "program"
        } else {
            &self.script_name
        };
        let mut lines = vec![format!("Usage: {program} [options] [arguments]")];
        for spec in &self.options {
            let mut line = format!("  --{}", spec.canonical);
            for alias in &spec.aliases {
                line.push_str(&format!(", --{alias}"));
            }
            if let Some(text) = &spec.describe {
                line.push_str(&format!("  {text}"));
            }
            lines.push(line);
        }
        lines.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(items: &[&str]) -> Vec<String> {
        std::iter::once("app".to_string())
            .chain(items.iter().map(|item| item.to_string()))
            .collect()
    }

    #[test]
    fn options_flags_defaults_and_positionals() {
        let parser = Parser::new()
            .boolean("verbose")
            .option("out")
            .alias("out", "o")
            .default("out", "dist");
        let matches = parser
            .parse(argv(&["--verbose", "--out", "build", "src", "lib.rs"]))
            .unwrap();
        assert!(matches.flag("verbose"));
        assert_eq!(matches.get("out"), Some("build"));
        assert_eq!(
            matches.positionals(),
            &["src".to_string(), "lib.rs".to_string()]
        );

        let defaults = parser.parse(argv(&["run"])).unwrap();
        assert!(!defaults.flag("verbose"));
        assert_eq!(defaults.get("out"), Some("dist"));
    }

    #[test]
    fn negation_inline_values_and_dash_dash() {
        let parser = Parser::new().boolean("watch").option("level");
        let matches = parser
            .parse(argv(&["--no-watch", "--level=3", "--", "--not-a-flag"]))
            .unwrap();
        assert!(!matches.flag("watch"));
        assert_eq!(matches.get("level"), Some("3"));
        assert_eq!(matches.positionals(), &["--not-a-flag".to_string()]);
    }

    #[test]
    fn short_alias_and_negative_number_values() {
        let parser = Parser::new().option("depth").alias("depth", "d");
        let matches = parser.parse(argv(&["-d", "-4"])).unwrap();
        assert_eq!(matches.get("depth"), Some("-4"));
    }

    #[test]
    fn number_options_and_errors() {
        let parser = Parser::new().number("port");
        let matches = parser.parse(argv(&["--port", "9000"])).unwrap();
        assert_eq!(matches.number("port"), Some(9000.0));

        assert_eq!(
            parser.parse(argv(&["--port", "abc"])),
            Err(ParseError::NotANumber("port".to_string()))
        );
        assert_eq!(
            parser.parse(argv(&["--port"])),
            Err(ParseError::MissingValue("port".to_string()))
        );
        assert_eq!(
            parser.parse(argv(&["--nope"])),
            Err(ParseError::UnknownOption("nope".to_string()))
        );
        assert_eq!(
            Parser::new().demand(2).parse(argv(&["only"])),
            Err(ParseError::MissingPositional(2))
        );
    }

    #[test]
    fn routing_and_usage() {
        let parser = Parser::new()
            .command("serve")
            .command("build")
            .script_name("app")
            .describe("port", "TCP port")
            .number("port");
        let matches = parser.parse(argv(&["serve", "--port", "80"])).unwrap();
        assert_eq!(parser.route(&matches), Some("serve"));

        let plain = parser.parse(argv(&["deploy"])).unwrap();
        assert_eq!(parser.route(&plain), None);

        let usage = parser.render_usage();
        assert!(usage.starts_with("Usage: app [options] [arguments]"));
        assert!(usage.contains("--port  TCP port"));

        let overridden = Parser::new().usage("read the manual").render_usage();
        assert_eq!(overridden, "read the manual");
    }
}
