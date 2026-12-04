<script>
  import { ICONS } from '../lib/icons.js'
  let { n, class: cls = '', spin = false, style = '', size = '' } = $props()
</script>

<svg class="ico {cls}" class:spin viewBox="0 0 16 16" width={size || '1.2em'} height={size || '1.2em'} {style} aria-hidden="true"
  fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square" stroke-linejoin="miter">{@html ICONS[n] || ''}</svg>

<style>
  .ico { display: inline-block; flex-shrink: 0; vertical-align: -0.22em; overflow: visible; }
</style>
