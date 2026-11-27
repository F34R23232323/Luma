<script lang="ts">
  import { api, relative } from './types';
  import Icon from './Icon.svelte';
  import Modal from './Modal.svelte';
  let {
    image,
    share,
    album,
    changed = () => {}
  }: {
    image: string;
    share?: string | null;
    album?: string | null;
    changed?: () => void;
  } = $props();
  type Comment = {
    id: string;
    body: string;
    author: string;
    created_at: string;
    can_delete: boolean;
  };
  type Thread = {
    available: boolean;
    enabled: boolean;
    owner: boolean;
    signed_in: boolean;
    comments: Comment[];
  };
  let thread = $state<Thread | null>(null),
    body = $state(''),
    page = $state(0),
    busy = $state(false),
    error = $state(''),
    removing = $state<Comment | null>(null),
    reason = $state('');
  const query = $derived(
    '?' +
      new URLSearchParams({
        ...(share ? { share } : {}),
        ...(album ? { album } : {}),
        page: String(page)
      })
  );
  $effect(() => {
    image;
    query;
    void load();
  });
  async function load() {
    try {
      const id = image;
      const result = await api<Thread>('/public/' + id + '/comments' + query);
      if (id === image) thread = result;
    } catch {
      thread = null;
    }
  }
  async function post() {
    busy = true;
    error = '';
    try {
      await api('/public/' + image + '/comments' + query, 'POST', { body });
      body = '';
      await load();
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  async function toggle() {
    busy = true;
    try {
      await api('/images/' + image, 'PATCH', { comments_enabled: !thread?.enabled });
      await load();
      changed();
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  async function remove() {
    if (!removing) return;
    busy = true;
    try {
      await api('/public/' + image + '/comments/' + removing.id, 'DELETE', { reason });
      removing = null;
      await load();
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
</script>

{#if thread?.available && (thread.enabled || thread.owner)}<section
    class="comments"
    aria-label="Image discussion"
  >
    <div class="discussion-heading">
      <h3><Icon name="message" size={18} />A little conversation</h3>
      {#if thread.owner}<button
          class="toggle"
          role="switch"
          aria-label="Allow comments on this image"
          aria-checked={thread.enabled}
          class:active={thread.enabled}
          disabled={busy}
          onclick={toggle}
        >
          <span></span>
        </button>{/if}
    </div>
    <p class="form-hint">
      {thread.enabled
        ? 'Anyone who can view this image can read its comments. Sign-in is required to write.'
        : 'Enable comments to invite people with image access into the conversation.'}
    </p>
    {#if error}<p class="inline-error" role="alert">{error}</p>{/if}
    {#if thread.enabled}
      {#each thread.comments as comment}<article>
          <div>
            <strong>{comment.author}</strong><small>
              {relative(comment.created_at)}
            </small>{#if comment.can_delete}<button
                class="icon-button"
                aria-label={'Remove comment by ' + comment.author}
                onclick={() => {
                  removing = comment;
                  reason = '';
                  error = '';
                }}
              >
                <Icon name="trash" size={14} />
              </button>{/if}
          </div>
          <p>{comment.body}</p>
        </article>{:else}<p class="quiet">
          No comments yet. Start with something thoughtful.
        </p>{/each}
      {#if page > 0 || thread.comments.length === 50}<div class="discussion-pages">
          <button class="button small" disabled={page === 0} onclick={() => page--}>
            Previous
          </button><span>Page {page + 1}</span><button
            class="button small"
            disabled={thread.comments.length < 50}
            onclick={() => page++}
          >
            Next
          </button>
        </div>{/if}
      {#if thread.signed_in}<form
          onsubmit={(e) => {
            e.preventDefault();
            post();
          }}
        >
          <label>
            Add a comment<textarea
              maxlength="2000"
              required
              rows="3"
              bind:value={body}
              placeholder="Share a thought…"></textarea>
          </label><button class="button small" disabled={busy || !body.trim()}>
            {busy ? 'Posting…' : 'Post comment'}
          </button>
        </form>{:else}<a class="button small" href="/" target="_blank" rel="noopener">
          Sign in to comment<Icon name="external" size={14} />
        </a><button class="text-button" onclick={load}>Refresh sign-in</button>{/if}
    {/if}
  </section>{/if}
{#if removing}<Modal
    title="Remove this comment?"
    subtitle="Authors can remove their comments. Image owners and moderators must give a reason when removing someone else's comment."
    close={() => (removing = null)}
  >
    <label>
      Reason<textarea bind:value={reason} maxlength="1000" rows="3"></textarea>
    </label>{#if error}<p class="inline-error" role="alert">{error}</p>{/if}
    <div class="modal-actions">
      <button class="button" onclick={() => (removing = null)}>Cancel</button><button
        class="button danger"
        disabled={busy}
        onclick={remove}
      >
        Remove comment
      </button>
    </div>
  </Modal>{/if}

<style>
  .comments {
    margin-top: 26px;
    padding-top: 24px;
    border-top: 1px solid var(--line);
    text-align: left;
  }
  .discussion-heading,
  .discussion-heading h3 {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .discussion-heading {
    justify-content: space-between;
  }
  .discussion-heading h3 {
    font-size: 14px;
  }
  .discussion-heading :global(svg) {
    color: var(--accent-ink, var(--accent));
  }
  .form-hint {
    line-height: 1.8;
    margin: 12px 0;
  }
  article {
    border-bottom: 1px solid var(--line-soft);
    padding: 18px 0;
  }
  article > div {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  article strong {
    font-size: 12px;
  }
  article small,
  .quiet,
  .discussion-pages {
    font-size: 11px;
    color: var(--muted);
  }
  article button {
    margin-left: auto;
  }
  article p {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    line-height: 1.8;
    font-size: 13px;
    margin: 8px 0;
  }
  .quiet {
    padding: 20px 0;
    line-height: 1.8;
  }
  form {
    margin-top: 20px;
  }
  form .button {
    margin-top: 10px;
  }
  .discussion-pages {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    margin: 15px 0;
  }
  .text-button {
    margin-left: 14px;
  }
</style>
