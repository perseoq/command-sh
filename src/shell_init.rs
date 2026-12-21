//! Shell integration snippets.
//!
//! A child process cannot modify its parent shell's command line directly.
//! These snippets install key bindings and wrapper functions that capture the
//! command printed by `com` on stdout and insert it into the editable prompt
//! without executing it.

/// Return the integration snippet for the given shell.
pub fn snippet(shell: &str) -> Result<&'static str, String> {
    match shell {
        "bash" => Ok(BASH),
        "zsh" => Ok(ZSH),
        "fish" => Ok(FISH),
        other => Err(format!(
            "unsupported shell '{other}'; supported shells: bash, zsh, fish"
        )),
    }
}

const BASH: &str = r#"# COM shell integration for Bash
# Load with: eval "$(com init bash)"
__com_select() {
    local cmd
    cmd="$(command com l)" || return
    if [[ -n "$cmd" ]]; then
        READLINE_LINE="$cmd"
        READLINE_POINT=${#READLINE_LINE}
    fi
}
if [[ $- == *i* ]]; then
    bind -x '"\C-g": __com_select'
fi

com() {
    case "${1:-}" in
        ""|use|categories|current|search|validate|distro|init|json|help|--help|-h|--version|-V)
            command com "$@"
            return
            ;;
    esac
    if [[ ! -t 0 ]]; then
        command com "$@"
        return
    fi
    local cmd edited
    cmd="$(command com "$@")" || return
    [[ -n "$cmd" ]] || return
    if IFS= read -r -e -i "$cmd" -p "${PS1@P}" edited; then
        history -s "$edited"
        eval "$edited"
    fi
}
"#;

const ZSH: &str = r#"# COM shell integration for Zsh
# Load with: eval "$(com init zsh)"
__com_select() {
    local cmd
    cmd="$(command com l)" || return
    if [[ -n "$cmd" ]]; then
        BUFFER="$cmd"
        CURSOR=${#BUFFER}
    fi
}
zle -N __com_select
bindkey '^G' __com_select

com() {
    case "${1:-}" in
        use|categories|current|search|validate|distro|init|json|help|--help|-h|--version|-V)
            command com "$@"
            return
            ;;
    esac
    local cmd
    cmd="$(command com "$@")" || return
    if [[ -n "$cmd" ]]; then
        print -z -- "$cmd"
    fi
}
"#;

const FISH: &str = r#"# COM shell integration for Fish
# Load with: com init fish | source
function __com_select
    set -l cmd (command com l)
    if test -n "$cmd"
        commandline -r -- "$cmd"
        commandline -f end-of-line
    end
end
bind \cg __com_select

function com
    switch "$argv[1]"
        case use categories current search validate distro init json help --help -h --version -V
            command com $argv
            return
    end
    set -l cmd (command com $argv)
    if test -n "$cmd"
        commandline -r -- "$cmd"
        commandline -f end-of-line
    end
end
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snippets_available_for_supported_shells() {
        for shell in ["bash", "zsh", "fish"] {
            let text = snippet(shell).unwrap();
            assert!(text.contains("com l"));
        }
    }

    #[test]
    fn unknown_shell_errors() {
        assert!(snippet("tcsh").is_err());
    }
}
