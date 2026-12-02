#!/usr/bin/env bash
# Checks that the public part of the Latinum code signing certificate, the documentation and the
# workflows agree (as in Tessera), so a mismatch fails the pull request instead of the first
# signed build after the merge:
#  * packaging/latinum-codesign.cer is a certificate for CN=Latinum, only for code signing and
#    without CA rights (docs/releasing.md, "Anforderungen an das Zertifikat");
#  * docs/releasing.md names its SHA-1 thumbprint, and no other one (in any spelling);
#  * testbuild.yml and release.yml pass exactly the two signing secrets to package.yml, each
#    behind a guard on the branch (testbuild.yml: dev; release.yml: main), no other workflow
#    reads them, and no workflow uses `secrets: inherit`.
# Run from the repository root; needs git and sha1sum, and openssl for the certificate (outside
# GitHub Actions skipped with a notice where it is missing).
set -euo pipefail
fail=0
cer=packaging/latinum-codesign.cer
# Windows shows the SHA-1 of the DER encoding as the thumbprint.
thumb=$(sha1sum "$cer" | cut -c1-40 | tr 'a-f' 'A-F')
echo "thumbprint of $cer: $thumb"
if command -v openssl > /dev/null; then
  x509() { openssl x509 -inform DER -in "$cer" -noout "$@"; }
  subject=$(x509 -subject)
  [[ $subject == "subject=CN = Latinum" || $subject == "subject=CN=Latinum" ]] || { echo "::error::$cer: unexpected $subject"; fail=1; }
  # The line after the header of each extension holds its value.
  eku=$(x509 -ext extendedKeyUsage | sed -n '2s/^ *//p')
  [[ $eku == "Code Signing" ]] || { echo "::error::$cer: extended key usage is '$eku', not only Code Signing"; fail=1; }
  basic=$(x509 -ext basicConstraints | sed -n '2s/^ *//p')
  [[ $basic == "CA:FALSE" ]] || { echo "::error::$cer: basic constraints are '$basic', not CA:FALSE"; fail=1; }
elif [[ -n ${GITHUB_ACTIONS:-} ]]; then
  echo "::error::openssl is missing; the certificate cannot be checked"; fail=1
else
  echo "::notice::openssl is missing; subject and purpose of $cer not checked"
fi
doc=docs/releasing.md
grep -q "$thumb" "$doc" || { echo "::error::$doc does not name the thumbprint $thumb"; fail=1; }
# Any 20 bytes in hex, also in lower case or with spaces or colons between the bytes.
others=$(grep -oiE '\b([0-9a-f]{2}[ :]?){19}[0-9a-f]{2}\b' "$doc" | tr -d ' :' | tr 'a-f' 'A-F' | grep -v -x "$thumb" || true)
[[ -z $others ]] || { echo "::error::$doc names another thumbprint: $others"; fail=1; }
# The guard of each caller: only these refs get the secrets (docs/releasing.md, "Signieren").
declare -A guard=(
  [.github/workflows/testbuild.yml]="refs/heads/dev"
  [.github/workflows/release.yml]="refs/heads/main"
)
for wf in "${!guard[@]}"; do
  for secret in LATINUM_SIGN_PFX_BASE64 LATINUM_SIGN_PASSWORD; do
    grep -qxF "      $secret: \${{ github.ref == '${guard[$wf]}' && secrets.$secret || '' }}" "$wf" ||
      { echo "::error::$wf does not pass $secret behind its branch guard (${guard[$wf]})"; fail=1; }
    [[ $(grep -c "$secret" "$wf") -eq 1 ]] ||
      { echo "::error::$wf names $secret on another line too"; fail=1; }
  done
done
# Other readers, also through secrets['…'] or every secret at once (toJSON(secrets)).
readers=$(git grep -l -i -E -e 'secrets\s*(\.|\[\s*.)LATINUM_SIGN_' -e 'toJSON\(\s*secrets\s*\)' -- .github/workflows |
  grep -v -x -e .github/workflows/package.yml -e .github/workflows/testbuild.yml -e .github/workflows/release.yml || true)
[[ -z $readers ]] || { echo "::error::other workflows read the signing secrets: $readers"; fail=1; }
if git grep -n -i -E -e '^\s*secrets:\s*inherit' -e 'toJSON\(\s*secrets\s*\)' -- .github ':!.github/scripts/check-signing.sh'; then
  echo "::error::the lines above pass every secret (secrets: inherit or toJSON(secrets))"; fail=1
fi
[[ $fail -eq 0 ]] && echo "OK" || exit 1
