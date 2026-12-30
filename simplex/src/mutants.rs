//! Mutants of the chess programs, read from `mutants.txt`, for mutation
//! testing in `tests/mutants.rs`. See the header of `mutants.txt` for the
//! format.

const MUTANTS: &str = include_str!("../mutants.txt");

/// One small change to the chess rules.
#[derive(Clone, Debug)]
pub struct Mutant {
    /// The mutant's name.
    pub name: String,
    /// Text that occurs exactly once in `chess.simf`.
    pub text: String,
    /// What the mutant puts in its place.
    pub replacement: String,
    /// The case that catches the mutant, from its `@@ caught by` line.
    pub caught_by: Option<String>,
}

impl Mutant {
    /// `source` with the mutant's change applied.
    ///
    /// # Errors
    /// If the mutant's text doesn't occur in `source` exactly once.
    pub fn apply(&self, source: &str) -> Result<String, String> {
        match source.matches(&self.text).count() {
            1 => Ok(source.replacen(&self.text, &self.replacement, 1)),
            n => Err(format!("mutant {}: its text occurs {n} times in the program, not once", self.name)),
        }
    }
}

/// Every mutant in `mutants.txt`, in file order.
///
/// # Panics
/// If the file is malformed, naming the line.
#[must_use]
pub fn mutants() -> Vec<Mutant> {
    enum Part {
        Outside,
        Text,
        Replacement,
    }
    let mut mutants = Vec::new();
    let mut part = Part::Outside;
    let mut name = String::new();
    let mut caught_by: Option<String> = None;
    let mut text: Vec<&str> = Vec::new();
    let mut replacement: Vec<&str> = Vec::new();
    for (index, line) in MUTANTS.lines().enumerate() {
        let at = |msg: &str| format!("mutants.txt:{}: {msg}", index + 1);
        match part {
            Part::Outside => {
                if let Some(rest) = line.strip_prefix("@@ mutant ") {
                    name = rest.trim().to_string();
                    caught_by = None;
                    text.clear();
                    replacement.clear();
                    part = Part::Text;
                } else {
                    assert!(!line.starts_with("@@"), "{}", at("expected `@@ mutant NAME`"));
                }
            }
            Part::Text => {
                if line == "@@ becomes" {
                    part = Part::Replacement;
                } else if let Some(case) = line.strip_prefix("@@ caught by ") {
                    assert!(text.is_empty() && caught_by.is_none(), "{}", at("`@@ caught by` goes right after the name"));
                    caught_by = Some(case.trim().to_string());
                } else {
                    assert!(!line.starts_with("@@"), "{}", at("expected `@@ becomes`"));
                    text.push(line);
                }
            }
            Part::Replacement => {
                if line == "@@ end" {
                    assert!(!text.is_empty(), "{}", at("a mutant needs text to replace"));
                    mutants.push(Mutant {
                        name: name.clone(),
                        text: text.join("\n"),
                        replacement: replacement.join("\n"),
                        caught_by: caught_by.take(),
                    });
                    part = Part::Outside;
                } else {
                    assert!(!line.starts_with("@@"), "{}", at("expected `@@ end`"));
                    replacement.push(line);
                }
            }
        }
    }
    assert!(matches!(part, Part::Outside), "mutants.txt: the last mutant has no `@@ end`");
    mutants
}

/// The mutant named `name`.
///
/// # Panics
/// If there is no such mutant, or the file is malformed.
#[must_use]
pub fn mutant(name: &str) -> Mutant {
    mutants()
        .into_iter()
        .find(|m| m.name == name)
        .unwrap_or_else(|| panic!("mutants.txt has no mutant named {name}"))
}
