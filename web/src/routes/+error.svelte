<script lang="ts">
  import { page } from '$app/state';
  import StatusPage from '#lib/StatusPage.svelte';
  import { statuses } from '#lib/status.ts';
  const requested = $derived(
    page.url.pathname.startsWith('/status/') ? page.url.pathname.split('/')[2] : ''
  );
</script>

<StatusPage
  kind={statuses[requested] ? requested : String(page.status)}
  message={page.error?.message || ''}
/>
