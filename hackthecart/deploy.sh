#!/bin/bash
# HackTheCart Atomic Deploy — clean build + full replace
# Usage: bash deploy.sh
# Requires: ssh, tar

SSH_KEY="$HOME/.ssh/hackthecart_deploy"
SERVER="root@204.168.219.219"
REMOTE_DIR="/home/hackthecart/web/dist"
LOCAL_DIR="e:/Nixe/hackthecart/web/dist"

echo "=== HackTheCart Atomic Deploy ==="

# 1. Clean build (remove stale caches)
echo "Clean building..."
rm -rf "$LOCAL_DIR" "e:/Nixe/hackthecart/web/.astro" "e:/Nixe/hackthecart/web/node_modules/.vite" 2>/dev/null
cd "e:/Nixe/hackthecart/web" && npm run build 2>&1 | tail -1

# 2. Tar entire dist
echo "Packing..."
cd "$LOCAL_DIR"
tar czf /tmp/htc_deploy.tar.gz .
SIZE=$(ls -lh /tmp/htc_deploy.tar.gz | awk '{print $5}')
echo "Bundle: $SIZE"

# 3. Upload + atomic replace (rm old, extract new)
echo "Deploying..."
scp -i "$SSH_KEY" -o StrictHostKeyChecking=no /tmp/htc_deploy.tar.gz "$SERVER:/tmp/" 2>/dev/null
ssh -i "$SSH_KEY" -o StrictHostKeyChecking=no "$SERVER" \
  "rm -rf $REMOTE_DIR/* && tar xzf /tmp/htc_deploy.tar.gz -C $REMOTE_DIR/ && rm /tmp/htc_deploy.tar.gz"

echo "=== Deployed (full atomic replace) ==="
