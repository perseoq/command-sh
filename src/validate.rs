//! Validation of command libraries.

use crate::library::Library;
use crate::template::is_valid_param_name;
use std::collections::HashSet;

/// Result of validating a library.
#[derive(Debug, Clone, Default)]
pub struct Report {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

impl Report {
    pub fn is_ok(&self) -> bool {
        self.errors.is_empty()
    }
}

/// Validate a parsed library, collecting errors and warnings.
pub fn validate_library(library: &Library) -> Report {
    let mut report = Report::default();

    if library.categories.is_empty() {
        report.errors.push("library has no categories".to_string());
        return report;
    }

    let mut seen_categories: HashSet<String> = HashSet::new();

    for (cat_index, cat) in library.categories.iter().enumerate() {
        let label = if cat.category.is_empty() {
            format!("category #{}", cat_index + 1)
        } else {
            format!("category '{}'", cat.category)
        };

        if cat.category.trim().is_empty() {
            report
                .errors
                .push(format!("{label}: category name is empty"));
        } else {
            if cat.category.chars().any(char::is_whitespace) {
                report.errors.push(format!(
                    "{label}: category name must not contain whitespace"
                ));
            }
            if !seen_categories.insert(cat.category.clone()) {
                report.errors.push(format!("{label}: duplicate category"));
            }
        }

        if cat.scripts.is_empty() {
            report.errors.push(format!("{label}: has no scripts"));
            continue;
        }

        for (id, template) in &cat.scripts {
            let item = format!("{label} command '{id}'");
            if id.trim().is_empty() {
                report
                    .errors
                    .push(format!("{label}: empty command identifier"));
            } else if id.parse::<u64>().is_err() {
                report
                    .warnings
                    .push(format!("{item}: identifier is not a positive integer"));
            }
            if template.trim().is_empty() {
                report.errors.push(format!("{item}: template is empty"));
                continue;
            }
            check_placeholders(template, &item, &mut report);
        }
    }

    report
}

/// Check placeholder syntax in a template.
fn check_placeholders(template: &str, item: &str, report: &mut Report) {
    let chars: Vec<char> = template.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '$' && i + 1 < chars.len() && chars[i + 1] == '{' {
            let start = i + 2;
            let mut close = None;
            let mut j = start;
            while j < chars.len() {
                if chars[j] == '}' {
                    close = Some(j);
                    break;
                }
                if chars[j] == '\n' {
                    break;
                }
                j += 1;
            }
            match close {
                None => {
                    report
                        .errors
                        .push(format!("{item}: unterminated placeholder '${{'"));
                    i += 2;
                    continue;
                }
                Some(end) => {
                    let name: String = chars[start..end].iter().collect();
                    if name.is_empty() {
                        report
                            .errors
                            .push(format!("{item}: empty placeholder '${{}}'"));
                    } else if !is_valid_param_name(&name) {
                        report
                            .errors
                            .push(format!("{item}: invalid placeholder name '${{{name}}}'"));
                    }
                    i = end + 1;
                    continue;
                }
            }
        }
        i += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::DEFAULT_LIBRARY_JSON;

    #[test]
    fn embedded_library_is_valid() {
        let library = Library::parse(DEFAULT_LIBRARY_JSON).unwrap();
        let report = validate_library(&library);
        assert!(report.is_ok(), "errors: {:#?}", report.errors);
        assert!(
            report.warnings.is_empty(),
            "warnings: {:#?}",
            report.warnings
        );
    }

    #[test]
    fn detects_placeholder_problems() {
        let library = Library::parse(
            r#"[
              {"category": "bad", "scripts": {
                "1": "echo ${}",
                "2": "echo ${bad-name}",
                "3": "echo ${open",
                "4": "echo ok ${good}"
              }}
            ]"#,
        )
        .unwrap();
        let report = validate_library(&library);
        assert_eq!(report.errors.len(), 3, "{:#?}", report.errors);
    }

    #[test]
    fn detects_duplicate_and_empty_categories() {
        let library = Library::parse(
            r#"[
              {"category": "dup", "scripts": {"1": "ls"}},
              {"category": "dup", "scripts": {"1": "pwd"}},
              {"category": "", "scripts": {}}
            ]"#,
        )
        .unwrap();
        let report = validate_library(&library);
        assert!(report.errors.iter().any(|e| e.contains("duplicate")));
        assert!(report.errors.iter().any(|e| e.contains("no scripts")));
        assert!(report.errors.iter().any(|e| e.contains("name is empty")));
    }

    #[test]
    fn warns_on_non_numeric_ids() {
        let library = Library::parse(r#"[{"category": "cat", "scripts": {"abc": "ls"}}]"#).unwrap();
        let report = validate_library(&library);
        assert!(report.is_ok());
        assert_eq!(report.warnings.len(), 1);
    }
}
