//! Template parsing and context-aware positional parameter substitution.
//!
//! Templates use `${name}` placeholders. Positional arguments fill the unique
//! placeholders in order of first appearance. Values are inserted according to
//! the surrounding shell quoting context so that special characters cannot
//! break out of the template structure.

/// Return true when `name` is a valid placeholder identifier.
pub fn is_valid_param_name(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Extract the unique placeholder names in order of first appearance.
pub fn extract_params(template: &str) -> Vec<String> {
    let chars: Vec<char> = template.chars().collect();
    let mut params = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '$' && i + 1 < chars.len() && chars[i + 1] == '{' {
            if let Some(close) = find_close(&chars, i + 2) {
                let name: String = chars[i + 2..close].iter().collect();
                if is_valid_param_name(&name) && !params.contains(&name) {
                    params.push(name);
                }
                i = close + 1;
                continue;
            }
        }
        i += 1;
    }
    params
}

/// Find the closing brace of a placeholder starting at `start`.
fn find_close(chars: &[char], start: usize) -> Option<usize> {
    let mut i = start;
    while i < chars.len() {
        if chars[i] == '}' {
            return Some(i);
        }
        // A newline before the closing brace means this is not a placeholder.
        if chars[i] == '\n' {
            return None;
        }
        i += 1;
    }
    None
}

/// Quote a single word for use in an unquoted shell context.
pub fn shell_quote_word(value: &str) -> String {
    if !value.is_empty() && value.chars().all(is_safe_unquoted_char) {
        value.to_string()
    } else {
        format!("'{}'", value.replace('\'', "'\\''"))
    }
}

fn is_safe_unquoted_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || "_-./:@%+=,".contains(c)
}

fn escape_single_quoted(value: &str) -> String {
    value.replace('\'', "'\\''")
}

fn escape_double_quoted(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '\\' | '"' | '$' | '`' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum QuoteState {
    None,
    Single,
    Double,
}

/// Result of rendering a command template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rendered {
    pub command: String,
    /// Placeholders that received no argument and remain in the command.
    pub missing: Vec<String>,
    /// Total number of unique placeholders in the template.
    pub total_params: usize,
    /// Number of arguments consumed.
    pub provided: usize,
}

/// Render a template with positional arguments.
///
/// * Provided values are inserted according to the surrounding quoting context.
/// * Omitted placeholders are preserved so the user can complete them.
/// * More arguments than placeholders is an error.
pub fn render(template: &str, args: &[String]) -> Result<Rendered, String> {
    let params = extract_params(template);
    if args.len() > params.len() {
        let names = if params.is_empty() {
            "none".to_string()
        } else {
            params.join(", ")
        };
        return Err(format!(
            "too many arguments: expected at most {} parameter(s) ({names}), got {}",
            params.len(),
            args.len()
        ));
    }

    let values: Vec<(&str, &str)> = params
        .iter()
        .zip(args.iter())
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();

    let chars: Vec<char> = template.chars().collect();
    let mut out = String::with_capacity(template.len() + 16);
    let mut missing: Vec<String> = Vec::new();
    let mut state = QuoteState::None;
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];

        if c == '$' && i + 1 < chars.len() && chars[i + 1] == '{' {
            if let Some(close) = find_close(&chars, i + 2) {
                let name: String = chars[i + 2..close].iter().collect();
                if is_valid_param_name(&name) {
                    if let Some((_, value)) = values.iter().find(|(n, _)| *n == name) {
                        match state {
                            QuoteState::Single => out.push_str(&escape_single_quoted(value)),
                            QuoteState::Double => out.push_str(&escape_double_quoted(value)),
                            QuoteState::None => out.push_str(&shell_quote_word(value)),
                        }
                    } else {
                        if !missing.contains(&name) {
                            missing.push(name.clone());
                        }
                        out.push_str("${");
                        out.push_str(&name);
                        out.push('}');
                    }
                    i = close + 1;
                    continue;
                }
            }
        }

        // Update quote state, copying escapes verbatim.
        match state {
            QuoteState::Single => {
                if c == '\'' {
                    state = QuoteState::None;
                }
                out.push(c);
                i += 1;
            }
            QuoteState::Double => {
                if c == '\\' && i + 1 < chars.len() {
                    out.push(c);
                    out.push(chars[i + 1]);
                    i += 2;
                } else {
                    if c == '"' {
                        state = QuoteState::None;
                    }
                    out.push(c);
                    i += 1;
                }
            }
            QuoteState::None => {
                if c == '\\' && i + 1 < chars.len() {
                    out.push(c);
                    out.push(chars[i + 1]);
                    i += 2;
                } else {
                    if c == '\'' {
                        state = QuoteState::Single;
                    } else if c == '"' {
                        state = QuoteState::Double;
                    }
                    out.push(c);
                    i += 1;
                }
            }
        }
    }

    Ok(Rendered {
        command: out,
        missing,
        total_params: params.len(),
        provided: args.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|v| v.to_string()).collect()
    }

    #[test]
    fn extracts_unique_params_in_order() {
        let params = extract_params("sudo sysctl -w ${parameter}=${value}");
        assert_eq!(params, vec!["parameter", "value"]);
        let repeated = extract_params("grep -rnw \"${text}\" ${path} | head ${text}");
        assert_eq!(repeated, vec!["text", "path"]);
    }

    #[test]
    fn ignores_invalid_or_unterminated_placeholders() {
        assert!(extract_params("echo ${} ${bad-name} ${open").is_empty());
        assert_eq!(extract_params("echo $${col}"), vec!["col"]);
    }

    #[test]
    fn renders_positional_arguments() {
        let rendered = render(
            "sudo sysctl -w ${parameter}=${value}",
            &args(&["net.ipv4.ip_forward", "1"]),
        )
        .unwrap();
        assert_eq!(rendered.command, "sudo sysctl -w net.ipv4.ip_forward=1");
        assert!(rendered.missing.is_empty());
    }

    #[test]
    fn missing_params_are_preserved() {
        let rendered = render("find ${path} -maxdepth ${levels}", &args(&["/tmp"])).unwrap();
        assert_eq!(rendered.command, "find /tmp -maxdepth ${levels}");
        assert_eq!(rendered.missing, vec!["levels"]);
    }

    #[test]
    fn too_many_arguments_is_error() {
        let err = render("git status", &args(&["extra"])).unwrap_err();
        assert!(err.contains("too many arguments"));
    }

    #[test]
    fn repeated_placeholder_uses_one_argument() {
        let rendered = render(
            "${runtime}-compose pull && ${runtime}-compose up -d",
            &args(&["podman"]),
        )
        .unwrap();
        assert_eq!(
            rendered.command,
            "podman-compose pull && podman-compose up -d"
        );
        assert_eq!(rendered.provided, 1);
    }

    #[test]
    fn unquoted_values_with_spaces_are_quoted() {
        let rendered = render("ls ${path}", &args(&["my folder"])).unwrap();
        assert_eq!(rendered.command, "ls 'my folder'");
    }

    #[test]
    fn unquoted_values_with_metacharacters_are_neutralized() {
        let rendered = render("echo ${value}", &args(&["a; rm -rf /"])).unwrap();
        assert_eq!(rendered.command, "echo 'a; rm -rf /'");
        let rendered = render("echo ${value}", &args(&["it's"])).unwrap();
        assert_eq!(rendered.command, "echo 'it'\\''s'");
    }

    #[test]
    fn single_quoted_values_escape_quotes() {
        let rendered = render(
            "curl -d '${json}' ${url}",
            &args(&["{\"a\":1}", "http://x"]),
        )
        .unwrap();
        assert_eq!(rendered.command, "curl -d '{\"a\":1}' http://x");
        let rendered =
            render("sed 's/${old}/${new}/g' ${file}", &args(&["a'b", "c", "f"])).unwrap();
        assert_eq!(rendered.command, "sed 's/a'\\''b/c/g' f");
    }

    #[test]
    fn double_quoted_values_escape_expansions() {
        let rendered =
            render("git commit -m \"${message}\"", &args(&["say \"hi\" $(rm)"])).unwrap();
        assert_eq!(rendered.command, "git commit -m \"say \\\"hi\\\" \\$(rm)\"");
    }

    #[test]
    fn prefix_dollar_placeholder_renders_raw_number() {
        let rendered = render(
            "awk '{print $${col1}, $${col2}}' ${file}",
            &args(&["1", "2", "f"]),
        )
        .unwrap();
        assert_eq!(rendered.command, "awk '{print $1, $2}' f");
    }

    #[test]
    fn suffix_text_keeps_quoted_value_adjacent() {
        let rendered = render(
            "tar -czvf ${file}.tar.gz ${folder}",
            &args(&["my archive", "dir"]),
        )
        .unwrap();
        assert_eq!(rendered.command, "tar -czvf 'my archive'.tar.gz dir");
    }

    #[test]
    fn empty_value_renders_empty_quotes_in_unquoted_context() {
        let rendered = render("echo ${value}", &args(&[""])).unwrap();
        assert_eq!(rendered.command, "echo ''");
    }
}
