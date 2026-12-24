#!/usr/bin/env bash
# Puts the original game on the cluster, where the chart looks for it.
#
#   deploy/upload-original.sh <folder with STARS.exe and STARS!.HLP> <namespace> [claim] [storage class]
#
# Both files have to be of release 2.60i.
set -euo pipefail

folder=${1:?usage: deploy/upload-original.sh <folder> <namespace> [claim] [storage class]}
namespace=${2:?which namespace?}
claim=${3:-stars-original}
class=${4:-}

sha256sum --check --quiet <<<"5770dade2db0e11918631d5c128c0bf7ab48e371f7b2267a4ff02531bb8e198e  $folder/STARS.exe"
[ -f "$folder/STARS!.HLP" ] || { echo "there is no STARS!.HLP in $folder" >&2; exit 1; }

kubectl apply --namespace "$namespace" --filename - <<EOF
apiVersion: v1
kind: PersistentVolumeClaim
metadata:
  name: $claim
spec:
  accessModes: [ReadWriteOnce]
  ${class:+storageClassName: $class}
  resources:
    requests:
      storage: 16Mi
---
apiVersion: v1
kind: Pod
metadata:
  name: $claim-upload
spec:
  restartPolicy: Never
  securityContext: { runAsNonRoot: true, runAsUser: 65532, runAsGroup: 65532, fsGroup: 65532 }
  containers:
    - name: upload
      image: docker.io/library/busybox:1.38
      command: [sleep, "600"]
      volumeMounts: [{ name: original, mountPath: /original }]
  volumes:
    - name: original
      persistentVolumeClaim: { claimName: $claim }
EOF
trap 'kubectl delete pod --namespace "$namespace" "$claim-upload" --wait=false' EXIT
kubectl wait --namespace "$namespace" --for=condition=Ready "pod/$claim-upload" --timeout=3m
tar --directory "$folder" --create 'STARS.exe' 'STARS!.HLP' |
  kubectl exec --namespace "$namespace" --stdin "$claim-upload" -- tar --directory /original --extract
kubectl exec --namespace "$namespace" "$claim-upload" -- ls -l /original
