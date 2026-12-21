<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import type { QueuedTorrent, TorrentPreview } from "#lib/types";
  import { formatBytes, isMagnet } from "#lib/utils";

  interface Props {
    customDir: string;
    onClose: () => void;
    onAdded: () => Promise<void>;
  }

  let { customDir = $bindable(""), onClose, onAdded }: Props = $props();

  let urlsInput = $state("");
  let fileName = $state("");
  let selectedTorrents = $state<QueuedTorrent[]>([]);
  let modalError = $state("");
  let parsingTorrents = $state(false);
  let submitting = $state(false);
  let isDragging = $state(false);
  let fileInputEl = $state<HTMLInputElement | null>(null);
  let dragDepth = 0;

  const urlLines = $derived(
    urlsInput
      .split("\n")
      .map((u) => u.trim())
      .filter(Boolean)
  );
  const disableRename = $derived(
    urlLines.length > 1 ||
      urlLines.some(isMagnet) ||
      selectedTorrents.length > 0
  );
  const hasEmptySelection = $derived(
    selectedTorrents.some((t) => t.selected.length === 0)
  );
  const canSubmit = $derived(
    (urlLines.length > 0 || selectedTorrents.length > 0) &&
      !hasEmptySelection &&
      !parsingTorrents
  );

  const hasFiles = (e: DragEvent) =>
    e.dataTransfer?.types?.includes("Files") ?? false;

  function onDragEnter(e: DragEvent) {
    if (!hasFiles(e)) return;
    e.preventDefault();
    dragDepth += 1;
    isDragging = true;
  }

  function onDragOver(e: DragEvent) {
    if (!hasFiles(e)) return;
    e.preventDefault();
  }

  function onDragLeave(e: DragEvent) {
    if (!hasFiles(e)) return;
    dragDepth = Math.max(0, dragDepth - 1);
    if (dragDepth === 0) isDragging = false;
  }

  function onDrop(e: DragEvent) {
    if (!hasFiles(e)) return;
    e.preventDefault();
    dragDepth = 0;
    isDragging = false;
    void queueTorrents(e.dataTransfer?.files ?? null);
  }

  async function queueTorrents(fileList: FileList | null) {
    if (!fileList || fileList.length === 0) return;
    modalError = "";
    const valid = Array.from(fileList).filter((f) =>
      f.name.toLowerCase().endsWith(".torrent")
    );

    if (valid.length === 0) {
      modalError = "Only .torrent files can be added here.";
      return;
    }

    parsingTorrents = true;
    try {
      const existing = new Set(selectedTorrents.map((t) => t.id));
      const added: QueuedTorrent[] = [];

      for (const file of valid) {
        const id = `${file.name}:${file.size}`;
        if (existing.has(id)) continue;
        const bytes = Array.from(new Uint8Array(await file.arrayBuffer()));
        const preview = await invoke<TorrentPreview>("inspect_torrent", { bytes });
        added.push({
          id,
          fileName: file.name,
          bytes,
          preview,
          selected: preview.files.map((f) => f.index),
        });
      }

      if (added.length > 0) {
        selectedTorrents = [...selectedTorrents, ...added];
      }
    } catch (err) {
      modalError = `Failed to read torrent: ${String(err)}`;
    } finally {
      parsingTorrents = false;
    }
  }

  function toggleFile(id: string, index: number) {
    selectedTorrents = selectedTorrents.map((t) => {
      if (t.id !== id) return t;
      const next = t.selected.includes(index)
        ? t.selected.filter((i) => i !== index)
        : [...t.selected, index];
      return { ...t, selected: next };
    });
  }

  function setAllFiles(id: string, checked: boolean) {
    selectedTorrents = selectedTorrents.map((t) =>
      t.id === id
        ? { ...t, selected: checked ? t.preview.files.map((f) => f.index) : [] }
        : t
    );
  }

  function selectedBytes(t: QueuedTorrent): number {
    const picked = new Set(t.selected);
    return t.preview.files
      .filter((f) => picked.has(f.index))
      .reduce((sum, f) => sum + f.length, 0);
  }

  function removeTorrent(id: string) {
    selectedTorrents = selectedTorrents.filter((t) => t.id !== id);
  }

  async function handleSubmit(e: SubmitEvent) {
    e.preventDefault();
    if (!canSubmit || submitting) return;

    submitting = true;
    modalError = "";
    const dir = customDir.trim() || null;
    try {
      for (const t of selectedTorrents) {
        const allSelected = t.selected.length === t.preview.files.length;
        await invoke("add_torrent", {
          bytes: t.bytes,
          customDir: dir,
          selectFiles: allSelected ? null : t.selected,
        });
      }

      for (const u of urlLines) {
        const rename =
          !disableRename && !isMagnet(u) ? fileName.trim() || null : null;
        await invoke("add_download", {
          url: u,
          customDir: dir,
          fileName: rename,
        });
      }

      await onAdded();
    } catch (err) {
      modalError = String(err);
    } finally {
      submitting = false;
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
  <div
    class="modal"
    class:drop-active={isDragging}
    role="dialog"
    aria-modal="true"
    tabindex="-1"
    ondragenter={onDragEnter}
    ondragover={onDragOver}
    ondragleave={onDragLeave}
    ondrop={onDrop}
  >
    <div class="modal-head">
      <h2>New Download Task</h2>
      <button class="icon-btn" onclick={onClose}>✕</button>
    </div>

    <form onsubmit={handleSubmit}>
      <label>
        <span>Download URLs / Magnet Links (one per line)</span>
        <textarea
          rows="4"
          placeholder="https://example.com/archive.zip&#10;magnet:?xt=urn:btih:..."
          bind:value={urlsInput}
        ></textarea>
      </label>

      <div
        class="dropzone"
        class:dragging={isDragging}
        role="button"
        tabindex="0"
        onclick={() => fileInputEl?.click()}
        onkeydown={(e) => {
          if (e.key === "Enter" || e.key === " ") {
            e.preventDefault();
            fileInputEl?.click();
          }
        }}
      >
        <input
          bind:this={fileInputEl}
          type="file"
          accept=".torrent,application/x-bittorrent"
          multiple
          hidden
          onchange={async (e) => {
            const input = e.currentTarget as HTMLInputElement;
            await queueTorrents(input.files);
            input.value = "";
          }}
        />
        <span>Drop .torrent files here or click to browse</span>
      </div>

      {#if parsingTorrents}
        <div class="torrent-status">Reading torrent metadata…</div>
      {/if}

      {#if modalError}
        <div class="modal-error">{modalError}</div>
      {/if}

      {#each selectedTorrents as t (t.id)}
        <div class="torrent-preview">
          <div class="torrent-preview-head">
            <div>
              <div class="torrent-title">{t.preview.name}</div>
              <div class="torrent-sub">
                {#if t.selected.length === 0}
                  Select at least 1 file
                {:else}
                  Loaded · {t.selected.length}/{t.preview.files.length} files selected
                  ({formatBytes(selectedBytes(t))} / {formatBytes(t.preview.totalLength)})
                {/if}
              </div>
            </div>
            <div class="torrent-head-actions">
              <button type="button" class="mini-btn" onclick={() => setAllFiles(t.id, true)}>All</button>
              <button type="button" class="mini-btn" onclick={() => setAllFiles(t.id, false)}>None</button>
              <button type="button" class="icon-btn danger" onclick={() => removeTorrent(t.id)}>×</button>
            </div>
          </div>

          <div class="torrent-file-list">
            {#each t.preview.files as f (f.index)}
              <label class="file-row">
                <input
                  type="checkbox"
                  checked={t.selected.includes(f.index)}
                  onchange={() => toggleFile(t.id, f.index)}
                />
                <span class="file-path" title={f.path}>{f.path}</span>
                <span class="file-size">{formatBytes(f.length)}</span>
              </label>
            {/each}
          </div>
        </div>
      {/each}

      <div class="field-row">
        <label>
          <span>Save Directory (optional)</span>
          <input type="text" placeholder="Default download folder" bind:value={customDir} />
        </label>
        <label>
          <span>Rename File (single URL)</span>
          <input
            type="text"
            placeholder={disableRename ? "Disabled for batch, magnet, or .torrent" : "Keep original name"}
            bind:value={fileName}
            disabled={disableRename}
          />
        </label>
      </div>

      <div class="modal-actions">
        <button type="button" class="tool-btn" onclick={onClose}>Cancel</button>
        <button type="submit" class="primary-btn" disabled={submitting || !canSubmit}>
          {submitting ? "Queueing..." : "Start Download"}
        </button>
      </div>
    </form>
  </div>
</div>
