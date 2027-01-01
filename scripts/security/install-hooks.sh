#!/usr/bin/env bash
# Installs local git hooks that run the privacy gate. Safe to re-run.
set -eu
root="$(git rev-parse --show-toplevel)"; h="$root/.git/hooks"
cat > "$h/pre-commit" <<'H'
#!/usr/bin/env bash
exec "$(git rev-parse --show-toplevel)/scripts/security/privacy-gate.sh" staged
H
cat > "$h/pre-push" <<'H'
#!/usr/bin/env bash
zero=0000000000000000000000000000000000000000
while read -r lref lsha rref rsha; do
  [ "$lsha" = "$zero" ] && continue
  base="$rsha"; [ "$rsha" = "$zero" ] && base="$(git merge-base "$lsha" origin/main 2>/dev/null || echo "")"
  [ -z "$base" ] && continue
  "$(git rev-parse --show-toplevel)/scripts/security/privacy-gate.sh" range "$base..$lsha" || exit 1
done
H
chmod +x "$h/pre-commit" "$h/pre-push" "$root/scripts/security/privacy-gate.sh"
echo "Hooks installed. Put personal-name regexes (one per line) in .git/info/privacy-denylist."
