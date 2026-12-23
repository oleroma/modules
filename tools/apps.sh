#!/usr/bin/env bash
# Prints the apps that take a module, one "<repo> <kind> <dest>" line each, from its apps.json.
# Usage: tools/apps.sh <module>
set -euo pipefail
sed -nE 's/.*"repo": *"([^"]*)".*"kind": *"([^"]*)".*"dest": *"([^"]*)".*/\1 \2 \3/p' \
  "$(dirname "$0")/../${1:?usage: tools/apps.sh <module>}/apps.json"
