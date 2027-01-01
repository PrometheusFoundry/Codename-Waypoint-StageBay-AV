#!/usr/bin/env bash
# StageBay privacy and secrets gate. Blocks a commit or push that would publish
# personal details, session links or credential-like strings.
#
# Usage:
#   privacy-gate.sh staged            check the staged diff (pre-commit)
#   privacy-gate.sh range <a>..<b>    check added lines and commit messages of a range (pre-push)
#   privacy-gate.sh tree              check every tracked file (audit)
#
# Reports file:line and the KIND of problem, never the matched value.
# Personal names go in .git/info/privacy-denylist (one regex per line). That file
# is local and untracked on purpose: the list itself must never be published.
# Optional: if `trufflehog` is on PATH it also scans with --no-verification
# (verification would send found keys to third parties).
set -u
mode="${1:-staged}"; arg="${2:-}"
root="$(git rev-parse --show-toplevel)"; cd "$root" || exit 2
fail=0

# kind|regex   (ERE, case-sensitive unless noted)
rules=(
 'windows-user-path|[A-Za-z]:\\+Users\\+[A-Za-z0-9._-]+'
 'unix-user-path|/(home|Users)/[A-Za-z0-9._-]+'
 'session-link|claude\.ai/code/session|session_01[A-Za-z0-9]{10,}|Claude-Session:'
 'attribution-line|claude-projects-attribution|^[+]?_?Requested by'
 'email|[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}'
 'aws-key|AKIA[0-9A-Z]{16}'
 'token|gh[pousr]_[A-Za-z0-9]{30,}|sk-[A-Za-z0-9_-]{20,}|xox[bpoa]-[A-Za-z0-9-]{10,}|Bearer [A-Za-z0-9._-]{20,}'
 'private-key|-----BEGIN [A-Z ]*PRIVATE KEY-----'
 'ollama|[Oo]llama'
)
# Harmless matches that stay allowed (placeholders, synthetic data, public contacts).
allow='Users\\+(td|Public|Default|<user>|<[a-z]+>|\.\.\.)|/(home|Users)/(td|user|<user>|<[a-z]+>|runner)\b|@(example\.(com|org)|anthropic\.com|users\.noreply\.github\.com|localhost)|@2x\.png|@ableton\.com|Co-Authored-By: Claude'

denylist=""
[ -f .git/info/privacy-denylist ] && denylist="$(grep -vE '^\s*(#|$)' .git/info/privacy-denylist | paste -sd'|' -)"

failf="$(mktemp -u)"; trap 'rm -f "$failf"' EXIT
report() { echo "  BLOCKED [$1] $2"; fail=1; : > "$failf"; }  # marker file: pipes run in subshells

# scan_stream: stdin lines "file<TAB>line<TAB>text". One grep per rule (fast), then
# each match is checked against the allowlist and mapped back to file:line.
scan_stream() {
  local tmp; tmp="$(mktemp)"; grep -vE $'^(scripts/security|docs/security)/' > "$tmp"
  local r kind re ln m
  for r in "${rules[@]}"; do
    kind="${r%%|*}"; re="${r#*|}"
    while IFS=: read -r ln m; do
      printf '%s' "$m" | grep -qE -e "$allow" && continue
      report "$kind" "$(sed -n "${ln}p" "$tmp" | cut -f1,2 | tr '\t' ':')"
    done < <(grep -noE -e "$re" "$tmp" 2>/dev/null)
  done
  if [ -n "$denylist" ]; then
    while IFS=: read -r ln m; do report "denylist" "$(sed -n "${ln}p" "$tmp" | cut -f1,2 | tr '\t' ':')"; done \
      < <(grep -niE -e "$denylist" "$tmp" 2>/dev/null | cut -d: -f1 | sed 's/$/:x/')
  fi
  rm -f "$tmp"
}

added_lines() { # stdin: unified diff -U0
  awk '/^\+\+\+ /{f=substr($2,3);next} /^@@/{split($3,a,",");n=substr(a[1],2)-1;next} /^\+/{n++;print f"\t"n"\t"substr($0,2)}'
}

case "$mode" in
 staged) git diff --cached -U0 --no-color --diff-filter=AM | added_lines | scan_stream ;;
 range)  [ -n "$arg" ] || { echo "range needs a..b"; exit 2; }
         git diff -U0 --no-color --diff-filter=AM "$arg" | added_lines | scan_stream
         for c in $(git rev-list "$arg"); do
           msg="$(git log -1 --format=%B "$c")"
           if printf '%s' "$msg" | grep -qE 'claude\.ai/code|Claude-Session:|session_01[A-Za-z0-9]{10,}'; then report "session-link-in-commit" "${c:0:10}"; fi
           if [ -n "$denylist" ] && printf '%s' "$msg" | grep -qiE -e "$denylist"; then report "denylist-in-commit" "${c:0:10}"; fi
           em="$(git log -1 --format='%ae %ce' "$c")"
           if printf '%s' "$em" | grep -vqE 'noreply@anthropic\.com|noreply@github\.com'; then
             [ -n "$denylist" ] && printf '%s' "$em" | grep -qiE -e "$denylist" && report "denylist-in-author" "${c:0:10}"
           fi
         done ;;
 tree)   git ls-files -z | xargs -0 grep -InE '' 2>/dev/null | sed -E 's/^([^:]+):([0-9]+):/\1\t\2\t/' | scan_stream ;;
 *) echo "unknown mode"; exit 2 ;;
esac

if command -v trufflehog >/dev/null 2>&1 && [ "$mode" = range ]; then
  trufflehog git "file://$root" --since-commit "${arg%%..*}" --branch HEAD --no-verification --no-update --fail --no-color >/dev/null 2>&1 \
    || report "trufflehog" "secret pattern in range (run trufflehog locally for details)"
fi

if [ "$fail" -ne 0 ] || [ -e "$failf" ]; then
  echo "Privacy gate FAILED. Fix the lines above, or ask the owner before bypassing. Values are not printed on purpose."
  exit 1
fi
echo "Privacy gate passed ($mode)."
