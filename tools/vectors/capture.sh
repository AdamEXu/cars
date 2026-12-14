#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
chair=${1:-.specs/ref/ChairPlay}
host=${2:-linux-host}
chair_pin=f70368f9f1ea7046c436b772ba361d93dc86f9b7
diplay_pin=28d6002ba00320f0ba745212160b08759e4f60b9
scratch=$(ssh "$host" 'mktemp -d /tmp/cars-vectors.XXXXXXXX')
[[ $scratch =~ ^/tmp/cars-vectors\.[[:alnum:]]{8}$ ]]
trap 'ssh "$host" rm -rf -- "$scratch"' EXIT
core=shared/src/main/java/com/shilapi/xcertplay
git -C "$chair/upstream" archive "$diplay_pin:$core" airplay iap2 mfi compat/Base64Compat.kt \
    media/TouchLatencyProbe.kt 'transport/Iap2*.kt' transport/{BlockingDuplexByteStream,I2cTransport,VehicleSpeedNmea,IphoneUsbHost,LockdownPlistChannel,LockdownPairRecord}.kt |
    ssh "$host" cd "$scratch" '&& mkdir core && tar -xf - -C core'
git -C "$chair" archive "$chair_pin" src/shim/kotlin/android \
    src/main/kotlin/com/shilapi/xcertplay/transport/Iap2IdentificationClient.kt |
    ssh "$host" cd "$scratch" '&& tar -xf -'
scp -q tools/vectors/{*.kt,prepare.py,generate.sh} "$host:$scratch/"
scp -q testdata/airplay/{info-transcript.txt,info-icon.png} "$host:$scratch/"
ssh "$host" cd "$scratch" '&& bash generate.sh'
mkdir -p testdata/vectors
scp -q "$host:$scratch/first/*.json" testdata/vectors/
