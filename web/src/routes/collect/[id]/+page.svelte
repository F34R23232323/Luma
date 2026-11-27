<script lang="ts">
  import { page } from '$app/state';
  import PublicUpload from '#lib/PublicUpload.svelte';
</script>

<PublicUpload requestId={page.params.id} />
