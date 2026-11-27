<script lang="ts">
  import { onMount } from 'svelte';
  import { page } from '$app/state';
  import Icon from '#lib/Icon.svelte';
  import { api } from '#lib/types.ts';
  const action = $derived(page.params.action);
  let email = $state(''),
    name = $state(''),
    username = $state(''),
    password = $state(''),
    token = $state(''),
    invitation = $state('');
  let busy = $state(false),
    error = $state(''),
    message = $state('');
  let options = $state({ registration: 'disabled', email_available: false });
  onMount(async () => {
    const hash = new URLSearchParams(location.hash.slice(1));
    token = hash.get('token') || '';
    invitation = hash.get('invitation') || '';
    history.replaceState(null, '', location.pathname);
    try {
      options = await api('/auth/status');
    } catch (e) {
      error = (e as Error).message;
    }
  });
  async function submit() {
    busy = true;
    error = '';
    try {
      if (action === 'register') {
        const result = await api<{
          email_verification_required: boolean;
          approval_required: boolean;
        }>('/auth/register', 'POST', {
          name,
          email,
          username: username || null,
          password,
          invitation: invitation || null
        });
        message = result.email_verification_required
          ? 'Check your email to verify your account.'
          : result.approval_required
            ? 'Your account is awaiting administrator approval.'
            : 'Your account is ready. You can now sign in.';
      } else if (action === 'verify' && token) {
        await api('/auth/verify', 'POST', { token });
        message = 'Your email address is verified. You can sign in once your account is approved.';
      } else if (action === 'reset' && token) {
        await api('/auth/reset', 'POST', { token, password });
        message =
          'Your password has been reset. Previous sessions and API tokens have been revoked.';
      } else {
        await api(`/auth/${action === 'verify' ? 'verify' : 'reset'}/request`, 'POST', { email });
        message =
          'If this account is eligible, an email will arrive shortly. Check your inbox and spam folder.';
      }
      password = '';
      token = '';
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
</script>

<svelte:head>
  <title
    >{action === 'register'
      ? 'Create an account'
      : action === 'verify'
        ? 'Verify email'
        : 'Password recovery'} · Luma</title
  ><meta name="robots" content="noindex,nofollow" />
</svelte:head>
<main class="recovery-page">
  <a class="brand" href="/"><img src="/favicon.svg" alt="" />luma<span>.</span></a>
  <section class="recovery-card panel">
    <div class="auth-symbol"><Icon name={message ? 'check' : 'shield'} size={28} /></div>
    <div class="eyebrow">YOUR SPACE, PROTECTED</div>
    <h1>
      {message
        ? 'You’re all set.'
        : action === 'register'
          ? 'A home for your ideas.'
          : action === 'verify'
            ? 'Make it official.'
            : 'Back to your space.'}
    </h1>
    {#if message}<p class="success-message" role="status">{message}</p>
      <a class="button primary full" href="/">Continue to sign in</a>
    {:else if action === 'register' && options.registration === 'disabled'}<p>
        Registration is currently closed. Ask your deployment administrator to create an account.
      </p>
      <a class="button full" href="/">Back to sign in</a>
    {:else}<form
        onsubmit={(e) => {
          e.preventDefault();
          submit();
        }}
      >
        <p>
          {action === 'register'
            ? 'Create your personal image workspace.'
            : action === 'verify'
              ? 'Confirm your email to secure your account.'
              : 'We’ll help you regain access securely.'}
        </p>
        {#if action === 'register'}<label>
            Your name<input required maxlength="80" autocomplete="name" bind:value={name} />
          </label><label>
            Username <small>optional</small><input
              minlength="3"
              maxlength="32"
              pattern="[A-Za-z0-9_-]+"
              autocomplete="username"
              bind:value={username}
            />
          </label>{/if}
        {#if !token || action === 'register'}<label>
            Email address<input required type="email" autocomplete="email" bind:value={email} />
          </label>{/if}
        {#if action === 'register' || (action === 'reset' && token)}<label>
            New password<input
              required
              type="password"
              minlength="12"
              maxlength="128"
              autocomplete="new-password"
              bind:value={password}
            />
          </label>{/if}
        {#if action === 'register' && options.registration === 'invitation'}<label>
            Invitation code<input required autocomplete="off" bind:value={invitation} />
          </label>{/if}
        {#if error}<div class="inline-error" role="alert">{error}</div>{/if}
        <button class="button primary full" disabled={busy}>
          {#if busy}<Icon name="loader" class="spin" />{/if}{busy
            ? 'One moment…'
            : action === 'register'
              ? 'Create account'
              : token
                ? action === 'verify'
                  ? 'Verify email'
                  : 'Reset password'
                : 'Send email'}
        </button>
        <a class="text-button" href="/">Back to sign in</a>
      </form>{/if}
  </section>
</main>

<style>
  .recovery-page {
    min-height: 100vh;
    padding: 40px 22px;
    background: radial-gradient(ellipse at 50% 0%, #b7a1ff12, transparent 65%);
  }
  .brand {
    justify-content: center;
    margin-bottom: 44px;
  }
  .recovery-card {
    max-width: 480px;
    margin: auto;
    padding: 36px;
  }
  .recovery-card h1 {
    font-size: 1.8rem;
    letter-spacing: -0.05em;
    margin: 14px 0 20px;
  }
  .recovery-card p {
    color: var(--muted);
    line-height: 1.7;
    margin-bottom: 24px;
  }
  .auth-symbol {
    margin-bottom: 24px;
  }
  .full {
    margin-top: 14px;
  }
  .text-button {
    display: block;
    margin-top: 20px;
    text-align: center;
  }
  small {
    font-size: 0.75rem;
    color: var(--faint);
  }
</style>
