#!/usr/bin/env bash
# Puts the original game on the cluster, where the chart looks for it.
#
#   deploy/upload-original.sh <folder with STARS.exe and STARS!.HLP> <namespace> [claim] [storage class]
#
# Both files have to be of release 2.60i. A folder WINDOWS and a STARS.INI beside them go along, for the
# chatbot to run the original in DOSBox. STARS_NODE names the node to do it on, which is where the volume
# then stays if volumes belong to a node.
set -euo pipefail

folder=${1:?usage: deploy/upload-original.sh <folder> <namespace> [claim] [storage class]}
namespace=${2:?which namespace?}
claim=${3:-stars-original}
class=${4:-}

sha256sum --check --quiet <<<"5770dade2db0e11918631d5c128c0bf7ab48e371f7b2267a4ff02531bb8e198e  $folder/STARS.exe"
[ -f "$folder/STARS!.HLP" ] || { echo "there is no STARS!.HLP in $folder" >&2; exit 1; }
files=('STARS.exe' 'STARS!.HLP')
for more in WINDOWS STARS.INI; do
  if [ -e "$folder/$more" ]; then files+=("$more"); fi
done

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
      storage: 32Mi
---
apiVersion: v1
kind: Pod
metadata:
  name: $claim-upload
spec:
  restartPolicy: Never
  ${STARS_NODE:+nodeSelector: { kubernetes.io/hostname: $STARS_NODE\}}
  ${STARS_NODE:+tolerations: [{ operator: Exists \}]}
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
tar --directory "$folder" --create "${files[@]}" |
  kubectl exec --namespace "$namespace" --stdin "$claim-upload" -- tar --directory /original --extract
kubectl exec --namespace "$namespace" "$claim-upload" -- ls -l /original
