# COM — Command Manager

`com` is a terminal command launcher for Linux built around a JSON library of
parameterized command templates, an interactive TUI and shell integration.

COM does **not** replace your shell: it complements it. You browse a library of
Linux operations, fill in positional parameters, and COM places the prepared
command in your prompt so you can review, edit and run it yourself. COM never
executes a selected template or a package-management operation on its own.

## Features

- **JSON command library**: 26 categories and 950 command templates covering
  files, text processing, networking, storage, systemd, packages, Git,
  containers, multimedia, security, databases and more.
- **Positional parameter templates**: `${name}` placeholders are filled in order
  of first appearance, with shell-aware quoting. Omitted placeholders are kept
  so you can complete them in the prompt.
- **Interactive TUI**: browse categories, inspect templates and their parameters,
  and select a command with the keyboard. Selecting a category sets the active
  context for short numeric access (`com 14 ...`).
- **Quick package operations**: `com i`, `com r` and `com u` generate the right
  command for apt, dnf and pacman families based on `/etc/os-release`.
- **Shell integration**: Bash, Zsh and Fish snippets insert the prepared command
  into the editable prompt.
- **Library validation**: `com validate` checks structure, identifiers and
  placeholder syntax.
- **English-only project**: code, interface, messages and documentation.

## Requirements

- Linux (quick commands read `/etc/os-release`; the rest is portable ANSI TTY).
- A recent stable Rust toolchain to build from source.

## Build and install

```sh
git clone https://github.com/perseoq/command-sh.git
cd command-sh
cargo build --release
# optional: install into ~/.cargo/bin
cargo install --path .
```

The binary is named `com`.

### Release packages

Run `./scripts/build-release.sh` to build release artifacts in `dist/`:

- `com-v1.02.<timestamp>.tar.gz` — binary, README, LICENSE and `alias.json`.
- `com-v1.02.<timestamp>.deb` — installs `/usr/local/bin/com`, docs and a
  `postinst` script that automatically adds the Bash integration line to
  existing users' `~/.bashrc` (and `/etc/skel/.bashrc` for new users).
- `com-v1.02.<timestamp>.rpm` — equivalent RPM package with `%post`/`%preun`
  scriptlets. RPM creation requires `rpmbuild` (or set `RPMBUILD` and, if
  needed, `RPM_MACRO_DIR`).

Installing the DEB or RPM performs the installation automatically; it is not
necessary to run `./com` first. After installing the package, reload your shell
with `. ~/.bashrc`.

### First run (bootstrap)

The first time the release binary is executed interactively (for example
`./target/release/com`), COM bootstraps itself:

1. It asks for your password through `sudo` and installs itself as
   `/usr/local/bin/com` with mode `0755`.
2. It appends the following line to `~/.bashrc` if it is not already present:

   ```sh
   eval "$(com init bash)"
   ```

3. It records the installation in `~/.config/com/state.json`.
4. On later runs, if `/usr/local/bin/com` is missing or its contents differ from
   the running binary, it updates the installed copy via `sudo`; if the
   integration line was removed from `~/.bashrc`, it restores it without
   asking for `sudo`. When everything is already in sync, it does nothing.
5. It exits with instructions to reload your shell:

   ```sh
   . ~/.bashrc
   ```

After reloading the shell, verify with `type -t com` (it must print `function`)
and use `com l` (not `./com l` or an absolute path to the binary).

The bootstrap is skipped in non-interactive contexts (pipes, scripts, CI) and
when `COM_NO_AUTO_INSTALL=1` is set.

## Shell integration

A child process cannot directly modify the command line of its parent shell.
COM provides small integration snippets that capture the command printed on
stdout and place it in the prompt without executing it.

### Bash

Add to `~/.bashrc`:

```sh
eval "$(com init bash)"
```

With the integration loaded, running `com l` (or `com <id> ...`) opens the TUI
and then shows the prepared command at a new editable prompt; press Enter to run
it after editing, or Ctrl-C to cancel. You can also press **Ctrl-G** to insert
the selected command directly into the current readline buffer.

Running the binary directly without loading the integration (for example
`./target/release/com l`) only prints the command to stdout, because an external
process cannot modify its parent shell's command line by itself.

### Zsh

Add to `~/.zshrc`:

```sh
eval "$(com init zsh)"
```

Press **Ctrl-G** to open the TUI, or run `com ...` normally (for example
`com 14 net.ipv4.ip_forward 1`); the prepared command is pushed into the next
prompt with `print -z` and remains editable.

### Fish

Add to `~/.config/fish/config.fish`:

```fish
com init fish | source
```

Press **Ctrl-G** to open the TUI, or run `com ...`; the command is placed on the
command line with `commandline -r`.

## Usage

```text
com l                          Open the interactive command browser (TUI)
com categories                 List all categories and command counts
com use <category|index>       Set the active category context
com current                    Show the active category
com search <query>             Search category names and command templates
com validate [path]            Validate a command library
com distro                     Show detected distribution and package manager

com <id> [args...]             Use the active category
com <category> <id> [args...]  Explicit category
com <category>/<id> [args...]  Explicit category with slash syntax

com i <package...>             Prepare a package installation command
com r [package...]             Prepare a package removal command
com u                          Prepare a system upgrade command

com init bash|zsh|fish         Print shell integration snippet
```

### Examples

```sh
# Browse the library interactively (sets the active category)
com l

# Use the active category (for example kernel_and_hardware)
com 14 net.ipv4.ip_forward 1
# -> sudo sysctl -w net.ipv4.ip_forward=1

# Explicit category
com git 9 "Initial commit"
# -> git commit -m "Initial commit"

# Omitted parameters stay as placeholders
com find 3 /var/log
# -> find /var/log -maxdepth ${levels}

# Quoting is handled according to the template context
com git 9 'say "hi"; rm -rf /'
# -> git commit -m "say \"hi\"; rm -rf /"

# Quick package commands depend on the detected distribution
com i htop
com r htop
com u
```

## Template behavior

- Placeholders use the form `${name}`. Valid names start with a letter or `_`
  and contain letters, digits or `_`.
- Command-line arguments fill the unique placeholders in order of first
  appearance. A placeholder repeated in the same template (for example
  `${runtime}` in `${runtime}-compose up`) is filled from a single argument.
- If fewer arguments than placeholders are supplied, the remaining placeholders
  are preserved in the prepared command.
- If more arguments than placeholders are supplied, COM reports an error.
- Values are escaped according to the surrounding shell context:
  - inside single quotes, `'` becomes `'\''`;
  - inside double quotes, `\`, `"`, `$` and `` ` `` are escaped;
  - unquoted, values with spaces or shell metacharacters are single-quoted.
- The `$${name}` pattern used by some templates (for example
  `awk '{print $${col}}'`) renders as `$` followed by the value, producing
  `$3` when the value is `3`.

## Quick package commands

COM reads `/etc/os-release` and maps `ID` and `ID_LIKE` to a package-manager
family:

| Family | Distributions (examples) | `com i pkg` | `com r pkg` | `com u` |
| --- | --- | --- | --- | --- |
| apt | Debian, Ubuntu, Linux Mint, Pop!_OS, Kali, elementary | `sudo apt install -y pkg` | `sudo apt remove -y pkg` | `sudo apt update && sudo apt upgrade -y` |
| dnf | Fedora, RHEL, Rocky, AlmaLinux, CentOS Stream | `sudo dnf install -y pkg` | `sudo dnf remove -y pkg` | `sudo dnf upgrade -y` |
| pacman | Arch, Manjaro, EndeavourOS, CachyOS | `sudo pacman -S pkg` | `sudo pacman -Rns pkg` | `sudo pacman -Syu` |

With no package arguments, `com r` prepares the cleanup command on apt
(`sudo apt autoremove -y`) and dnf (`sudo dnf autoremove -y`). On pacman-based
systems a package name is required. Note that `apt autoremove` removes unused
dependencies and is not equivalent to removing a specific package.

Like every other COM command, quick commands are printed for review and are
never executed automatically.

## Command library

The default library is the `alias.json` file embedded at build time. It is a
JSON array of categories:

```json
[
  {
    "category": "find",
    "scripts": {
      "1": "find .",
      "2": "find ${path}",
      "3": "find ${path} -maxdepth ${levels}"
    }
  }
]
```

Library resolution order:

1. `--library <path>` command-line option.
2. `COM_LIBRARY` environment variable.
3. `~/.config/com/alias.json` (or `$XDG_CONFIG_HOME/com/alias.json`) if present.
4. The embedded default library.

Category context is persisted in `~/.config/com/state.json` (or
`$XDG_CONFIG_HOME/com/state.json`).

Validate your own library before using it:

```sh
com validate
com validate ./my-library.json
```

Validation reports JSON errors, duplicate or empty categories, missing or empty
scripts, non-numeric identifiers (warning), empty templates and malformed
placeholders.

## Environment variables

| Variable | Purpose |
| --- | --- |
| `COM_LIBRARY` | Path to a library JSON file |
| `COM_CONFIG_DIR` | Override the configuration directory |
| `COM_OS_RELEASE` | Path to an alternative `os-release` file for quick commands |
| `COM_NO_AUTO_INSTALL` | Set to `1` to skip the first-run bootstrap |
| `COM_INSTALL_PATH` | Override the install target (default `/usr/local/bin/com`) |
| `COM_SUDO` | Override the `sudo` executable used by the bootstrap |
| `COM_FORCE_INSTALL` | Set to `1` to run the bootstrap without a TTY (testing) |

## Security model

- COM never executes a template. It only renders and prints the command.
- Shell integration inserts the text into the prompt, where the user decides
  whether to run it or edit it first.
- Parameter values are escaped for the quoting context of the template to avoid
  breaking the command structure with spaces, quotes or shell metacharacters.
- The library includes legitimate but destructive operations (`rm -rf`, `mkfs`,
  `dd`, `fdisk`, user deletion, firewall changes). Review the prepared command
  in your prompt before pressing Enter.

## Development

```sh
cargo test
cargo build --release
```

Project layout:

```text
src/main.rs        CLI entry point and subcommands
src/library.rs     JSON library model and loading
src/template.rs    Placeholder parsing and shell-aware rendering
src/tui.rs         Interactive terminal browser
src/distro.rs      os-release parsing and quick package commands
src/validate.rs    Library validation
src/state.rs       Persistent active-category context
src/shell_init.rs  Bash, Zsh and Fish integration snippets
alias.json         Default command library
plan.md            Project analysis and design notes
lang.md            Language requirement
```

## License

MIT — see [LICENSE](LICENSE).
