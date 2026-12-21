Name:           com
Version:        1.02
Release:        1%{?dist}
Summary:        COM — Command Manager
License:        MIT
URL:            https://github.com/perseoq/command-sh
Source0:        com
Source1:        README.md
Source2:        LICENSE
BuildArch:      x86_64
AutoReqProv:    no

%global debug_package %{nil}

%description
COM is a terminal command launcher built around a JSON library of
parameterized command templates, an interactive TUI and shell integration.
It prepares commands for review and editing in the prompt and never executes
templates automatically.

%install
mkdir -p %{buildroot}/usr/local/bin
install -m 0755 %{SOURCE0} %{buildroot}/usr/local/bin/com
mkdir -p %{buildroot}/usr/share/doc/com
install -m 0644 %{SOURCE1} %{buildroot}/usr/share/doc/com/README.md
install -m 0644 %{SOURCE2} %{buildroot}/usr/share/doc/com/LICENSE

%files
/usr/local/bin/com
/usr/share/doc/com/README.md
/usr/share/doc/com/LICENSE

%post
for home in /home/* /root /etc/skel; do
    [ -d "$home" ] || continue
    file="$home/.bashrc"
    if [ ! -f "$file" ]; then
        : > "$file"
        chmod 644 "$file"
    fi
    if ! grep -qxF 'eval "$(com init bash)"' "$file" 2>/dev/null; then
        printf '\n# COM shell integration\neval "$(com init bash)"\n' >> "$file"
    fi
    chown --reference="$home" "$file" 2>/dev/null || true
done
exit 0

%preun
if [ "$1" -eq 0 ]; then
    for home in /home/* /root /etc/skel; do
        file="$home/.bashrc"
        [ -f "$file" ] || continue
        sed -i '/^# COM shell integration$/d; /^eval "$(com init bash)"$/d' "$file" 2>/dev/null || true
    done
fi
exit 0
