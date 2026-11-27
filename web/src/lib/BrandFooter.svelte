<script lang="ts">
  import { branding } from './branding';
</script>

<footer class="brand-footer">
  {#if $branding.footer}<p>{$branding.footer}</p>{/if}
  <nav aria-label="About this service">
    {#if $branding.support_url}<a
        href={$branding.support_url}
        target="_blank"
        rel="noopener noreferrer"
      >
        Support
      </a>{/if}
    {#if $branding.terms_url}<a
        href={$branding.terms_url}
        target="_blank"
        rel="noopener noreferrer"
      >
        Terms
      </a>{/if}
    {#if $branding.privacy_url}<a
        href={$branding.privacy_url}
        target="_blank"
        rel="noopener noreferrer"
      >
        Privacy
      </a>{/if}
    {#each $branding.social_links as link}<a
        href={link.url}
        target="_blank"
        rel="noopener noreferrer"
      >
        {link.label}
      </a>{/each}
  </nav>
</footer>

<style>
  .brand-footer {
    padding: 24px 16px;
    text-align: center;
    font-size: 11px;
    line-height: 1.7;
    color: var(--muted);
  }
  .brand-footer nav {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 16px;
    margin-top: 12px;
  }
  .brand-footer a:hover {
    color: var(--text);
    text-decoration: underline;
  }
  .brand-footer p {
    margin: 0;
  }
</style>
