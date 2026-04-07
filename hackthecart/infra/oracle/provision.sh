#!/usr/bin/env bash
# provision.sh — Oracle Cloud Ampere A1 Always-Free provisioning for HackTheCart
# Target: us-ashburn-1, VM.Standard.A1.Flex (4 OCPU, 24GB RAM), Ubuntu 24.04 ARM64
# Requires: oci-cli authenticated as user with COMPUTE_INSTANCE_CREATE permission
set -euo pipefail

: "${OCI_COMPARTMENT_ID:?Set OCI_COMPARTMENT_ID to target compartment OCID}"
: "${OCI_SUBNET_ID:?Set OCI_SUBNET_ID to target VCN subnet OCID}"
: "${OCI_SSH_PUBLIC_KEY_PATH:=$HOME/.ssh/id_ed25519.pub}"

REGION="us-ashburn-1"
AVAILABILITY_DOMAIN="${OCI_AD:-Tpeb:US-ASHBURN-AD-1}"
SHAPE="VM.Standard.A1.Flex"
OCPUS=4
MEMORY_GB=24
BOOT_VOLUME_GB=150
BLOCK_VOLUME_GB=50
DISPLAY_NAME="hackthecart-prod"
IMAGE_OS="Canonical Ubuntu"
IMAGE_OS_VERSION="24.04"

echo "[1/7] Resolving latest Ubuntu 24.04 ARM64 image in $REGION..."
IMAGE_ID=$(oci compute image list \
  --compartment-id "$OCI_COMPARTMENT_ID" \
  --operating-system "$IMAGE_OS" \
  --operating-system-version "$IMAGE_OS_VERSION" \
  --shape "$SHAPE" \
  --sort-by TIMECREATED --sort-order DESC \
  --query 'data[0].id' --raw-output)
echo "    Image: $IMAGE_ID"

echo "[2/7] Reserving public IP..."
RESERVED_IP_ID=$(oci network public-ip create \
  --compartment-id "$OCI_COMPARTMENT_ID" \
  --lifetime RESERVED \
  --display-name "hackthecart-ip" \
  --query 'data.id' --raw-output)
RESERVED_IP_ADDR=$(oci network public-ip get --public-ip-id "$RESERVED_IP_ID" \
  --query 'data."ip-address"' --raw-output)
echo "    Reserved IP: $RESERVED_IP_ADDR"

echo "[3/7] Launching A1 instance with auto-retry (capacity is scarce)..."
ATTEMPT=0
MAX_ATTEMPTS=288  # 24 hours at 5-min intervals
INSTANCE_ID=""
while [ $ATTEMPT -lt $MAX_ATTEMPTS ]; do
  ATTEMPT=$((ATTEMPT + 1))
  echo "    Attempt $ATTEMPT/$MAX_ATTEMPTS..."
  if INSTANCE_ID=$(oci compute instance launch \
      --availability-domain "$AVAILABILITY_DOMAIN" \
      --compartment-id "$OCI_COMPARTMENT_ID" \
      --shape "$SHAPE" \
      --shape-config "{\"ocpus\":$OCPUS,\"memoryInGBs\":$MEMORY_GB}" \
      --image-id "$IMAGE_ID" \
      --subnet-id "$OCI_SUBNET_ID" \
      --display-name "$DISPLAY_NAME" \
      --ssh-authorized-keys-file "$OCI_SSH_PUBLIC_KEY_PATH" \
      --boot-volume-size-in-gbs "$BOOT_VOLUME_GB" \
      --user-data-file hackthecart/infra/oracle/cloud-init.yaml \
      --wait-for-state RUNNING \
      --query 'data.id' --raw-output 2>/tmp/oci-launch.err); then
    echo "    Instance launched: $INSTANCE_ID"
    break
  fi
  if grep -q "Out of host capacity" /tmp/oci-launch.err; then
    echo "    Out of capacity, sleeping 300s..."
    sleep 300
    continue
  fi
  cat /tmp/oci-launch.err
  exit 1
done
[ -z "$INSTANCE_ID" ] && { echo "Failed after $MAX_ATTEMPTS attempts"; exit 1; }

echo "[4/7] Attaching reserved public IP..."
VNIC_ID=$(oci compute instance list-vnics --instance-id "$INSTANCE_ID" \
  --query 'data[0].id' --raw-output)
PRIVATE_IP_ID=$(oci network private-ip list --vnic-id "$VNIC_ID" \
  --query 'data[0].id' --raw-output)
oci network public-ip update --public-ip-id "$RESERVED_IP_ID" \
  --private-ip-id "$PRIVATE_IP_ID"

echo "[5/7] Creating 50GB block volume..."
VOLUME_ID=$(oci bv volume create \
  --availability-domain "$AVAILABILITY_DOMAIN" \
  --compartment-id "$OCI_COMPARTMENT_ID" \
  --display-name "hackthecart-pgdata" \
  --size-in-gbs "$BLOCK_VOLUME_GB" \
  --vpus-per-gb 10 \
  --wait-for-state AVAILABLE \
  --query 'data.id' --raw-output)
echo "    Volume: $VOLUME_ID"

echo "[6/7] Attaching volume as paravirtualized device..."
oci compute volume-attachment attach-paravirtualized-volume \
  --instance-id "$INSTANCE_ID" \
  --volume-id "$VOLUME_ID" \
  --device /dev/oracleoci/oraclevdb \
  --wait-for-state ATTACHED

echo "[7/7] Done."
echo "    Instance ID:    $INSTANCE_ID"
echo "    Public IP:      $RESERVED_IP_ADDR"
echo "    SSH:            ssh ubuntu@$RESERVED_IP_ADDR"
echo "    Block volume:   /dev/oracleoci/oraclevdb (mount at /var/lib/postgresql)"
