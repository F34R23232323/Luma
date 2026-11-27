<script lang="ts">
  import { page } from '$app/state';
  import StatusPage from '#lib/StatusPage.svelte';
</script>

<StatusPage kind={page.params.kind} />
