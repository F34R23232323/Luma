<script lang="ts">
  import { customSelect } from '#lib/custom-select.ts';
  import { onMount } from 'svelte';
  import { api, date, type User } from './types';
  import Icon from './Icon.svelte';
  import Modal from './Modal.svelte';
  let { user, toast, changed }: { user: User; toast: (s: string) => void; changed: () => void } =
    $props();
  const can = (p: string) => user.permissions.includes('*') || user.permissions.includes(p);
  type Policy = {
    default_uploads: {
      visibility: string;
      format: string;
      quality: number;
      filename_pattern: string;
      duplicates: string;
      retain_metadata: boolean;
    };
    registration: string;
    email_verification: boolean;
    username_login: boolean;
    trash_days: number;
    max_folder_depth: number;
    announcements: string[];
    maintenance: boolean;
    comments: boolean;
    explore: boolean;
    guest_uploads: boolean;
    upload_requests: boolean;
    guest_owner: string | null;
    guest_max_bytes: number;
    guest_daily_limit: number;
    ocr: boolean;
    perceptual_hashing: boolean;
    analytics: boolean;
    analytics_geo: boolean;
    analytics_referrers: boolean;
    max_upload_bytes: number;
    uploads_per_minute: number;
    api_requests_per_minute: number;
    daily_upload_limit: number;
    monthly_bandwidth_limit: number;
  };
  type Role = { name: string; permissions: string[]; builtin: boolean; users: number };
  let policy = $state<Policy | null>(null),
    mail = $state(false),
    roles = $state<Role[]>([]),
    permissions = $state<string[]>([]);
  let invitations = $state<
    { id: string; email: string; role: string; expires_at: string; used_at: string | null }[]
  >([]);
  let busy = $state(false),
    error = $state(''),
    modal = $state(''),
    email = $state(''),
    role = $state('user'),
    days = $state(7),
    link = $state(''),
    roleName = $state(''),
    selected = $state<string[]>([]);
  async function load() {
    try {
      if (can('admin:settings')) {
        const r = await api<{ policy: Policy; mail_available: boolean }>('/admin/policy');
        policy = r.policy;
        mail = r.mail_available;
      }
      if (can('admin:users') || can('admin:roles')) {
        const r = await api<{ roles: Role[]; permissions: string[] }>('/admin/roles');
        roles = r.roles;
        permissions = r.permissions;
      }
      if (can('admin:users')) invitations = await api('/admin/invitations');
    } catch (e) {
      error = (e as Error).message;
    }
  }
  onMount(load);
  async function savePolicy() {
    busy = true;
    error = '';
    try {
      await api('/admin/policy', 'PATCH', policy);
      toast('Instance policies saved');
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  async function submit() {
    busy = true;
    error = '';
    try {
      if (modal === 'invite') {
        const r = await api<{ url: string }>('/admin/invitations', 'POST', { email, role, days });
        link = r.url;
        modal = 'link';
        await load();
        return;
      }
      await api('/admin/roles', 'POST', { name: roleName, permissions: selected });
      modal = '';
      await load();
      changed();
      toast('Role saved');
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  async function removeRole(name: string) {
    try {
      await api(`/admin/roles/${encodeURIComponent(name)}`, 'DELETE');
      await load();
      toast('Role removed');
    } catch (e) {
      toast((e as Error).message);
    }
  }
  async function revoke(id: string) {
    try {
      await api(`/admin/invitations/${id}`, 'DELETE');
      await load();
      toast('Invitation revoked');
    } catch (e) {
      toast((e as Error).message);
    }
  }
</script>

{#if policy}<section class="panel governance">
    <div class="section-heading">
      <div>
        <h3>Registration & account policies</h3>
        <p>Stored in the database. Changes apply immediately to this deployment.</p>
      </div>
      <span class="status-pill">{mail ? 'Email configured' : 'SMTP not configured'}</span>
    </div>
    <form
      onsubmit={(e) => {
        e.preventDefault();
        savePolicy();
      }}
    >
      <div class="policy-grid">
        <label>
          Default upload visibility<select
            use:customSelect={policy.default_uploads.visibility}
            bind:value={policy.default_uploads.visibility}
          >
            <option value="private">Private</option><option value="unlisted">
              Unlisted
            </option><option value="public">Public</option>
          </select>
        </label>
        <label>
          Default output format<select
            use:customSelect={policy.default_uploads.format}
            bind:value={policy.default_uploads.format}
          >
            <option value="original">Keep original format</option><option value="png">
              PNG
            </option><option value="jpg">JPG</option><option value="webp">WebP</option><option
              value="gif"
            >
              GIF
            </option>
          </select>
        </label>
        <label>
          Default quality<input
            type="number"
            min="1"
            max="100"
            bind:value={policy.default_uploads.quality}
          />
        </label>
        <label>
          Default filename pattern<input
            maxlength="120"
            bind:value={policy.default_uploads.filename_pattern}
          />
        </label>
        <label>
          Duplicate uploads<select
            use:customSelect={policy.default_uploads.duplicates}
            bind:value={policy.default_uploads.duplicates}
          >
            <option value="keep">Keep</option><option value="skip">
              Reuse an existing image
            </option><option value="reject">Reject</option>
          </select>
        </label>
        <p class="form-hint">
          Instance upload defaults apply to accounts without personal settings. Folder and profile
          settings can override them. Filename patterns accept {'{name}'}, {'{id}'}, {'{date}'} and date
          parts.
        </p>
        <label>
          Registration<select
            use:customSelect={policy.registration}
            bind:value={policy.registration}
          >
            <option value="disabled">Disabled · administrator-created accounts</option><option
              value="invitation"
            >
              Invitation only
            </option><option value="approval">Public requests · approval required</option><option
              value="public"
            >
              Public registration
            </option>
          </select>
        </label><label>
          Trash retention (days)<input
            type="number"
            min="1"
            max="365"
            required
            bind:value={policy.trash_days}
          />
        </label>
      </div>
      <div class="setting-row">
        <div>
          <h4>Require email verification</h4>
          <p>New accounts must verify an email before signing in. Requires SMTP.</p>
        </div>
        <button
          class="toggle"
          type="button"
          role="switch"
          aria-label="Require email verification"
          aria-checked={policy.email_verification}
          class:active={policy.email_verification}
          onclick={() => {
            if (policy) policy.email_verification = !policy.email_verification;
          }}
        >
          <span></span>
        </button>
      </div>
      <div class="setting-row">
        <div>
          <h4>Username sign-in</h4>
          <p>Allow a unique username in addition to an email address.</p>
        </div>
        <button
          class="toggle"
          type="button"
          role="switch"
          aria-label="Username sign-in"
          aria-checked={policy.username_login}
          class:active={policy.username_login}
          onclick={() => {
            if (policy) policy.username_login = !policy.username_login;
          }}
        >
          <span></span>
        </button>
      </div>
      <div class="policy-grid">
        <label>
          Maximum folder depth<input
            type="number"
            min="1"
            max="100"
            required
            bind:value={policy.max_folder_depth}
          />
        </label>
      </div>
      <h4>Delivery & upload limits</h4>
      <div class="policy-grid">
        <label>
          Maximum image bytes<input
            type="number"
            min="0"
            step="1"
            required
            bind:value={policy.max_upload_bytes}
          /><small>Zero uses the operator's configured ceiling.</small>
        </label>
        <label>
          Uploads per minute<input
            type="number"
            min="1"
            max="1000"
            step="1"
            required
            bind:value={policy.uploads_per_minute}
          />
        </label>
        <label>
          API requests per minute<input
            type="number"
            min="0"
            max="10000"
            step="1"
            required
            bind:value={policy.api_requests_per_minute}
          /><small>Per account. Zero disables this extra limit.</small>
        </label>
        <label>
          Daily uploads per account<input
            type="number"
            min="0"
            max="100000"
            step="1"
            required
            bind:value={policy.daily_upload_limit}
          /><small>Zero means no daily cap.</small>
        </label>
        <label>
          Monthly bandwidth bytes per account<input
            type="number"
            min="0"
            step="1"
            required
            bind:value={policy.monthly_bandwidth_limit}
          /><small>Zero means no monthly cap. Resets each UTC month.</small>
        </label>
      </div>
      <label>
        Announcements<textarea
          rows="4"
          maxlength="10009"
          value={policy.announcements.join('\n')}
          oninput={(event) => {
            if (policy)
              policy.announcements = event.currentTarget.value.split('\n').filter((v) => v.trim());
          }}
          placeholder="One plain-text announcement per line"></textarea>
      </label>
      <p class="form-hint">
        Up to 10 announcements, 1,000 characters each. Shown on the dashboard.
      </p>
      <div class="setting-row">
        <div>
          <h4>Maintenance mode</h4>
          <p>
            Pause library, upload and media access. Settings administrators can continue working;
            sign-in and health checks remain available.
          </p>
        </div>
        <button
          class="toggle"
          type="button"
          role="switch"
          aria-label="Maintenance mode"
          aria-checked={policy.maintenance}
          class:active={policy.maintenance}
          onclick={() => {
            if (policy) policy.maintenance = !policy.maintenance;
          }}
        >
          <span></span>
        </button>
      </div>
      {#each [['ocr', 'Screenshot text search', 'Analyze existing and new images with local OCR. Extracted text remains private.'], ['perceptual_hashing', 'Visually similar images', 'Create a small perceptual fingerprint to find similar images.'], ['analytics', 'Collect delivery analytics', 'Count requests, viewer visits and downloads. Visitor estimates rotate daily; raw IP addresses are never stored.'], ['analytics_referrers', 'Referring domains', 'Record the referring hostname without its path or query.'], ['analytics_geo', 'Country estimates', 'Use a configured local country database. No location lookup leaves your server.']] as [key, title, description]}<div
          class="setting-row"
        >
          <div>
            <h4>{title}</h4>
            <p>{description}</p>
          </div>
          <button
            class="toggle"
            type="button"
            role="switch"
            aria-label={title}
            aria-checked={policy[
              key as
                'ocr' | 'perceptual_hashing' | 'analytics' | 'analytics_referrers' | 'analytics_geo'
            ]}
            class:active={policy[
              key as
                'ocr' | 'perceptual_hashing' | 'analytics' | 'analytics_referrers' | 'analytics_geo'
            ]}
            onclick={() => {
              if (policy)
                policy[
                  key as
                    | 'ocr'
                    | 'perceptual_hashing'
                    | 'analytics'
                    | 'analytics_referrers'
                    | 'analytics_geo'
                ] =
                  !policy[
                    key as
                      | 'ocr'
                      | 'perceptual_hashing'
                      | 'analytics'
                      | 'analytics_referrers'
                      | 'analytics_geo'
                  ];
            }}
          >
            <span></span>
          </button>
        </div>{/each}
      <h3 class="community-policy-heading">Community and incoming images</h3>
      {#each [['comments', 'Image comments', 'Image owners must also enable comments on each image. Only signed-in users can write.'], ['explore', 'Public Explore', 'Only public images explicitly opted in by their owners appear.'], ['upload_requests', 'Upload request links', 'Let users with upload and share permissions create limited private collection links.'], ['guest_uploads', 'Temporary guest uploads', 'Anonymous unlisted uploads expire after 24 hours. They use the destination account quota.']] as [key, title, description]}<div
          class="setting-row"
        >
          <div>
            <h4>{title}</h4>
            <p>{description}</p>
          </div>
          <button
            type="button"
            class="toggle"
            role="switch"
            aria-label={title}
            aria-checked={policy[
              key as 'comments' | 'explore' | 'upload_requests' | 'guest_uploads'
            ]}
            class:active={policy[
              key as 'comments' | 'explore' | 'upload_requests' | 'guest_uploads'
            ]}
            onclick={() => {
              if (policy)
                policy[key as 'comments' | 'explore' | 'upload_requests' | 'guest_uploads'] =
                  !policy[key as 'comments' | 'explore' | 'upload_requests' | 'guest_uploads'];
            }}
          >
            <span></span>
          </button>
        </div>{/each}
      {#if policy.guest_uploads}<div class="guest-policy">
          <label>
            Guest destination account ID<input
              value={policy.guest_owner || ''}
              oninput={(e) => {
                if (policy) policy.guest_owner = e.currentTarget.value || null;
              }}
              required
              placeholder="Active account UUID"
            />
          </label><button
            type="button"
            class="text-button"
            onclick={() => {
              if (policy) policy.guest_owner = user.id;
            }}
          >
            Use my account
          </button><label>
            Guest maximum file bytes<input
              type="number"
              min="1"
              max="20971520"
              bind:value={policy.guest_max_bytes}
            />
          </label><label>
            Guest images per UTC day<input
              type="number"
              min="1"
              max="10000"
              bind:value={policy.guest_daily_limit}
            />
          </label>
          <p class="form-hint">
            Three attempts per client per hour and 60 instance-wide attempts per hour. Configure
            exact trusted proxy ranges so client limits use real addresses. Originals stay in the
            destination account's library and expire after 24 hours.
          </p>
          <a class="text-button" href="/guest" target="_blank" rel="noopener">
            Open guest upload page<Icon name="external" size={14} />
          </a>
        </div>{/if}
      {#if error}<div class="inline-error">{error}</div>{/if}<button
        class="button primary"
        disabled={busy}
      >
        Save account policies
      </button>
    </form>
  </section>{/if}
{#if can('admin:users')}<section class="panel governance">
    <div class="section-heading">
      <div>
        <h3>Invitations</h3>
        <p>Single-use links, restricted to the invited email address.</p>
      </div>
      <button
        class="button"
        onclick={() => {
          modal = 'invite';
          email = '';
          role = 'user';
          error = '';
        }}
      >
        <Icon name="plus" />Create invitation
      </button>
    </div>
    {#each invitations as invite}<div class="governance-row">
        <div>
          <strong>{invite.email}</strong><small>
            {invite.role} · Expires {date(invite.expires_at)}
          </small>
        </div>
        {#if invite.used_at}<span class="status-pill">Accepted</span>{:else}<button
            class="text-button danger-text"
            onclick={() => revoke(invite.id)}
          >
            Revoke
          </button>{/if}
      </div>{/each}
    {#if !invitations.length}<p class="panel-empty">No invitations yet.</p>{/if}
  </section>{/if}
{#if can('admin:users') || can('admin:roles')}<section class="panel governance">
    <div class="section-heading">
      <div>
        <h3>Roles & permissions</h3>
        <p>Permissions are enforced on every request, including API tokens.</p>
      </div>
      {#if can('admin:roles')}<button
          class="button"
          onclick={() => {
            modal = 'role';
            roleName = '';
            selected = ['library', 'upload', 'share'];
            error = '';
          }}
        >
          <Icon name="plus" />Create role
        </button>{/if}
    </div>
    {#each roles as item}<div class="governance-row">
        <div>
          <strong>{item.name}<span class="status-pill">{item.users} accounts</span></strong><small>
            {item.permissions.includes('*')
              ? 'All permissions'
              : item.permissions.join(' · ') || 'No library permissions'}
          </small>
        </div>
        {#if item.builtin}<span class="status-pill">
            Built in
          </span>{:else if can('admin:roles')}<button
            class="text-button"
            onclick={() => {
              modal = 'role';
              roleName = item.name;
              selected = [...item.permissions];
              error = '';
            }}
          >
            Edit
          </button><button
            class="text-button danger-text"
            disabled={item.users > 0}
            onclick={() => removeRole(item.name)}
          >
            Delete
          </button>{/if}
      </div>{/each}
  </section>{/if}

{#if modal}<Modal
    title={modal === 'invite'
      ? 'Invite someone to your space'
      : modal === 'link'
        ? 'Your invitation is ready'
        : 'A role with just the right access'}
    close={() => {
      modal = '';
      link = '';
    }}
  >
    {#if modal === 'link'}<p class="form-hint">
        Share this link privately with {email}. It can be accepted once and won’t be shown again.
      </p>
      <textarea readonly aria-label="Invitation link" value={link}></textarea><button
        class="button primary full"
        onclick={async () => {
          try {
            await navigator.clipboard.writeText(link);
            toast('Invitation copied');
          } catch {
            toast('Select and copy the invitation link.');
          }
        }}
      >
        Copy invitation
      </button>
    {:else}<form
        onsubmit={(e) => {
          e.preventDefault();
          submit();
        }}
      >
        {#if modal === 'invite'}<label>
            Email address<input type="email" required bind:value={email} />
          </label><label>
            Role<select use:customSelect={role} bind:value={role}>
              {#each roles.filter((r) => user.role === 'admin' || r.name === 'user') as r}<option
                  value={r.name}
                >
                  {r.name}
                </option>{/each}
            </select>
          </label><label>
            Expires in days<input type="number" min="1" max="30" required bind:value={days} />
          </label>
        {:else}<label>
            Role name<input
              required
              minlength="3"
              maxlength="40"
              pattern="[a-z0-9-]+"
              bind:value={roleName}
            />
          </label>
          <fieldset class="permissions">
            <legend>
              Allowed capabilities
            </legend>{#each permissions.filter((p) => can(p)) as p}<label>
                <input type="checkbox" value={p} bind:group={selected} />{p}
              </label>{/each}
          </fieldset>{/if}
        {#if error}<div class="inline-error" role="alert">{error}</div>{/if}
        <div class="modal-actions">
          <button class="button" type="button" onclick={() => (modal = '')}>Cancel</button><button
            class="button primary"
            disabled={busy}
          >
            {busy ? 'Saving…' : modal === 'invite' ? 'Create invitation' : 'Save role'}
          </button>
        </div>
      </form>{/if}
  </Modal>{/if}

<style>
  .governance {
    margin-top: 24px;
  }
  .section-heading p {
    font-size: 0.8rem;
    color: var(--faint);
    margin-top: 7px;
    line-height: 1.6;
  }
  .policy-grid {
    display: grid;
    grid-template-columns: 2fr 1fr;
    gap: 20px;
    margin-top: 24px;
  }
  .governance-row {
    display: flex;
    align-items: center;
    gap: 15px;
    padding: 18px 0;
    border-top: 1px solid var(--line-soft);
  }
  .governance-row > div {
    flex: 1;
    min-width: 0;
  }
  .governance-row strong {
    font-size: 0.875rem;
    font-weight: 500;
  }
  .governance-row small {
    display: block;
    color: var(--faint);
    line-height: 1.8;
    font-size: 0.75rem;
    margin-top: 6px;
    overflow-wrap: anywhere;
  }
  .governance-row strong .status-pill {
    margin-left: 10px;
    font-size: 0.65rem;
  }
  .permissions {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 14px;
    border: 1px solid var(--line);
    border-radius: 10px;
    padding: 16px;
    margin: 20px 0;
  }
  .permissions legend {
    color: var(--muted);
    font-size: 0.8rem;
  }
  .permissions label {
    display: flex;
    gap: 8px;
    align-items: center;
    font-size: 0.8rem;
    margin: 0;
  }
  .permissions input {
    width: 16px;
    height: 16px;
    accent-color: var(--accent-ink, var(--accent));
  }
  .full {
    margin-top: 16px;
  }
  textarea {
    font-size: 0.8rem;
    word-break: break-all;
  }
  @media (max-width: 600px) {
    .policy-grid,
    .permissions {
      grid-template-columns: 1fr;
    }
    .section-heading {
      flex-wrap: wrap;
      gap: 16px;
    }
    .governance-row {
      flex-wrap: wrap;
    }
  }
</style>
