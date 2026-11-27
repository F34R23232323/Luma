<script lang="ts">
  import Modal from './Modal.svelte';
  import { api } from './types';
  let { image, share, album }: { image: string; share?: string | null; album?: string | null } =
    $props();
  let open = $state(false),
    reason = $state(''),
    busy = $state(false),
    error = $state(''),
    sent = $state(false);
  async function submit() {
    busy = true;
    error = '';
    try {
      await api('/images/' + image + '/report', 'POST', { reason, share, album });
      sent = true;
      open = false;
      reason = '';
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
</script>

<button
  class="text-button"
  onclick={() => {
    open = true;
    error = '';
  }}
  disabled={sent}
>
  {sent ? 'Report submitted' : 'Report image'}
</button>
{#if open}<Modal
    title="Report this image"
    subtitle="Sign in to submit a report. Moderators can review the image and your explanation."
    close={() => (open = false)}
  >
    <form
      onsubmit={(event) => {
        event.preventDefault();
        submit();
      }}
    >
      <label>
        What should we review?<textarea
          required
          minlength="5"
          maxlength="2000"
          rows="4"
          bind:value={reason}></textarea>
      </label>{#if error}<p class="inline-error" role="alert">{error}</p>{/if}
      <div class="modal-actions">
        <button type="button" class="button" onclick={() => (open = false)}>Cancel</button><button
          class="button primary"
          disabled={busy}
        >
          {busy ? 'Submitting…' : 'Submit report'}
        </button>
      </div>
    </form>
  </Modal>{/if}
