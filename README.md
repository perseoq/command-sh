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

## Requirements

- Linux (quick commands read `/etc/os-release`; the rest works on any ANSI TTY).

## Installation

Download the latest packages from the
[Releases](https://github.com/perseoq/command-sh/releases) page.

### RPM package (Fedora / RHEL)

```sh
sudo dnf install ./com-v1.03.<timestamp>.rpm
```

### DEB package (Debian / Ubuntu)

```sh
sudo apt install ./com-v1.03.<timestamp>.deb
```

Installing the DEB or RPM package automatically:

- Installs `/usr/local/bin/com`.
- Adds the Bash integration line to existing users' `~/.bashrc` and to
  `/etc/skel/.bashrc` for new users.
- Removes that integration line when the package is uninstalled.

After installing a package, reload your shell:

```sh
. ~/.bashrc
```

### Tarball

```sh
tar -xzf com-v1.03.<timestamp>.tar.gz
cd com-v1.03
./com
```

### First run of the standalone binary

The first time the release binary is executed interactively, COM asks for your
password through `sudo` and installs itself as `/usr/local/bin/com`. It also
adds the following line to `~/.bashrc` if it is not already present:

```sh
eval "$(com init bash)"
```

On later runs it keeps `/usr/local/bin/com` updated with the binary being
executed and restores the `~/.bashrc` line if it was removed. When everything
is already in sync, it does nothing.

The bootstrap is skipped in non-interactive contexts (pipes, scripts, CI) and
when `COM_NO_AUTO_INSTALL=1` is set.

After installing, reload your shell and verify the integration:

```sh
. ~/.bashrc
type -t com      # must print: function
```

Then use `com l` (not `./com l` or an absolute path to the binary).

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

Running the binary directly without loading the integration only prints the
command to stdout, because an external process cannot modify its parent shell's
command line by itself.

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
com json [--force] [path]      Create an editable library from the default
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

## Command library and `alias.json`

The command library is a file named `alias.json`. The default one is included
inside the executable, so editing the repository copy alone does not change an
already installed `com`.

### Where is `alias.json`?

- **Repository:** `alias.json` in the project root, for example
  `/home/roy/command-sh/alias.json`.
- **Tarball release:** `com-v1.03/alias.json` inside the `.tar.gz`.
- **Editable user library:** `~/.config/com/alias.json` (or
  `$XDG_CONFIG_HOME/com/alias.json` if `XDG_CONFIG_HOME` is set).
- **Custom location:** any path passed with `com --library /path/alias.json` or
  the `COM_LIBRARY` environment variable.

To add or edit commands, generate your user library from the default one:

```sh
com json
# creates ~/.config/com/alias.json if it does not exist

com json --force
# overwrites an existing user library with the default one

com json ./my-library.json
# writes the default library to a custom path
```

You can also copy `alias.json` from the release tarball or the repository if
you prefer. When `~/.config/com/alias.json` exists, COM uses it instead of the
library included in the binary. Edit it with your preferred editor:

```sh
nano ~/.config/com/alias.json
com validate ~/.config/com/alias.json
```

The file is a JSON array of categories. Each category has a `category` name and
a `scripts` object mapping numeric identifiers to command templates:

```json
[
  {
    "category": "find",
    "scripts": {
      "1": "find .",
      "2": "find ${path}",
      "3": "find ${path} -maxdepth ${levels}"
    }
  },
  {
    "category": "my_commands",
    "scripts": {
      "1": "systemctl status ${service}",
      "2": "journalctl -u ${service} -n ${lines} --no-pager"
    }
  }
]
```

Add a new category object or new entries inside an existing `scripts` object.
Use `${name}` for parameters; arguments fill them in order of first appearance.

### Library resolution order

1. `--library <path>` command-line option.
2. `COM_LIBRARY` environment variable.
3. `~/.config/com/alias.json` (or `$XDG_CONFIG_HOME/com/alias.json`) if present.
4. The default library included in the binary.

Category context is persisted in `~/.config/com/state.json` (or
`$XDG_CONFIG_HOME/com/state.json`).

## Validating the library (`com validate`)

`com validate` checks that a command library is well formed and safe to load
before you use it, especially after editing `~/.config/com/alias.json` or
adding new commands. It does not execute any command, reload any list, or modify
the library or state; it only reads and checks the file.

Usage:

```sh
com validate                         # validates the library COM would use
com validate ~/.config/com/alias.json
com validate ./my-library.json       # validates a specific file
com validate --library ./my-library.json
```

What it checks:

- Valid JSON syntax.
- Empty category names, categories containing whitespace, and duplicate
  categories.
- Categories without scripts.
- Empty command identifiers.
- Command identifiers that are not positive integers (reported as a warning).
- Empty command templates.
- Malformed `${name}` placeholders: unterminated `${`, empty `${}`, or invalid
  parameter names.

It prints the library path, the number of categories and commands, and any
warnings or errors. On success it exits with status `0`; if there are errors it
prints them to stderr and exits with status `1`.

Example success output:

```text
Library: /home/roy/.config/com/alias.json
Categories: 26, commands: 950
Validation passed (0 warning(s)).
```

Run it after every change to your JSON:

```sh
nano ~/.config/com/alias.json
com validate ~/.config/com/alias.json
```

If validation fails, fix the reported errors before using `com` so the TUI and
command generation do not encounter broken categories, identifiers or templates.

## Environment variables

| Variable | Purpose |
| --- | --- |
| `COM_LIBRARY` | Path to a library JSON file |
| `COM_CONFIG_DIR` | Override the configuration directory |
| `COM_OS_RELEASE` | Path to an alternative `os-release` file for quick commands |
| `COM_NO_AUTO_INSTALL` | Set to `1` to skip the automatic installation check |

## Security model

- COM never executes a template. It only renders and prints the command.
- Shell integration inserts the text into the prompt, where the user decides
  whether to run it or edit it first.
- Parameter values are escaped for the quoting context of the template to avoid
  breaking the command structure with spaces, quotes or shell metacharacters.
- The library includes legitimate but destructive operations (`rm -rf`, `mkfs`,
  `dd`, `fdisk`, user deletion, firewall changes). Review the prepared command
  in your prompt before pressing Enter.

## License

MIT — see [LICENSE](LICENSE).
