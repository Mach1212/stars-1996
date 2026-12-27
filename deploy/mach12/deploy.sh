#!/usr/bin/env bash
# Puts the server on the cluster at stars.mach12.net.
#
#   deploy/mach12/deploy.sh [tag of the image]
#
# Takes the secrets from 1Password, and the database's address and the chatbot's key from the website's
# settings, so it needs `op` and `kubectl` signed in. The original game has to be there already:
#
#   deploy/upload-original.sh <folder> default stars-1996-original
#   kubectl create namespace stars-1996-dosbox
#   STARS_NODE=worker1 deploy/upload-original.sh <folder with WINDOWS and STARS.INI too> stars-1996-dosbox
set -euo pipefail
cd "$(dirname "$0")/../.."

namespace=default
release=stars-1996
vault='op://T3 Integration Test'

website() { kubectl get secret website-env --namespace "$namespace" --output "go-template={{index .data \"$1\" | base64decode}}"; }
# The key that lets the website read the stats stays the same once it is made.
stats=$(kubectl get secret "$release" --namespace "$namespace" --ignore-not-found --output 'go-template={{index .data "STATS_KEY" | base64decode}}')

settings=$(mktemp)
trap 'rm -f "$settings"' EXIT
cat >"$settings" <<EOF
CLERK_PUBLISHABLE_KEY=$(op read "$vault/Clerk/username")
CLERK_SECRET_KEY=$(op read "$vault/Clerk/credential")
SMTP_USERNAME=$(op read "$vault/Brevo SMTP key/login")
SMTP_PASSWORD=$(op read "$vault/Brevo SMTP key/credential")
SURREAL_ENDPOINT=$(website SURREAL_ENDPOINT)
SURREAL_PASS=$(website SURREAL_PASS)
STATS_KEY=${stats:-$(openssl rand -hex 32)}
CHAT_API_KEY=$(website STARS_CHAT_TOKEN)
CHAT_ISSUES_TOKEN=$(op read "$vault/Stars issues token/credential" || echo 'The chatbot will not report bugs.' >&2)
EOF

# Server-side, because a plain apply keeps a readable copy of the values in an annotation.
kubectl create secret generic "$release" --namespace "$namespace" --from-env-file="$settings" \
  --dry-run=client --output yaml |
  kubectl apply --server-side --field-manager=stars-deploy --filename -

helm upgrade --install "$release" deploy/chart --namespace "$namespace" \
  --values deploy/mach12/values.yaml \
  --set-string "secretVersion=$(sha256sum "$settings" | cut -c1-16)" \
  ${1:+--set-string "image.tag=$1"}
kubectl rollout status "deployment/$release" --namespace "$namespace" --timeout=5m
