# Oracle Ampere A1 Provisioning Runbook — HackTheCart

## Why Oracle Ampere A1
Oracle Cloud Always-Free tier allows up to 4 OCPU + 24GB RAM ARM64 at $0/month forever.
Single instance carries the entire HackTheCart Phase 1 workload.

## Prerequisites
1. Oracle Cloud account with Always-Free tier active.
2. `oci-cli` installed and configured: `bash -c "$(curl -L https://raw.githubusercontent.com/oracle/oci-cli/master/scripts/install/install.sh)"`
3. SSH keypair at `~/.ssh/id_ed25519` and `~/.ssh/id_ed25519.pub`.
4. VCN with public subnet created in `us-ashburn-1`.
5. Security List allowing inbound TCP 22, 80, 443 from 0.0.0.0/0.

## Capacity Reality
ARM A1 capacity in Ashburn is contended. The provision script auto-retries every
5 minutes for 24 hours. For more aggressive retry, see the alternative tool:
`https://github.com/hitrov/oci-arm-host-capacity` (Node.js daemon, sub-minute retry).

## Run
```bash
export OCI_COMPARTMENT_ID="ocid1.compartment.oc1..xxxxx"
export OCI_SUBNET_ID="ocid1.subnet.oc1.iad.xxxxx"
export OCI_AD="Tpeb:US-ASHBURN-AD-1"
bash hackthecart/infra/oracle/provision.sh
```

## Verification
After provision completes:
```bash
ssh ubuntu@<reserved-ip> "lscpu | grep 'Model name'"      # → Neoverse-N1
ssh ubuntu@<reserved-ip> "free -h | grep Mem"             # → ~24G
ssh ubuntu@<reserved-ip> "df -h /var/lib/postgresql"      # → 50G
ssh ubuntu@<reserved-ip> "sudo iptables -L INPUT -n"      # → DROP policy + ACCEPT 22/80/443
```

## Dual Firewall
- Layer 1: OCI Security List (set up manually in console or via Terraform).
- Layer 2: iptables on the host (applied by cloud-init, persisted via netfilter-persistent).

## Snapshots
Manual block volume backup: `oci bv backup create --volume-id <id> --type FULL`.
Schedule: weekly cron from operator workstation.

## Disaster Recovery
Lose the instance? Re-run `provision.sh` and re-attach the existing block volume
by passing `OCI_EXISTING_VOLUME_ID=...` (extension TBD in Wave 6).
