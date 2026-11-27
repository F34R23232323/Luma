<script lang="ts">
  import { customSelect } from '#lib/custom-select.ts';
  import { tick } from 'svelte';
  import { api, bytes } from './types';
  import Brand from './Brand.svelte';
  import Icon from './Icon.svelte';
  import { branding, defaultBranding, type Branding } from './branding';
  import { themes } from './themes';
  let { onready }: { onready: () => void } = $props();
  const steps = [
    ['Your identity', 'Make this space your own.', 'sparkles'],
    ['Your account', 'A secure start for your workspace.', 'shield'],
    ['Your address', 'One home for every image link.', 'globe'],
    ['Your storage', 'Keep your files where you want them.', 'storage'],
    ['Upload limits', 'A comfortable fit for your server.', 'upload'],
    ['Who can join', 'Choose who this space is for.', 'users'],
    ['Security', 'Set the defaults you feel good about.', 'lock'],
    ['ShareX', 'From a screenshot to a link.', 'link'],
    ['A first folder', 'Give your next idea a place to land.', 'folder'],
    ['Ready to begin', 'A final check before you move in.', 'check']
  ];
  type Checks = { database: boolean; redis: boolean; storage: boolean; ready: boolean };
  type System = {
    checks: Checks;
    public_url: string;
    storage_provider: string;
    max_upload_bytes: number;
    mail_available: boolean;
    secure: boolean;
    branding: Branding;
    branding_source: string;
    locked_fields: string[];
  };
  let step = $state(0),
    unlocked = $state(false),
    busy = $state(false),
    error = $state('');
  let key = $state(''),
    email = $state(''),
    name = $state(''),
    password = $state(''),
    confirm = $state('');
  let brand = $state<Branding>({ ...defaultBranding }),
    system = $state<System | null>(null);
  let publicUrl = $state(''),
    storage = $state('local'),
    maxMB = $state(20),
    registration = $state('disabled');
  let verifyEmail = $state(false),
    usernameLogin = $state(true),
    visibility = $state('private');
  let sharex = $state(true),
    sharexVisibility = $state('private'),
    folderName = $state('Screenshots');
  let done = $state(false),
    sxcu = $state<Record<string, unknown> | null>(null);
  let heading = $state<HTMLHeadingElement>();
  const locked = (field: string) =>
    system?.branding_source === 'file' || system?.locked_fields.includes(field);
  const configMatches = $derived(
    !!system &&
      publicUrl.replace(/\/$/, '') === system.public_url &&
      storage === system.storage_provider
  );
  async function check(first = false) {
    busy = true;
    error = '';
    try {
      const result = await api<System>('/auth/setup/check', 'POST', { setup_token: key });
      system = result;
      if (first) {
        brand = result.branding;
        publicUrl = result.public_url;
        storage = result.storage_provider;
        maxMB = result.max_upload_bytes / 1048576;
        verifyEmail = result.mail_available;
        unlocked = true;
      }
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  function download(value: string, filename: string) {
    const url = URL.createObjectURL(new Blob([value], { type: 'text/plain;charset=utf-8' }));
    const a = document.createElement('a');
    a.href = url;
    a.download = filename;
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }
  function deploymentConfig() {
    try {
      const url = new URL(publicUrl);
      if (
        !['http:', 'https:'].includes(url.protocol) ||
        url.username ||
        url.password ||
        url.pathname !== '/' ||
        url.search ||
        url.hash
      )
        throw new Error('Enter a complete HTTP or HTTPS origin without a path.');
      download(
        `# Merge these values into your deployment .env, then restart API, worker and web.\nPUBLIC_URL=${url.origin}\nSTORAGE_PROVIDER=${storage}\n${storage === 's3' ? '# Set AWS_BUCKET, AWS_REGION, AWS_ENDPOINT (for R2/MinIO), AWS_ACCESS_KEY_ID and AWS_SECRET_ACCESS_KEY securely.\n# Create the bucket and grant this deployment read, write, list and delete permissions.\n' : '# The persistent media volume stores originals. A NAS can be mounted at /data/objects.\n'}`,
        'luma-deployment.env'
      );
    } catch (e) {
      error = (e as Error).message;
    }
  }
  async function move(next: number) {
    error = '';
    step = next;
    if (step === 9) await check();
    await tick();
    heading?.focus();
  }
  async function next() {
    error = '';
    if (step === 1 && password !== confirm) {
      error = 'The passwords do not match.';
      return;
    }
    if (step < 9) {
      await move(step + 1);
      return;
    }
    busy = true;
    try {
      const result = await api<{ sxcu: Record<string, unknown> | null }>('/auth/setup', 'POST', {
        name,
        email,
        password,
        setup_token: key,
        choices: {
          branding: brand,
          public_url: publicUrl,
          storage_provider: storage,
          max_upload_bytes: Math.round(maxMB * 1048576),
          registration,
          email_verification: verifyEmail,
          username_login: usernameLogin,
          default_uploads: { visibility },
          folder_name: folderName,
          sharex,
          sharex_visibility: sharexVisibility
        }
      });
      sxcu = result.sxcu;
      password = '';
      confirm = '';
      key = '';
      branding.set(brand);
      done = true;
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
</script>

<svelte:head><title>Set up your workspace · {$branding.name}</title></svelte:head>
<main class="setup-shell">
  <aside class="setup-aside">
    <a class="brand" href="/"><Brand /></a>
    <div class="setup-intro">
      <div class="eyebrow">A SPACE THAT'S YOURS</div>
      <h1>Every great idea<br />starts somewhere.</h1>
      <p>Let's make a home for yours.</p>
    </div>
    <ol aria-label="Setup progress">
      {#each steps as [label], i}<li
          class:active={i === step && !done}
          class:complete={i < step || done}
          aria-current={i === step && !done ? 'step' : undefined}
        >
          <span>
            {#if i < step || done}<Icon name="check" size={13} />{:else}{String(i + 1).padStart(
                2,
                '0'
              )}{/if}
          </span>{label}
        </li>{/each}
    </ol>
    <p class="setup-footnote">
      <Icon name="lock" size={14} /> Your images. Your server. Your rules.
    </p>
  </aside>
  <section class="setup-main">
    {#if done}
      <div class="setup-card setup-done">
        <div class="setup-mark"><Icon name="check" size={34} /></div>
        <div class="eyebrow">ALL SET</div>
        <h2>Your space is ready.</h2>
        <p>Welcome to {brand.name}, {name}. Your settings and first account are saved.</p>
        {#if sxcu}<div class="setup-note">
            <h3>Your ShareX connection</h3>
            <p>
              Download this configuration and open it in ShareX. It contains your upload key; keep
              it private. If you lose it, rotate the key in Upload profiles.
            </p>
            <button
              class="button"
              onclick={() => download(JSON.stringify(sxcu, null, 2), 'luma.sxcu')}
            >
              <Icon name="download" size={17} /> Download ShareX configuration
            </button>
          </div>{/if}
        <button class="button primary" onclick={onready}>
          Open my workspace <Icon name="right" size={18} />
        </button>
      </div>
    {:else if !unlocked}
      <form
        class="setup-card"
        onsubmit={(e) => {
          e.preventDefault();
          check(true);
        }}
      >
        <div class="setup-mark"><Icon name="key" size={28} /></div>
        <div class="eyebrow">WELCOME HOME</div>
        <h2>A key to your new space.</h2>
        <p>
          Enter the setup key from your server to begin. Only someone with access to the deployment
          can create its administrator.
        </p>
        <label>
          Setup key<input
            type="password"
            required
            minlength="32"
            maxlength="256"
            bind:value={key}
            autocomplete="off"
          />
        </label>
        <div class="setup-note">
          <p>On the server, run:</p>
          <code>docker compose exec api cat /data/setup-key</code>
          <p>If you set SETUP_TOKEN, use that value instead.</p>
        </div>
        {#if error}<p class="form-error" role="alert">{error}</p>{/if}
        <button class="button primary" disabled={busy}>
          {busy ? 'Checking your server…' : 'Start setting up'}<Icon name="right" size={17} />
        </button>
      </form>
    {:else}
      <form
        class="setup-card"
        onsubmit={(e) => {
          e.preventDefault();
          next();
        }}
      >
        <div class="setup-progress" aria-label={`Step ${step + 1} of 10`}>
          <span style={`width:${(step + 1) * 10}%`}></span>
        </div>
        <div class="eyebrow">STEP {String(step + 1).padStart(2, '0')} OF 10</div>
        <div class="setup-title">
          <div class="setup-mark"><Icon name={steps[step][2]} size={26} /></div>
          <div>
            <h2 bind:this={heading} tabindex="-1">{steps[step][0]}</h2>
            <p>{steps[step][1]}</p>
          </div>
        </div>
        {#key step}<div class="setup-fields">
            {#if step === 0}
              <label>
                Application name<input
                  required
                  maxlength="40"
                  bind:value={brand.name}
                  disabled={locked('name')}
                />
              </label>
              <label>
                Description<textarea
                  maxlength="500"
                  rows="2"
                  bind:value={brand.description}
                  disabled={locked('description')}></textarea>
              </label>
              <div class="setup-row">
                <label>
                  Accent colour<input
                    type="color"
                    bind:value={brand.accent}
                    disabled={locked('accent')}
                  />
                </label><label>
                  Default theme<select
                    use:customSelect={brand.default_theme}
                    aria-label="Default theme"
                    bind:value={brand.default_theme}
                    disabled={locked('default_theme')}
                  >
                    {#each themes as theme}<option value={theme.id}>{theme.name}</option>{/each}
                  </select>
                </label>
              </div>
              <div class="setup-preview" style={`--preview-accent:${brand.accent}`}>
                <Icon name="image" size={30} />
                <div>
                  <strong>{brand.name || 'Your workspace'}</strong>
                  <p>{brand.description}</p>
                </div>
              </div>
              <p class="form-hint">
                Add your logo, favicon, custom font and legal links in Administration after setup.{#if system?.branding_source === 'file'}
                  Branding is controlled by your configuration files.{:else if system?.locked_fields.length}
                  Disabled fields are controlled by environment variables.{/if}
              </p>
            {:else if step === 1}
              <label>
                Your name<input required maxlength="80" bind:value={name} autocomplete="name" />
              </label><label>
                Email address<input
                  type="email"
                  required
                  maxlength="254"
                  bind:value={email}
                  autocomplete="email"
                />
              </label>
              <label>
                Password<input
                  type="password"
                  required
                  minlength="12"
                  maxlength="128"
                  bind:value={password}
                  autocomplete="new-password"
                />
              </label><label>
                Confirm password<input
                  type="password"
                  required
                  minlength="12"
                  maxlength="128"
                  bind:value={confirm}
                  autocomplete="new-password"
                />
              </label>
              <p class="form-hint">
                Use at least 12 characters. You can add an authenticator and passkeys in Account
                security after setup.
              </p>
            {:else if step === 2}
              <label>
                Public URL<input
                  type="url"
                  required
                  bind:value={publicUrl}
                  placeholder="https://images.example.com"
                />
              </label>
              <p class="form-hint">
                Use the address people will visit. A local address only works on your machine. HTTPS
                is recommended for a public deployment.
              </p>
              <div class="setup-note">
                <strong>Running at {system?.public_url}</strong>
                <p>
                  The public URL is controlled by your deployment. Changing it requires updating
                  PUBLIC_URL and restarting the API, worker and frontend.
                </p>
                <button class="button small" type="button" onclick={deploymentConfig}>
                  <Icon name="download" size={15} /> Download deployment settings
                </button>
              </div>
            {:else if step === 3}
              <label>
                Storage provider<select
                  use:customSelect={storage}
                  aria-label="Storage provider"
                  bind:value={storage}
                >
                  <option value="local">Local filesystem or mounted NAS</option><option value="s3">
                    S3 compatible · Amazon S3, R2 or MinIO
                  </option>
                </select>
              </label>
              <div class="setup-note">
                <strong>
                  {storage === 'local'
                    ? 'A persistent home on your server'
                    : 'Your own object storage'}
                </strong>
                <p>
                  {storage === 'local'
                    ? 'Originals live in the persistent media volume. Mount a NAS at /data/objects before startup if you prefer network storage.'
                    : 'Create a bucket, then configure its endpoint, region and credentials in your deployment. Luma needs permission to read, write, list and delete objects.'}
                </p>
                <p>
                  Storage settings are controlled by the server. Apply changes and restart before
                  continuing. Credentials stay out of this browser form.
                </p>
                <button class="button small" type="button" onclick={deploymentConfig}>
                  Download deployment settings
                </button>
              </div>
              <p class="form-hint">
                Currently active: {system?.storage_provider === 's3'
                  ? 'S3 compatible storage'
                  : 'Local filesystem'}.
              </p>
            {:else if step === 4}
              <label>
                Maximum image size (MiB)<input
                  type="number"
                  min="0.001"
                  step="any"
                  max={(system?.max_upload_bytes || 20971520) / 1048576}
                  required
                  bind:value={maxMB}
                />
              </label>
              <p class="form-hint">
                Your server allows up to {bytes(system?.max_upload_bytes || 0)} per upload. A smaller
                limit can be changed later in Administration.
              </p>
              <label>
                Default upload visibility<select
                  use:customSelect={visibility}
                  aria-label="Default upload visibility"
                  bind:value={visibility}
                >
                  <option value="private">Private · only authorized viewers</option><option
                    value="unlisted"
                  >
                    Unlisted · anyone with the link
                  </option><option value="public">Public · shareable with everyone</option>
                </select>
              </label>
              <p class="form-hint">
                These defaults apply to accounts without personal upload settings. Users can choose
                their own visibility.
              </p>
            {:else if step === 5}
              <label>
                New account registration<select
                  use:customSelect={registration}
                  aria-label="New account registration"
                  bind:value={registration}
                >
                  <option value="disabled">Disabled · administrator creates accounts</option><option
                    value="invitation"
                  >
                    Invitation only
                  </option><option value="approval">Administrator approval required</option><option
                    value="public"
                  >
                    Open registration
                  </option>
                </select>
              </label>
              <div class="setup-note">
                <Icon name="users" size={22} />
                <p>
                  {registration === 'disabled'
                    ? 'A quiet workspace for you and the people you add.'
                    : registration === 'invitation'
                      ? 'Only people with a valid invitation can create an account.'
                      : registration === 'approval'
                        ? 'New accounts wait for administrator approval before signing in.'
                        : 'Anyone who can reach this deployment can request an account.'}
                </p>
              </div>
            {:else if step === 6}
              <label class="setup-check">
                <input
                  type="checkbox"
                  bind:checked={verifyEmail}
                  disabled={!system?.mail_available}
                /><span>
                  <strong>Verify new accounts by email</strong><small>
                    {system?.mail_available
                      ? 'New registrants must prove they own their email address.'
                      : 'Configure SMTP to enable email verification and password recovery.'}
                  </small>
                </span>
              </label>
              <label class="setup-check">
                <input type="checkbox" bind:checked={usernameLogin} /><span>
                  <strong>Allow username sign-in</strong><small>
                    Users can sign in with a username they set, or their email.
                  </small>
                </span>
              </label>
              <div class="setup-note">
                <Icon name="shield" size={22} />
                <p>
                  Private uploads stay private across thumbnails, versions and transformed links.
                  Authenticator codes and passkeys can be added after setup.
                </p>
                {#if !system?.secure}<p>
                    This deployment uses HTTP. Set up HTTPS before opening it to the internet.
                  </p>{/if}
              </div>
            {:else if step === 7}
              <label class="setup-check">
                <input type="checkbox" bind:checked={sharex} /><span>
                  <strong>Create a ShareX upload profile</strong><small>
                    Download a ready-to-import configuration when setup finishes.
                  </small>
                </span>
              </label>
              {#if sharex}<label>
                  Screenshot visibility<select
                    use:customSelect={sharexVisibility}
                    aria-label="Screenshot visibility"
                    bind:value={sharexVisibility}
                  >
                    <option value="private">Private · sign-in required to view</option><option
                      value="unlisted"
                    >
                      Unlisted · anyone with the link
                    </option><option value="public">Public</option>
                  </select>
                </label>
                <p class="form-hint">
                  For links you paste into Discord or a chat, choose Unlisted or Public. Private
                  links require authorization. You can edit or revoke this profile later.
                </p>{/if}
            {:else if step === 8}
              <label>
                Default folder name<input
                  maxlength="120"
                  bind:value={folderName}
                  placeholder="Screenshots"
                />
              </label>
              <div class="setup-note">
                <Icon name="folder" size={30} />
                <p>
                  {folderName.trim()
                    ? `Your uploads${sharex ? ' and ShareX screenshots' : ''} will start in “${folderName}”.`
                    : 'Your uploads will start at the root of your library.'}
                </p>
                <p>
                  Leave this blank to skip creating a folder. You can organize your library any
                  time.
                </p>
              </div>
            {:else}
              <div class="setup-summary">
                <strong>{brand.name}</strong><span>{email}</span><span>{publicUrl}</span><span>
                  {storage === 's3' ? 'S3 compatible' : 'Local filesystem'} · {maxMB} MiB per upload
                </span>
              </div>
              {#each [['database', 'Database'], ['redis', 'Redis'], ['storage', 'Storage write, read and cleanup']] as [id, label]}<div
                  class="setup-health"
                >
                  <span>{label}</span><span class:healthy={system?.checks[id as keyof Checks]}>
                    <Icon
                      name={system?.checks[id as keyof Checks] ? 'check' : 'error'}
                      size={17}
                    />{system?.checks[id as keyof Checks] ? 'Ready' : 'Needs attention'}
                  </span>
                </div>{/each}
              {#if !configMatches}<p class="form-error">
                  The selected public URL or storage provider does not match the running deployment.
                  Apply the deployment settings, restart, and run checks again.
                </p>{/if}
              <button class="button small" type="button" disabled={busy} onclick={() => check()}>
                <Icon name="refresh" size={16} /> Run checks again
              </button>
              <p class="form-hint">
                Setup closes permanently after completion. Changes are saved together only when you
                create the workspace.
              </p>
            {/if}
          </div>{/key}
        {#if error}<p class="form-error" role="alert">{error}</p>{/if}
        <div class="setup-actions">
          {#if step > 0}<button
              class="button"
              type="button"
              disabled={busy}
              onclick={() => move(step - 1)}
            >
              <Icon name="left" size={17} /> Back
            </button>{:else}<span></span>{/if}<button
            class="button primary"
            disabled={busy || (step === 9 && (!system?.checks.ready || !configMatches))}
          >
            {busy ? 'Checking…' : step === 9 ? 'Create workspace' : 'Continue'}<Icon
              name="right"
              size={17}
            />
          </button>
        </div>
      </form>
    {/if}
  </section>
</main>

<style>
  .setup-shell {
    min-height: 100dvh;
    display: grid;
    grid-template-columns: minmax(280px, 36%) 1fr;
    background: var(--bg);
  }
  .setup-aside {
    padding: 42px clamp(24px, 5vw, 80px);
    background: radial-gradient(ellipse at 20% 10%, #b7a1ff14, transparent 70%), var(--surface);
    border-right: 1px solid var(--line);
    display: flex;
    flex-direction: column;
  }
  .setup-intro {
    margin: 48px 0 28px;
  }
  .setup-intro h1 {
    font-size: clamp(24px, 2.5vw, 38px);
    line-height: 1.2;
    letter-spacing: -1.4px;
    margin: 14px 0;
  }
  .setup-intro p,
  .setup-footnote {
    color: var(--muted);
    font-size: 13px;
  }
  ol {
    list-style: none;
    padding: 0;
    margin: 0;
    display: grid;
    gap: 4px;
  }
  li {
    display: flex;
    gap: 13px;
    align-items: center;
    color: var(--muted);
    font-size: 13px;
    padding: 7px 0;
  }
  li > span {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border: 1px solid var(--line);
    border-radius: 50%;
    font-size: 10px;
  }
  .active {
    color: var(--text);
  }
  .active > span {
    background: var(--accent);
    color: #17131f;
    border-color: var(--accent-ink, var(--accent));
  }
  .complete > span {
    color: var(--accent-ink, var(--accent));
    background: #b7a1ff12;
  }
  .setup-footnote {
    display: flex;
    gap: 8px;
    margin-top: auto;
    padding-top: 32px;
  }
  .setup-main {
    display: grid;
    align-items: center;
    justify-items: center;
    padding: 48px 32px;
    min-width: 0;
  }
  .setup-card {
    width: 100%;
    max-width: 540px;
    display: grid;
    gap: 22px;
  }
  .setup-card h2 {
    font-size: 30px;
    line-height: 1.2;
    letter-spacing: -1px;
    margin: 0;
  }
  .setup-card h2:focus {
    outline: none;
  }
  .setup-card > p,
  .setup-title p {
    color: var(--muted);
    line-height: 1.65;
    font-size: 14px;
    margin: 0;
  }
  .setup-mark {
    width: 54px;
    height: 54px;
    border: 1px solid #b7a1ff30;
    background: #b7a1ff0c;
    color: var(--accent-ink, var(--accent));
    border-radius: 16px;
    display: grid;
    place-items: center;
    flex-shrink: 0;
  }
  .setup-title {
    display: flex;
    gap: 18px;
    align-items: center;
  }
  .setup-title p {
    margin-top: 7px;
  }
  .setup-progress {
    height: 3px;
    background: var(--line);
    border-radius: 4px;
    overflow: hidden;
  }
  .setup-progress span {
    display: block;
    background: var(--accent);
    height: 100%;
    transition: width var(--motion-time, 200ms);
  }
  .setup-fields {
    display: grid;
    gap: 20px;
    animation: arrive var(--motion-time, 200ms) ease-out;
  }
  .setup-row {
    display: grid;
    grid-template-columns: 1fr 2fr;
    gap: 16px;
  }
  .setup-card label {
    display: grid;
    gap: 9px;
    font-size: 13px;
  }
  .setup-card input,
  .setup-card :is(select, :global(.custom-select-trigger)),
  .setup-card textarea {
    width: 100%;
    min-width: 0;
  }
  .setup-card input[type='color'] {
    height: 42px;
    padding: 5px;
  }
  .setup-note {
    padding: 20px;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 14px;
    font-size: 13px;
    line-height: 1.6;
    overflow-wrap: anywhere;
  }
  .setup-note p {
    color: var(--muted);
    margin: 8px 0 14px;
  }
  .setup-note p:last-child {
    margin-bottom: 0;
  }
  .setup-note code {
    display: block;
    font-size: 12px;
    overflow-wrap: anywhere;
  }
  .setup-note h3 {
    margin: 0;
    font-size: 15px;
  }
  .setup-preview {
    display: flex;
    align-items: center;
    gap: 16px;
    border: 1px solid var(--preview-accent);
    border-radius: 14px;
    padding: 24px;
    color: var(--preview-accent);
  }
  .setup-preview strong {
    font-size: 18px;
    color: var(--text);
  }
  .setup-preview p {
    margin: 5px 0 0;
    font-size: 12px;
    color: var(--muted);
    overflow-wrap: anywhere;
  }
  .setup-check {
    display: flex !important;
    gap: 14px !important;
    padding: 18px;
    border: 1px solid var(--line);
    border-radius: 12px;
    align-items: flex-start;
  }
  .setup-check input {
    width: 17px;
    margin-top: 2px;
    flex-shrink: 0;
  }
  .setup-check small {
    display: block;
    line-height: 1.6;
    color: var(--muted);
    margin-top: 6px;
    font-size: 12px;
  }
  .setup-actions {
    display: flex;
    justify-content: space-between;
    gap: 14px;
    border-top: 1px solid var(--line);
    padding-top: 24px;
  }
  .setup-summary {
    display: grid;
    gap: 8px;
    font-size: 13px;
    overflow-wrap: anywhere;
  }
  .setup-summary span {
    color: var(--muted);
  }
  .setup-health {
    display: flex;
    gap: 14px;
    justify-content: space-between;
    align-items: center;
    font-size: 13px;
    border-bottom: 1px solid var(--line);
    padding-bottom: 14px;
  }
  .setup-health > span:last-child {
    display: flex;
    gap: 6px;
    align-items: center;
    color: var(--muted);
    white-space: nowrap;
  }
  .setup-health .healthy {
    color: #8dd9be !important;
  }
  .setup-done {
    padding: 28px 0;
  }
  .form-error {
    line-height: 1.5;
  }
  @keyframes arrive {
    from {
      opacity: 0;
      transform: translateY(5px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }
  @media (max-width: 800px) {
    .setup-shell {
      grid-template-columns: 1fr;
    }
    .setup-aside {
      padding: 22px 24px;
      border-right: 0;
      border-bottom: 1px solid var(--line);
    }
    .setup-intro,
    ol,
    .setup-footnote {
      display: none;
    }
    .setup-main {
      padding: 32px 24px;
      align-items: start;
    }
    .setup-card {
      gap: 22px;
    }
    .setup-title {
      align-items: flex-start;
      gap: 13px;
    }
    .setup-card h2 {
      font-size: 26px;
    }
    .setup-mark {
      width: 46px;
      height: 46px;
    }
    .setup-title p {
      font-size: 13px;
    }
    .setup-health {
      font-size: 12px;
    }
    .setup-note {
      padding: 17px;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .setup-fields {
      animation: none;
    }
    .setup-progress span {
      transition: none;
    }
  }
</style>
