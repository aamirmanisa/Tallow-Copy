#!/bin/bash
# Quick deploy — build + tar + upload + extract
# Usage: bash deploy_web.sh
SSH_KEY="$HOME/.ssh/hackthecart_deploy"
SERVER="root@204.168.219.219"

echo "Building..."
cd "e:/Nixe/hackthecart/web" && npm run build 2>&1 | tail -1

echo "Packing..."
tar czf /tmp/dist.tar.gz -C dist .

echo "Uploading..."
scp -i "$SSH_KEY" /tmp/dist.tar.gz "$SERVER:/tmp/"

echo "Deploying..."
ssh -i "$SSH_KEY" "$SERVER" 'rm -rf /home/hackthecart/web/dist && mkdir -p /home/hackthecart/web/dist && tar xzf /tmp/dist.tar.gz -C /home/hackthecart/web/dist/'

echo "Done!"
