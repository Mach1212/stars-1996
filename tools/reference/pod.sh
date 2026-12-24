#!/usr/bin/env bash
# Runs the original Stars! in Windows for Workgroups 3.11 in DOSBox-X in a pod, as original.sh does on
# this machine, in a namespace of its own that nothing else is in.
#
#   tools/reference/pod.sh up <name> <game folder> [arguments to Stars!]   again for another game
#   tools/reference/pod.sh do <name> <step>...     see drive.py for the steps
#   tools/reference/pod.sh get <name> <file>       a file of the game folder, on standard output
#   tools/reference/pod.sh down [name]             without a name, the whole namespace
#
# STARS_REFERENCE is the folder original.sh describes. STARS_REFERENCE_NODE names the node to run on;
# without it the cluster chooses. A node named so is used even when a taint of its own keeps others off.
set -euo pipefail

namespace=${STARS_REFERENCE_NAMESPACE:-stars-1996-test}
here=$(cd "$(dirname "$0")" && pwd)

up() {
  local game=$2 pod=original-$1
  shift 2
  : "${STARS_REFERENCE:?a folder with STARS.exe, STARS!.HLP and WINDOWS}"
  if ! run "$pod" 'test -s /work/path' 2>/dev/null; then create "$pod"; fi
  run "$pod" 'rm -rf /work/game'
  copy "$pod" "$game" /work/game
  run "$pod" "STARS_REFERENCE=/work/reference STARS_REFERENCE_DISPLAY=80 TMPDIR=/work \
    setsid bash /work/tools/original.sh start /work/game$(printf ' %q' "$@") >/work/log 2>&1 </dev/null"
}

create() {
  local pod=$1 nixpkgs selector='{}' tolerations='[]'
  kubectl create namespace "$namespace" --dry-run=client --output yaml | kubectl apply --filename - >/dev/null
  kubectl delete pod --namespace "$namespace" "$pod" --ignore-not-found >/dev/null
  if [ -n "${STARS_REFERENCE_NODE:-}" ]; then
    selector="{ kubernetes.io/hostname: $STARS_REFERENCE_NODE }"
    # Not Kubernetes' own taints, which say that the node is cordoned or in trouble.
    tolerations=$(kubectl get node "$STARS_REFERENCE_NODE" --output json | jq --compact-output \
      '[.spec.taints[]? | select(.key | startswith("node.kubernetes.io/") | not) | {key, value, effect}]')
  fi
  # The tools come from nixpkgs, in the version flake.lock names. The pod keeps them for the next game.
  nixpkgs=$(jq -r '.nodes.nixpkgs.locked | "github:\(.owner)/\(.repo)/\(.rev)"' "$here/../../flake.lock")
  kubectl apply --namespace "$namespace" --filename - >/dev/null <<EOF
apiVersion: v1
kind: Pod
metadata:
  name: $pod
  labels: { app: original }
spec:
  restartPolicy: Never
  nodeSelector: $selector
  tolerations: $tolerations
  automountServiceAccountToken: false
  terminationGracePeriodSeconds: 5
  activeDeadlineSeconds: 28800
  containers:
    - name: original
      image: docker.io/nixos/nix:2.33.0
      command: [sleep, infinity]
      env:
        - { name: NIX_CONFIG, value: "experimental-features = nix-command flakes" }
        - { name: NIXPKGS, value: "$nixpkgs" }
      resources:
        requests: { cpu: 500m, memory: 512Mi }
        limits: { cpu: 2, memory: 4Gi }
      volumeMounts: [{ name: work, mountPath: /work }]
  volumes:
    - name: work
      emptyDir: { sizeLimit: 4Gi }
EOF
  kubectl wait --namespace "$namespace" --for=condition=Ready "pod/$pod" --timeout=5m >/dev/null
  copy "$pod" "$STARS_REFERENCE" /work/reference
  copy "$pod" "$here" /work/tools
  run "$pod" 'nix shell $NIXPKGS#{bash,coreutils,gnused,util-linux,xdotool,tigervnc,imagemagick,dosbox-x,python3} \
    --command sh -c "echo \$PATH" >/work/path 2>/work/log' || { run "$pod" 'cat /work/log'; exit 1; }
}

run() {
  kubectl exec --namespace "$namespace" "$1" -- sh -c '[ ! -f /work/path ] || PATH=$(cat /work/path); '"$2"
}

copy() {
  tar --create --dereference --directory "$2" . |
    kubectl exec --namespace "$namespace" --stdin "$1" -- sh -c "mkdir -p $3 && tar --extract --directory $3"
}

steps() {
  local pod=original-$1 step drive='python3 /work/tools/drive.py 80' pending=''
  shift
  for step in "$@"; do
    case $step in
      shot:*)
        run "$pod" "$drive$pending shot:/work/shot.png && cat /work/shot.png" >"${step#shot:}"
        pending=''
        ;;
      *) pending+=$(printf ' %q' "$step") ;;
    esac
  done
  if [ -n "$pending" ]; then run "$pod" "$drive$pending"; fi
}

down() {
  if [ "$#" -eq 0 ]; then
    kubectl delete namespace "$namespace" --ignore-not-found
  else
    kubectl delete pod --namespace "$namespace" "original-$1" --ignore-not-found
  fi
}

command=${1:-}
shift || true
case $command in
  up) [ "$#" -ge 2 ] && up "$@" ;;
  do) [ "$#" -ge 2 ] && steps "$@" ;;
  get) [ "$#" -eq 2 ] && run "original-$1" "cat '/work/game/$2'" ;;
  down) down "$@" ;;
  *)
    sed -n '2,11s/^# \{0,1\}//p' "$0" >&2
    exit 2
    ;;
esac
