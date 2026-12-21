<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import type { HistoryEntry } from "#lib/types";

  interface Props {
    target: HistoryEntry;
    onClose: () => void;
    onResumed: () => Promise<void>;
  }

  let { target, onClose, onResumed }: Props = $props();

  let refreshUrlInput = $state("");
  let refreshing = $state(false);
  let modalError = $state("");

  async function handleSubmit(e: SubmitEvent) {
    e.preventDefault();
    if (!refreshUrlInput.trim() || refreshing) return;

    refreshing = true;
    modalError = "";
    try {
      await invoke("resume_with_new_url", {
        newUrl: refreshUrlInput.trim(),
        existingFilePath: target.path,
      });
      await onResumed();
    } catch (err) {
      modalError = String(err);
    } finally {
      refreshing = false;
    }
  }
</script>

<div
  class="backdrop"
  role="presentation"
  onclick={(e) => {
    if (e.target === e.currentTarget) onClose();
  }}
>
  <div class="modal" role="dialog" aria-modal="true" tabindex="-1">
    <div class="modal-head">
      <h2>Resume with New Link</h2>
      <button class="icon-btn" onclick={onClose}>✕</button>
    </div>

    <form onsubmit={handleSubmit}>
      <label>
        <span>Target File</span>
        <input type="text" value={target.path} disabled />
      </label>

      <label>
        <span>Fresh Download URL</span>
        <input
          type="url"
          placeholder="https://..."
          bind:value={refreshUrlInput}
          required
        />
      </label>

      {#if modalError}
        <div class="modal-error">{modalError}</div>
      {/if}

      <div class="modal-actions">
        <button type="button" class="tool-btn" onclick={onClose}>Cancel</button>
        <button type="submit" class="primary-btn" disabled={refreshing || !refreshUrlInput.trim()}>
          {refreshing ? "Resuming..." : "Resume Download"}
        </button>
      </div>
    </form>
  </div>
</div>
