<script lang="ts">
  import '$lib/styles/tokens.css';

  // NOTE: theme.init() lives in `+page.svelte` so it runs strictly AFTER
  // `config.load()` resolves — otherwise the first apply would read
  // `FALLBACK_CONFIG.theme` ('dark') and overwrite a user's
  // `theme = "tokyonight"` from config.toml. Also, with `prerender = true`
  // (see +layout.ts) the layout module runs at build time; touching
  // `document` here would crash the prerender.

  let { children } = $props();
</script>

{@render children?.()}
