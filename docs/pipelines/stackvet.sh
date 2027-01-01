#!/bin/sh
# Checks an app with StackVet in a pipeline, and keeps what a later step or an assessor needs. For any runner that can run
# a shell where `sv` is, such as a step in StackVet's own image. docs/PIPELINES.md says why each part is here.
#
#   sh stackvet.sh APP OUT
#
# APP is the folder that holds the app's stackvet.toml. OUT is a new or empty folder outside it. These may be set:
#
#   STACKVET_PREVIOUS    a report folder kept from an earlier run, to say what changed since
#   STACKVET_ADVISORIES  a folder of downloaded vulnerability data
#   STACKVET_TOOLS       1 to run Semgrep and Bandit too, in the image that carries them
#   STACKVET_FAIL_ON     what should fail the step, as `sv report --fail-on` takes it
#   SV_TRUSTED_SEALS     the line `sv review` showed you, so what you signed counts here
#   STACKVET_IMAGE       the image this runs in, by its digest, to be named in the OSCAL file
#
# It ends with sv's own answer: 0 finished, 1 what STACKVET_FAIL_ON asked about, 2 part of it could not be checked, 3 sv
# failed and there is no result to use.
set -u

fail() { echo "stackvet.sh: $1" >&2; exit 3; }

[ $# -eq 2 ] || fail "give the app's folder, and a folder for what is kept"
[ -f "$1/stackvet.toml" ] || fail "there is no stackvet.toml in $1"
app=$(cd "$1" && pwd -P) || fail "$1 cannot be opened"

# Outside the app: sv would read its own last report as part of the app, and a checkout is often read-only. Looked at
# before the folder is made, so that nothing is made in the app, and after, in case it is a link into the app.
outside() { case "$1/" in "$app"/*) fail "$2 is inside the app; give a folder outside it" ;; esac; }
parent=$(cd "$(dirname "$2")" && pwd -P) || fail "the folder $2 would be in is not there"
outside "$parent" "$2"
[ -d "$2" ] || mkdir "$2" || fail "$2 cannot be made"
out=$(cd "$2" && pwd -P) || fail "$2 cannot be opened"
outside "$out" "$2"
# Empty: a file left from an earlier run must never be taken for this one's.
[ -z "$(ls -A "$out")" ] || fail "$out is not empty"

# sv keeps the key it seals a report with in the home folder, which a runner's user may not have, or may not write to.
HOME=$(mktemp -d "${TMPDIR:-/tmp}/stackvet-home.XXXXXX") || fail "no temporary folder could be made"
export HOME
unset XDG_CONFIG_HOME
trap 'rm -rf "$HOME"' EXIT

if [ "$(git -C "$app" rev-parse --is-shallow-repository 2>/dev/null)" = true ]; then
  echo "stackvet.sh: this checkout has only the latest commits, so sv cannot read the history for keys. Fetch all of it." >&2
fi

# In one run, since the key the seal is checked with is gone when this ends.
set -- report "$app" --out "$out/report" --oscal "$out/stackvet-oscal.json"
[ "${STACKVET_TOOLS:-}" = 1 ] || set -- "$@" --no-tools
[ -z "${STACKVET_ADVISORIES:-}" ] || set -- "$@" --advisories "$STACKVET_ADVISORIES"
[ -z "${STACKVET_FAIL_ON:-}" ] || set -- "$@" --fail-on "$STACKVET_FAIL_ON"
sv "$@"
answer=$?
echo "$answer" > "$out/exit-status"
case $answer in
  0 | 1 | 2) [ -f "$out/report/report.json" ] || fail "sv ended with $answer and wrote no report.json" ;;
  *) echo "stackvet.sh: sv failed ($answer), so there is no result to use" >&2; exit 3 ;;
esac

# The findings under the OWASP Top 10 and the CWE Top 25. An sv older than this script cannot write it.
if sv export --weaknesses "$out/report" > "$out/part"; then
  mv "$out/part" "$out/weakness-lists.md"
else
  rm -f "$out/part"
  echo "stackvet.sh: the page of weakness lists was not written" >&2
fi

if [ -n "${STACKVET_PREVIOUS:-}" ]; then
  # Written under its own name only when it is whole.
  if sv compare "$STACKVET_PREVIOUS" "$out/report" --json > "$out/part"; then
    mv "$out/part" "$out/what-changed.json"
  else
    rm -f "$out/part"
    echo "stackvet.sh: what changed since the earlier report is not known" >&2
  fi
fi

exit "$answer"
