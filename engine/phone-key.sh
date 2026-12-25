#!/usr/bin/env bash
# Makes the key pair that signs the phone's engine (engine/PHONE-UPDATES.md), on Olex's PC: the private
# key goes straight into this repo's Actions secret ENGINE_SIGNING_KEY, never to disk or the screen,
# and the public one is printed, to commit as engine/android/phone-engine.pub.
# Refuses when the secret exists, as apps hold its public key; --replace makes a new one all the same.
set -euo pipefail
SLUG=oleroma/modules
SECRET=ENGINE_SIGNING_KEY
if [ "${1:-}" != --replace ] && gh secret list -R "$SLUG" --app actions | grep -q "^$SECRET[[:space:]]"; then
  echo "$SECRET is set already. A new key needs a build of every app: --replace." >&2
  exit 1
fi
key="$(openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256)"
printf '%s\n' "$key" | gh secret set "$SECRET" -R "$SLUG" --app actions
printf '%s\n' "$key" | openssl pkey -pubout
