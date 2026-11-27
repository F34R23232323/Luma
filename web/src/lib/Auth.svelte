<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from './types';
  import Icon from './Icon.svelte';
  import Brand from './Brand.svelte';
  import BrandFooter from './BrandFooter.svelte';
  import { branding } from './branding';
  import { signInWithPasskey } from './passkeys';
  let {
    initialized,
    onready,
    appName = 'Luma',
    options = { registration: 'disabled', email_available: false, oidc_available: false }
  }: {
    initialized: boolean;
    appName?: string;
    onready: () => void;
    options?: {
      registration: string;
      email_available: boolean;
      oidc_available: boolean;
      explore?: boolean;
      guest_uploads?: boolean;
    };
  } = $props();
  let email = $state('');
  let password = $state('');
  let name = $state('');
  let setupToken = $state('');
  let error = $state('');
  let busy = $state(false);
  let show = $state(false);
  let challenge = $state('');
  let code = $state('');
  onMount(() => {
    const incoming = new URLSearchParams(location.hash.slice(1)).get('mfa');
    if (incoming) {
      challenge = incoming;
      history.replaceState(null, '', location.pathname);
    }
  });
  async function submit() {
    busy = true;
    error = '';
    try {
      if (challenge) {
        await api('/auth/mfa/login', 'POST', { challenge, code });
        onready();
        return;
      }
      const result = await api<{ mfa_required?: boolean; challenge?: string }>(
        `/auth/${initialized ? 'login' : 'setup'}`,
        'POST',
        {
          email,
          password,
          name,
          setup_token: setupToken
        }
      );
      if (result.mfa_required) {
        challenge = result.challenge!;
        password = '';
        return;
      }
      onready();
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  async function passkey() {
    busy = true;
    error = '';
    try {
      await signInWithPasskey(email);
      onready();
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
</script>

<div class="auth-screen">
  <div class="auth-art">
    <a class="brand" href="/">
      <Brand />
    </a>
    <div class="auth-art-content">
      <div class="eyebrow">YOURS TO CREATE. YOURS TO KEEP.</div>
      <h1 style="white-space:pre-line">{$branding.login_heading}</h1>
      <p style="white-space:pre-line">{$branding.login_subtitle}</p>
      <div class="auth-illustration">
        <div class="art-image a">
          <svg viewBox="0 0 400 300">
            <defs>
              <linearGradient id="sky" x2="0" y2="1">
                <stop stop-color="#2f3c5b" /><stop offset="1" stop-color="#ba8d85" />
              </linearGradient><linearGradient id="hill">
                <stop stop-color="#171e2e" /><stop offset="1" stop-color="#393c56" />
              </linearGradient>
            </defs><rect width="400" height="300" fill="url(#sky)" /><circle
              cx="270"
              cy="80"
              r="33"
              fill="#e8ccb2"
            /><path d="M0 300V180L110 75l80 125 75-80 136 180" fill="url(#hill)" /><path
              d="m73 110 37-35 26 40-27-13z"
              fill="#a7a9bc"
            />
          </svg>
        </div>
        <div class="art-image b">
          <Icon name="image" size={40} /><span>A home for every pixel.</span>
        </div>
        <span class="art-tag"><Icon name="lock" size={14} /> Your files. Your server.</span>
      </div>
    </div>
  </div>
  <main class="auth-form-wrap">
    <form
      class="auth-form"
      onsubmit={(e) => {
        e.preventDefault();
        submit();
      }}
    >
      <div class="auth-symbol"><Icon name={initialized ? 'image' : 'sparkles'} size={24} /></div>
      <div class="eyebrow">WELCOME TO {appName.toUpperCase()}</div>
      <h2>
        {challenge ? 'One more layer.' : initialized ? 'Back in focus.' : 'Make yourself at home.'}
      </h2>
      <p>
        {initialized
          ? 'Sign in to your personal visual workspace.'
          : 'Create your administrator account to begin.'}
      </p>
      {#if challenge}
        <label>
          Authentication code<input
            required
            bind:value={code}
            autocomplete="one-time-code"
            placeholder="Six digits or a recovery code"
          />
        </label>
        <p class="form-hint">
          Enter a code from your authenticator, or one of your single-use recovery codes.
        </p>
        <button
          class="text-button"
          type="button"
          onclick={() => {
            challenge = '';
            code = '';
          }}
        >
          Use a different account
        </button>
      {:else}
        {#if !initialized}<label>
            Your name<input
              required
              maxlength="80"
              bind:value={name}
              placeholder="Alex Morgan"
              autocomplete="name"
            />
          </label>{/if}
        <label>
          Email address<input
            type="text"
            required
            bind:value={email}
            placeholder="you@example.com"
            autocomplete="email"
          />
        </label>
        <label>
          Password
          <div class="password-input">
            <input
              type={show ? 'text' : 'password'}
              required
              minlength={initialized ? 1 : 12}
              maxlength="128"
              bind:value={password}
              placeholder={initialized ? 'Enter your password' : 'At least 12 characters'}
              autocomplete={initialized ? 'current-password' : 'new-password'}
            /><button
              type="button"
              class="icon-button"
              aria-label="Toggle password visibility"
              onclick={() => (show = !show)}
            >
              <Icon name={show ? 'hidden' : 'eye'} />
            </button>
          </div>
        </label>
        {#if !initialized}<label>
            Setup key<input
              required
              bind:value={setupToken}
              type="password"
              placeholder="Your one-time server setup key"
              autocomplete="off"
            />
          </label>
          <p class="form-hint">
            Retrieve your key with <code>docker compose exec api cat /data/setup-key</code>. Setup
            locks after your account is created.
          </p>{/if}
      {/if}
      {#if error}<div class="inline-error" role="alert">
          <Icon name="error" />{error}
        </div>{/if}<button class="button primary full" disabled={busy}>
        {#if busy}<Icon name="loader" class="spin" />{/if}{busy
          ? 'One moment…'
          : challenge
            ? 'Verify and sign in'
            : initialized
              ? 'Sign in to your space'
              : 'Create your workspace'}
      </button>
      {#if initialized && !challenge}
        <button
          class="button full"
          type="button"
          disabled={busy || !email.trim()}
          onclick={passkey}
        >
          <Icon name="key" />Sign in with a passkey
        </button>
        {#if options.oidc_available}<a
            class="button full"
            href="/api/v1/auth/oidc/start"
            data-sveltekit-reload
          >
            <Icon name="shield" />Continue with single sign-on
          </a>{/if}
        <div class="auth-links">
          {#if options.explore}<a href="/explore">Explore public images</a>{/if}
          {#if options.guest_uploads}<a href="/guest">Upload a temporary image</a>{/if}
          {#if options.registration !== 'disabled'}<a href="/account/register">
              Create an account
            </a>{/if}
          {#if options.email_available}<a href="/account/reset">Forgot password?</a><a
              href="/account/verify"
            >
              Resend verification
            </a>{/if}
        </div>
      {/if}
      <div class="auth-footer">
        <Icon name="shield" size={14} /> Secure. Private. Entirely yours.
      </div>
      <BrandFooter />
    </form>
  </main>
</div>

<style>
  .auth-links {
    display: flex;
    justify-content: center;
    flex-wrap: wrap;
    gap: 16px;
    margin-top: 18px;
    font-size: 0.8125rem;
  }
  .auth-links a {
    color: var(--accent-ink, var(--accent));
  }
  .auth-form > .button + .button {
    margin-top: 10px;
  }
</style>
