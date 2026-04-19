<script lang="ts">
  import { onMount } from 'svelte';
  import { toast } from '../stores/toast';
  import { getIntegrations, saveIntegrations, testDiscordWebhook, testTelegramWebhook } from '../lib/api';

  let discordUrl = $state('');
  let telegramToken = $state('');
  let telegramChatId = $state('');
  let saving = $state(false);
  let testingDiscord = $state(false);
  let testingTelegram = $state(false);
  let discordStatus: { success: boolean; at: string } | null = $state(null);
  let telegramStatus: { success: boolean; at: string } | null = $state(null);

  async function loadConfig() {
    try {
      const data = await getIntegrations();
      if (data.discord_webhook_url) discordUrl = data.discord_webhook_url;
      if (data.telegram_bot_token) telegramToken = data.telegram_bot_token;
      if (data.telegram_chat_id) telegramChatId = data.telegram_chat_id;
    } catch { /* offline */ }
  }

  async function save() {
    saving = true;
    try {
      await saveIntegrations({
        discord_webhook_url: discordUrl,
        telegram_bot_token: telegramToken,
        telegram_chat_id: telegramChatId,
      });
      toast.success('Integrations saved');
    } catch (e: any) {
      toast.error(e.message || 'Save failed');
    } finally {
      saving = false;
    }
  }

  async function testDiscord() {
    if (!discordUrl.trim()) { toast.warning('Enter a Discord webhook URL first'); return; }
    testingDiscord = true;
    try {
      const data = await testDiscordWebhook(discordUrl);
      discordStatus = { success: data.success !== false, at: new Date().toISOString() };
      if (data.success !== false) toast.success('Discord test sent');
      else toast.error(data.error || 'Discord test failed');
    } catch (e: any) {
      discordStatus = { success: false, at: new Date().toISOString() };
      toast.error(e.message || 'Discord test failed');
    } finally {
      testingDiscord = false;
    }
  }

  async function testTelegram() {
    if (!telegramToken.trim() || !telegramChatId.trim()) {
      toast.warning('Enter both bot token and chat ID');
      return;
    }
    testingTelegram = true;
    try {
      const data = await testTelegramWebhook(telegramToken, telegramChatId);
      telegramStatus = { success: data.success !== false, at: new Date().toISOString() };
      if (data.success !== false) toast.success('Telegram test sent');
      else toast.error(data.error || 'Telegram test failed');
    } catch (e: any) {
      telegramStatus = { success: false, at: new Date().toISOString() };
      toast.error(e.message || 'Telegram test failed');
    } finally {
      testingTelegram = false;
    }
  }

  onMount(loadConfig);
</script>

<div class="integration-cfg">
  <h3 class="section-title">Integrations</h3>
  <p class="section-desc">Connect Discord and Telegram to receive notifications when jobs complete or price alerts fire.</p>

  <!-- Discord -->
  <div class="integration-block">
    <div class="integration-header">
      <svg class="integration-icon" viewBox="0 0 24 24" fill="currentColor" width="18" height="18">
        <path d="M20.317 4.37a19.791 19.791 0 0 0-4.885-1.515.074.074 0 0 0-.079.037c-.21.375-.444.864-.608 1.25a18.27 18.27 0 0 0-5.487 0 12.64 12.64 0 0 0-.617-1.25.077.077 0 0 0-.079-.037A19.736 19.736 0 0 0 3.677 4.37a.07.07 0 0 0-.032.027C.533 9.046-.32 13.58.099 18.057a.082.082 0 0 0 .031.057 19.9 19.9 0 0 0 5.993 3.03.078.078 0 0 0 .084-.028c.462-.63.874-1.295 1.226-1.994a.076.076 0 0 0-.041-.106 13.107 13.107 0 0 1-1.872-.892.077.077 0 0 1-.008-.128 10.2 10.2 0 0 0 .372-.292.074.074 0 0 1 .077-.01c3.928 1.793 8.18 1.793 12.062 0a.074.074 0 0 1 .078.01c.12.098.246.198.373.292a.077.077 0 0 1-.006.127 12.299 12.299 0 0 1-1.873.892.077.077 0 0 0-.041.107c.36.698.772 1.362 1.225 1.993a.076.076 0 0 0 .084.028 19.839 19.839 0 0 0 6.002-3.03.077.077 0 0 0 .032-.054c.5-5.177-.838-9.674-3.549-13.66a.061.061 0 0 0-.031-.03z"/>
      </svg>
      <span class="integration-name">Discord</span>
    </div>
    <label class="label">Webhook URL</label>
    <input
      class="input"
      type="url"
      bind:value={discordUrl}
      placeholder="https://discord.com/api/webhooks/..."
    />
    <p class="hint">Server Settings &rarr; Integrations &rarr; Webhooks &rarr; Copy Webhook URL</p>

    {#if discordStatus}
      <div class="status" class:ok={discordStatus.success} class:fail={!discordStatus.success}>
        <span class="status-dot"></span>
        <span>{discordStatus.success ? 'Delivered' : 'Failed'}</span>
        <span class="status-time">{new Date(discordStatus.at).toLocaleString()}</span>
      </div>
    {/if}

    <button class="btn-ghost" onclick={testDiscord} disabled={testingDiscord}>
      {testingDiscord ? 'Sending...' : 'Test Discord'}
    </button>
  </div>

  <!-- Telegram -->
  <div class="integration-block">
    <div class="integration-header">
      <svg class="integration-icon" viewBox="0 0 24 24" fill="currentColor" width="18" height="18">
        <path d="M11.944 0A12 12 0 0 0 0 12a12 12 0 0 0 12 12 12 12 0 0 0 12-12A12 12 0 0 0 12 0h-.056zm4.962 7.224c.1-.002.321.023.465.14a.506.506 0 0 1 .171.325c.016.093.036.306.02.472-.18 1.898-.962 6.502-1.36 8.627-.168.9-.499 1.201-.82 1.23-.696.065-1.225-.46-1.9-.902-1.056-.693-1.653-1.124-2.678-1.8-1.185-.78-.417-1.21.258-1.91.177-.184 3.247-2.977 3.307-3.23.007-.032.014-.15-.056-.212s-.174-.041-.249-.024c-.106.024-1.793 1.14-5.061 3.345-.479.33-.913.49-1.302.48-.428-.008-1.252-.241-1.865-.44-.752-.245-1.349-.374-1.297-.789.027-.216.325-.437.893-.663 3.498-1.524 5.83-2.529 6.998-3.014 3.332-1.386 4.025-1.627 4.476-1.635z"/>
      </svg>
      <span class="integration-name">Telegram</span>
    </div>
    <label class="label">Bot Token</label>
    <input
      class="input"
      type="text"
      bind:value={telegramToken}
      placeholder="123456:ABC-DEF1234ghIkl-zyx57W2v1u123ew11"
    />
    <label class="label">Chat ID</label>
    <input
      class="input"
      type="text"
      bind:value={telegramChatId}
      placeholder="-1001234567890"
    />
    <p class="hint">Message @BotFather to create a bot, then use @userinfobot to find your chat ID</p>

    {#if telegramStatus}
      <div class="status" class:ok={telegramStatus.success} class:fail={!telegramStatus.success}>
        <span class="status-dot"></span>
        <span>{telegramStatus.success ? 'Delivered' : 'Failed'}</span>
        <span class="status-time">{new Date(telegramStatus.at).toLocaleString()}</span>
      </div>
    {/if}

    <button class="btn-ghost" onclick={testTelegram} disabled={testingTelegram}>
      {testingTelegram ? 'Sending...' : 'Test Telegram'}
    </button>
  </div>

  <!-- Save all -->
  <div class="btn-row">
    <button class="btn-primary" onclick={save} disabled={saving}>
      {saving ? 'Saving...' : 'Save Integrations'}
    </button>
  </div>
</div>

<style>
  .integration-cfg {
    max-width: 560px;
  }

  .section-title {
    font-family: var(--sans);
    font-size: 14px;
    font-weight: 600;
    letter-spacing: -0.01em;
    color: var(--text);
    margin-bottom: 4px;
  }

  .section-desc {
    font-size: 13px;
    color: var(--text-3);
    margin-bottom: 24px;
    line-height: 1.5;
  }

  .integration-block {
    padding: 20px 0;
    border-top: 0.5px solid var(--faint);
  }

  .integration-header {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 12px;
  }

  .integration-icon {
    color: var(--text-2);
  }

  .integration-name {
    font-family: var(--sans);
    font-size: 13px;
    font-weight: 600;
    color: var(--text);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .label {
    display: block;
    font-size: 12px;
    font-weight: 500;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-2);
    margin-bottom: 8px;
    margin-top: 16px;
  }

  .label:first-of-type {
    margin-top: 0;
  }

  .input {
    width: 100%;
    height: 42px;
    padding: 0 14px;
    font-size: 14px;
    font-family: var(--sans);
    color: var(--text);
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: 10px;
    outline: none;
  }

  .input:focus {
    border-color: var(--text-3);
  }

  .input::placeholder {
    color: var(--text-3);
    font-size: 12px;
  }

  .hint {
    font-size: 11px;
    color: var(--text-3);
    margin-top: 6px;
    line-height: 1.4;
  }

  .status {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 12px;
    font-size: 12px;
    font-family: var(--mono);
    color: var(--text-2);
    padding: 8px 12px;
    border-radius: 8px;
    background: var(--faint);
  }

  .status-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .status.ok .status-dot { background: var(--green); }
  .status.fail .status-dot { background: var(--red); }

  .status-time {
    margin-left: auto;
    color: var(--text-3);
    font-size: 11px;
  }

  .btn-ghost {
    height: 34px;
    padding: 0 14px;
    font-size: 12px;
    font-weight: 500;
    font-family: var(--sans);
    color: var(--text-2);
    background: none;
    border: 1px solid var(--border);
    border-radius: 8px;
    cursor: pointer;
    margin-top: 12px;
  }

  .btn-ghost:hover:not(:disabled) {
    color: var(--text);
    border-color: var(--text-3);
  }

  .btn-ghost:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .btn-row {
    margin-top: 24px;
    padding-top: 20px;
    border-top: 0.5px solid var(--faint);
  }

  .btn-primary {
    height: 38px;
    padding: 0 20px;
    font-size: 13px;
    font-weight: 500;
    font-family: var(--sans);
    color: #fff;
    background: var(--text);
    border: none;
    border-radius: 8px;
    cursor: pointer;
  }

  .btn-primary:hover:not(:disabled) {
    opacity: 0.85;
  }

  .btn-primary:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }
</style>
