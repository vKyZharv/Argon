<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import type { AppConfig, SettingsPayload } from "#lib/types";

  interface Props {
    onThemeChanged: () => Promise<void>;
    onError: (msg: string) => void;
  }

  let { onThemeChanged, onError }: Props = $props();

  let settingsForm = $state<AppConfig | null>(null);
  let availableThemes = $state<string[]>(["default"]);
  let configPath = $state("");
  let rpcSecretInput = $state("");
  let savingSettings = $state(false);
  let settingsNotice = $state("");
  let copiedField = $state<"" | "url" | "secret">("");
  let showSecret = $state(false);

  const rpcEndpoint = $derived.by(() => {
    if (!settingsForm) return "";
    const host = settingsForm.rpc.host.trim().replace(/\/+$/, "");
    const base = /^https?:\/\//i.test(host) ? host : `http://${host}`;
    return `${base}:${settingsForm.rpc.port}/jsonrpc`;
  });

  async function loadSettings() {
    try {
      const data = await invoke<SettingsPayload>("get_settings");
      settingsForm = data.config;
      availableThemes = data.themes;
      configPath = data.configPath;
      rpcSecretInput = data.config.rpc.secret ?? "";
      settingsNotice = "";
    } catch (e) {
      onError(String(e));
    }
  }

  $effect(() => {
    void loadSettings();
  });

  async function copyText(text: string, field: "url" | "secret") {
    if (!text) return;
    try {
      await navigator.clipboard.writeText(text);
      copiedField = field;
      setTimeout(() => {
        if (copiedField === field) copiedField = "";
      }, 1500);
    } catch (err) {
      onError(String(err));
    }
  }

  function regenerateSecret() {
    rpcSecretInput = crypto.randomUUID().replaceAll("-", "");
    settingsNotice = "New secret generated — click Save Settings and restart Argon.";
  }

  async function saveSettings(e: SubmitEvent) {
    e.preventDefault();
    if (!settingsForm || savingSettings) return;

    savingSettings = true;
    settingsNotice = "";
    onError("");
    try {
      const payload: AppConfig = {
        ...settingsForm,
        max_concurrent_downloads: Number(settingsForm.max_concurrent_downloads) || 5,
        max_connections: Number(settingsForm.max_connections) || 4,
        splits: Number(settingsForm.splits) || 4,
        rpc: {
          ...settingsForm.rpc,
          port: Number(settingsForm.rpc.port) || 6800,
          secret: rpcSecretInput.trim() || null,
        },
      };
      await invoke("save_settings", { config: payload });
      await onThemeChanged();
      settingsNotice = "Settings saved and applied.";
    } catch (err) {
      onError(String(err));
    } finally {
      savingSettings = false;
    }
  }
</script>

{#if settingsForm}
  <form class="settings-panel" onsubmit={saveSettings}>
    <section class="settings-card">
      <h3>Downloads & Concurrency</h3>

      <label>
        <span>Default Download Location</span>
        <input
          type="text"
          bind:value={settingsForm.download_directory}
          placeholder="~/Downloads"
          required
        />
      </label>

      <div class="settings-grid">
        <label>
          <span>Max Concurrent Downloads (1–16)</span>
          <input
            type="number"
            min="1"
            max="16"
            bind:value={settingsForm.max_concurrent_downloads}
          />
        </label>

        <label>
          <span>Max Connections / Server (1–16)</span>
          <input
            type="number"
            min="1"
            max="16"
            bind:value={settingsForm.max_connections}
          />
        </label>

        <label>
          <span>Splits per File (1–16)</span>
          <input
            type="number"
            min="1"
            max="16"
            bind:value={settingsForm.splits}
          />
        </label>

        <label>
          <span>Global Speed Limit (0 = unlimited)</span>
          <input
            type="text"
            bind:value={settingsForm.max_download_limit}
            placeholder="e.g. 0, 2M, 500K"
          />
        </label>
      </div>
    </section>

    <section class="settings-card">
      <h3>Appearance</h3>
      <label>
        <span>Theme (~/.config/argon/themes/)</span>
        <select bind:value={settingsForm.theme}>
          {#each availableThemes as name}
            <option value={name}>{name}</option>
          {/each}
        </select>
      </label>
    </section>

    <section class="settings-card">
      <h3>RPC Engine <span class="hint">(restart required for RPC changes)</span></h3>

      <div class="settings-grid">
        <label>
          <span>RPC Host</span>
          <input type="text" bind:value={settingsForm.rpc.host} />
        </label>
        <label>
          <span>RPC Port</span>
          <input type="number" min="1024" max="65535" bind:value={settingsForm.rpc.port} />
        </label>
      </div>

      <label>
        <span>RPC URL (for browser extensions)</span>
        <div class="input-row">
          <input type="text" value={rpcEndpoint} readonly />
          <button type="button" class="tool-btn" onclick={() => copyText(rpcEndpoint, "url")}>
            {copiedField === "url" ? "Copied" : "Copy"}
          </button>
        </div>
      </label>

      <label>
        <span>RPC Secret</span>
        <div class="input-row">
          <input
            type={showSecret ? "text" : "password"}
            bind:value={rpcSecretInput}
            placeholder="Optional token"
          />
          <button type="button" class="tool-btn" onclick={() => (showSecret = !showSecret)}>
            {showSecret ? "Hide" : "Show"}
          </button>
          <button
            type="button"
            class="tool-btn"
            disabled={!rpcSecretInput.trim()}
            onclick={() => copyText(rpcSecretInput.trim(), "secret")}
          >
            {copiedField === "secret" ? "Copied" : "Copy"}
          </button>
          <button type="button" class="tool-btn" onclick={regenerateSecret}>
            Regenerate
          </button>
        </div>
      </label>
    </section>

    <div class="settings-footer">
      <span class="config-path" title={configPath}>Config: {configPath}</span>
      <div class="settings-actions">
        {#if settingsNotice}
          <span class="save-ok">{settingsNotice}</span>
        {/if}
        <button type="submit" class="primary-btn" disabled={savingSettings}>
          {savingSettings ? "Saving..." : "Save Settings"}
        </button>
      </div>
    </div>
  </form>
{/if}
